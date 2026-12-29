//! Web IDL §§2.5.8 and 3.3. Validate the inputs before collapsing paths
//! into locations. A pair of disjoint overloads would never meet there.
use super::{
    Catalog, Definition, Map, Path, Report, Set, UNFORGEABLE_CONFLICT, Value, attribute, json,
};

impl Catalog<'_> {
    fn wider(&self, child: &str, parent: Definition<'_>) -> bool {
        let (Some(a), Some(b)) = (self.exposed.get(child), self.exposed.get(parent.id)) else {
            return false;
        };
        // §3.3.7 requires containment of the mixin's own exposure sets.
        // Expanding aliases here could turn disjoint names into a match.
        if parent.mixin() {
            return !b.contains("*") && (a.contains("*") || !a.is_subset(b));
        }
        // DedicatedWorker can be narrower than Worker without sharing a
        // spelling. Compare the concrete environments for containment.
        !self.contexts(a).is_subset(&self.contexts(b))
    }
}

impl<'a> Report<'a> {
    pub(super) fn check_names(&mut self, catalog: &Catalog<'a>) {
        for (&id, names) in &catalog.exposed {
            for name in names.difference(&catalog.names).filter(|n| *n != "*") {
                self.unknown.entry(name.clone()).or_default().insert(id);
                self.conflicts.insert((id, "unknown-global"));
            }
        }
    }

    pub(super) fn check_inheritance(&mut self, catalog: &Catalog<'a>) {
        for &child in catalog.definitions.values().filter(|d| {
            d.row.details["kind"] == "interface" && d.row.details["inherits"].is_string()
        }) {
            let mut current = child;
            let mut seen = Set::from([child.id]);
            let mut contexts = catalog
                .exposed
                .get(child.id)
                .map(|names| catalog.contexts(names))
                .unwrap_or_default();
            let mut chain = vec![child];
            while let Some(name) = current.row.details["inherits"].as_str() {
                let Some(parent) = catalog.host(name) else {
                    self.conflicts.insert((current.id, "unknown-parent"));
                    break;
                };
                if !seen.insert(parent.id) {
                    self.conflicts.insert((child.id, "inheritance-cycle"));
                    chain.truncate(1);
                    break;
                }
                if current.id == child.id {
                    if catalog.wider(child.id, parent) {
                        self.conflicts.insert((child.id, "wider-child-exposure"));
                    }
                    for (condition, reason) in [
                        ("SecureContext", "secure-parent"),
                        ("CrossOriginIsolated", "isolated-parent"),
                    ] {
                        if attribute(&parent.row.details, condition).is_some()
                            && attribute(&child.row.details, condition).is_none()
                        {
                            self.conflicts.insert((child.id, reason));
                        }
                    }
                }
                chain.push(parent);
                current = parent;
            }
            // Index each prefix once, in the globals shared by every step.
            // Keep the chain for gates on intermediate interfaces (§3.8).
            for (end, parent) in chain.iter().enumerate().skip(1) {
                contexts.retain(|global| catalog.visible(parent.id, global));
                for &global in &contexts {
                    self.locations
                        .inherited
                        .entry((global, parent.id))
                        .or_default()
                        .insert(child.id, end);
                }
            }
            self.locations.lineages.insert(child.id, chain);
        }
    }

    // §3.4.10 prohibits any regular redeclaration of an ancestor's
    // unforgeable identifier, even across disjoint exposure sets. Index
    // all hosts first so declaration order cannot select a winning path.
    pub(super) fn check_unforgeables(&mut self, paths: &[Path<'a>]) -> Set<(&'a str, &'a str)> {
        let mut originals = Map::<_, Set<_>>::new();
        for &path in paths {
            if let Some(name) = path.regular_name()
                && path
                    .member
                    .is_some_and(|m| attribute(m, "LegacyUnforgeable").is_some())
            {
                originals
                    .entry((path.host.id, name))
                    .or_default()
                    .insert(path.id);
            }
        }
        let mut conflicts = Set::new();
        for &path in paths {
            let Some(chain) = self.locations.lineages.get(path.host.id) else {
                continue;
            };
            let Some(name) = path.regular_name() else {
                continue;
            };
            for ancestor in &chain[1..] {
                if let Some(sources) = originals.get(&(ancestor.id, name)) {
                    let competing = self
                        .locations
                        .shadowed
                        .entry((path.host.id, name))
                        .or_default();
                    competing.extend(sources);
                    competing.insert(path.id);
                    conflicts.insert((path.id, path.host.id));
                }
            }
        }
        conflicts
    }

    pub(super) fn annotate_paths(
        &mut self,
        catalog: &Catalog<'a>,
        shadowed: Set<(&'a str, &'a str)>,
    ) {
        let mut scoped = self.overloads.check(catalog);
        for key in shadowed {
            scoped.entry(key).or_default().insert(UNFORGEABLE_CONFLICT);
        }
        let mut issues = Map::<_, Set<_>>::new();
        for &(id, reason) in &self.conflicts {
            issues.entry(id).or_default().insert(reason);
        }
        for row in &mut self.rows {
            if let Some(source) = row["source"].as_str()
                && let Some(names) = catalog.exposed.get(source)
            {
                row["ownExposed"] = json!(names);
            }
            let mut constraints: Map<_, _> = [
                "source",
                "declaration",
                "original",
                "host",
                "includes",
                "namespace",
            ]
            .iter()
            .filter_map(|key| row[key].as_str())
            .filter_map(|id| Some((id, issues.get(id)?.clone())))
            .collect();
            // A mixin operation can collide on one host without affecting
            // the other hosts that include the same source.
            if let Some(source) = row["source"].as_str() {
                for owner in ["host", "original", "declaration"]
                    .iter()
                    .filter_map(|key| row[key].as_str())
                {
                    if let Some(reasons) = scoped.get(&(source, owner)) {
                        constraints.entry(source).or_default().extend(reasons);
                    }
                }
            }
            if !constraints.is_empty() {
                row["constraints"] = json!(constraints);
            }
        }
        for ((source, _), reasons) in scoped {
            self.conflicts
                .extend(reasons.into_iter().map(|reason| (source, reason)));
        }
    }
}

impl<'a> Path<'a> {
    pub(super) fn regular_name(self) -> Option<&'a str> {
        let member = self.member?;
        if self.original.is_none()
            || self.host.row.details["kind"] != "interface"
            || member["special"] == "static"
            || !(member["type"] == "attribute" || member["type"] == "operation")
        {
            return None;
        }
        member["name"].as_str().filter(|name| !name.is_empty())
    }

