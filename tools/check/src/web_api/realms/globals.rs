//! Distinct descriptor checks. An interface object, all of its constructor
//! signatures and any number of access paths can refer to one location.
use super::super::idl::Place;
use super::{CONDITIONS, Catalog, Map, Path, Set, Target, Value, json};
use serde::Serialize;

#[derive(Default)]
pub(super) struct Locations<'a> {
    targets: Map<(&'a str, Target), Vec<(usize, Path<'a>)>>,
    pub(super) inherited: Map<(&'a str, &'a str), Set<&'a str>>,
    unresolved: Map<&'a str, Map<&'static str, usize>>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct GlobalCounts {
    checks: usize,
    source_links: usize,
    shared_with_window: usize,
    additional_to_window: usize,
    additional_on_window_hosts: usize,
    inherited_on_global: usize,
    placements: Map<Place, usize>,
    conditions: Map<&'static str, usize>,
    unresolved: Map<&'static str, usize>,
}

#[derive(Default)]
pub(super) struct Counts<'a> {
    pub(super) by_global: Map<&'a str, GlobalCounts>,
    pub(super) non_window: usize,
    pub(super) additional: usize,
    pub(super) distinct_additional: usize,
}

impl GlobalCounts {
    fn new(unresolved: Map<&'static str, usize>) -> Self {
        let placements = [
            Place::Global,
            Place::Static,
            Place::Prototype,
            Place::Instance,
        ];
        Self {
            placements: placements.map(|p| (p, 0)).into(),
            conditions: CONDITIONS.map(|key| (key, 0)).into(),
            unresolved,
            ..Default::default()
        }
    }
}

// Keep every signature and includes edge distinct, even if they lead to the
// same property or have conflicting gates. The ordinal joins the full path.
fn source_link(ordinal: usize, row: &Value) -> Value {
    let mut link = json!({"realmRow":ordinal, "source":row["source"], "host":row["host"],
        "conditions":row["conditions"], "exposed":row["exposed"]});
    for key in ["declaration", "original", "includes", "constraints"] {
        if let Some(value) = row.get(key) {
            link[key] = value.clone();
        }
    }
    link
}

impl<'a> Locations<'a> {
    pub(super) fn add(
        &mut self,
        global: &'a str,
        targets: Vec<Target>,
        path: Path<'a>,
        row: usize,
        reason: Option<&'static str>,
    ) {
        if let Some(reason) = reason.filter(|why| *why != "structural-declaration") {
            *self
                .unresolved
                .entry(global)
                .or_default()
                .entry(reason)
                .or_default() += 1;
        }
        for target in targets {
            self.targets
                .entry((global, target))
                .or_default()
                .push((row, path));
        }
    }

    pub(super) fn finish(
        mut self,
        catalog: &Catalog<'a>,
        rows: &[Value],
    ) -> (Vec<Value>, Counts<'a>) {
        let mut counts = Counts::default();
        for &global in catalog.globals.keys() {
            let gaps = self.unresolved.remove(global).unwrap_or_default();
            counts.by_global.insert(global, GlobalCounts::new(gaps));
        }
        let mut additional = Set::new();
        let mut checks = Vec::with_capacity(self.targets.len());
        for ((global, target), links) in self.targets {
            let stats = counts.by_global.entry(global).or_default();
            stats.checks += 1;
            stats.source_links += links.len();
            *stats.placements.entry(target.place).or_default() += 1;
            // Compare the entire location. A Window-visible interface may
            // have additional members on just one of the worker globals.
            let probe = catalog.window.get(&target).map(|&(i, _)| i);
            let window = catalog.globals[global].contains("Window");
            if !window {
                counts.non_window += 1;
                if probe.is_some() {
                    stats.shared_with_window += 1;
                } else {
                    counts.additional += 1;
                    stats.additional_to_window += 1;
                    if links.iter().any(|(_, path)| {
                        path.member.is_some() && catalog.linked.contains(path.host.id)
                    }) {
                        stats.additional_on_window_hosts += 1;
                    }
                }
            }
            let mut paths = Vec::with_capacity(links.len());
            let mut inherited = Set::new();
            let mut conditions = Set::new();
            for (ordinal, path) in links {
                conditions.extend(path.conditions());
                if target.place != Place::Global
                    && path.member.is_some_and(|m| m["type"] != "constructor")
                    && let Some(children) = self.inherited.get(&(global, path.host.id))
                {
                    inherited.extend(children.iter().copied());
                }
                paths.push(source_link(ordinal, &rows[ordinal]));
            }
            for condition in conditions {
                *stats.conditions.entry(condition).or_default() += 1;
            }
            // Static inheritance is between the interface objects (§3.7.1),
            // not between their instances and the global object.
            if matches!(target.place, Place::Prototype | Place::Instance)
                && inherited.contains(catalog.definitions[global].id)
            {
                stats.inherited_on_global += 1;
            }
            let mut check = json!({
                "global":global, "receiver":target.receiver, "place":target.place,
                "name":target.name, "windowProbe":probe,
                "inheritedBy":inherited, "requiresInstance":target.place == Place::Instance,
            });
            check["paths"] = Value::Array(paths);
            checks.push(check);
            if !window && probe.is_none() {
                additional.insert(target);
            }
        }
        counts.distinct_additional = additional.len();
        (checks, counts)
    }
}