    pub(super) fn check_constraints(self, catalog: &Catalog<'a>, report: &mut Report<'a>) {
        report.overloads.add(self);
        let partial = self.decl.partial();
        if let Some(member) = self.member {
            if partial
                && catalog.exposed.contains_key(self.id)
                && catalog.exposed.contains_key(self.decl.id)
            {
                report
                    .conflicts
                    .insert((self.id, "partial-member-exposure"));
            }
            if self.original.is_some_and(|d| catalog.wider(self.id, d))
                || partial && catalog.wider(self.id, self.decl)
            {
                report.conflicts.insert((self.id, "wider-member-exposure"));
            }
            for (condition, reason) in [
                ("SecureContext", "duplicate-member-secure"),
                ("CrossOriginIsolated", "duplicate-member-isolated"),
            ] {
                if attribute(member, condition).is_some()
                    && [Some(self.decl), self.original]
                        .into_iter()
                        .flatten()
                        .any(|d| attribute(&d.row.details, condition).is_some())
                {
                    report.conflicts.insert((self.id, reason));
                }
            }
        } else if partial && self.original.is_some_and(|d| catalog.wider(self.id, d)) {
            report.conflicts.insert((self.id, "wider-partial-exposure"));
        }
    }

    fn exposure_attributes(self) -> [Option<&'a Value>; 2] {
        // An explicit [Exposed] on only one overload is inconsistent
        // even if the inherited exposure happens to match it.
        let own = self.member.and_then(|m| attribute(m, "Exposed"));
        let effective = self
            .layers()
            .into_iter()
            .flatten()
            .find_map(|v| attribute(v, "Exposed"));
        [own, effective]
    }

    fn condition_attributes(self) -> [bool; 3] {
        ["SecureContext", "CrossOriginIsolated", "LegacyUnforgeable"]
            .map(|key| self.member.is_some_and(|m| attribute(m, key).is_some()))
    }
}

// A missing original still has a declared kind and name in every partial.
// Group by that logical owner, and keep the individual source IDs for
// diagnostics. Separate static and regular operations and constructors.
type Group<'a> = (&'a str, Option<&'a str>, bool, Option<&'a str>);

#[derive(Default)]
pub(super) struct Overloads<'a>(Map<Group<'a>, Vec<Path<'a>>>);

impl<'a> Overloads<'a> {
    pub(super) fn add(&mut self, path: Path<'a>) {
        let Some(m) = path.member else { return };
        let name = if m["type"] == "constructor" {
            None
        } else if m["type"] == "operation"
            && let Some(name) = m["name"].as_str().filter(|s| !s.is_empty())
        {
            Some(name)
        } else {
            return;
        };
        let owner = path.host.row;
        self.0
            .entry((
                &owner.name,
                owner.details["kind"].as_str(),
                m["special"] == "static",
                name,
            ))
            .or_default()
            .push(path);
    }

    fn check(&self, catalog: &Catalog<'a>) -> Map<(&'a str, &'a str), Set<&'static str>> {
        let mut conflicts = Map::<_, Set<_>>::new();
        for group in self.0.values().filter(|group| group.len() > 1) {
            let first = group[0];
            let mut flag = |reason| {
                for path in group {
                    conflicts
                        .entry((path.id, path.host.id))
                        .or_default()
                        .insert(reason);
                }
            };
            if group
                .iter()
                .any(|p| p.exposure_attributes() != first.exposure_attributes())
            {
                flag("inconsistent-overload-exposure");
            }
            if group.iter().any(|p| {
                p.condition_attributes() != first.condition_attributes()
                    || p.conditions(catalog) != first.conditions(catalog)
            }) {
                flag("inconsistent-overload-conditions");
            }
            if group.iter().any(|p| p.decl.id != first.decl.id) {
                flag("split-overload");
            }
        }
        conflicts
    }
}
