//! Distinct descriptor checks. An interface object, all of its constructor
//! signatures and any number of access paths can refer to one location.
use super::super::idl::Place;
use super::{
    CONDITIONS, Catalog, Definition, Map, Path, Set, Target, UNFORGEABLE_CONFLICT, Value,
    conditions, json,
};
use serde::Serialize;

#[derive(Default)]
pub(super) struct Locations<'a> {
    targets: Map<(&'a str, Target), Vec<(usize, Path<'a>)>>,
    pub(super) inherited: Map<(&'a str, &'a str), Map<&'a str, usize>>,
    pub(super) lineages: Map<&'a str, Vec<Definition<'a>>>,
    pub(super) shadowed: Map<(&'a str, &'a str), Set<&'a str>>,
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
    derived_receiver_checks: usize,
    derived_receiver_conditions: Map<&'static str, usize>,
    unresolved: Map<&'static str, usize>,
}

#[derive(Default)]
pub(super) struct Counts<'a> {
    pub(super) by_global: Map<&'a str, GlobalCounts>,
    pub(super) non_window: usize,
    pub(super) additional: usize,
    pub(super) distinct_additional: usize,
    pub(super) derived: usize,
    pub(super) non_window_derived: usize,
    pub(super) derived_conditions: Map<&'static str, usize>,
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
            derived_receiver_conditions: CONDITIONS.map(|key| (key, 0)).into(),
            unresolved,
            ..Default::default()
        }
    }

    fn count_receiver(&mut self, conditions: Set<&'static str>) {
        self.derived_receiver_checks += 1;
        for condition in conditions {
            *self
                .derived_receiver_conditions
                .entry(condition)
                .or_default() += 1;
        }
    }
}

// §3.8 copies each ancestor's unforgeables onto every platform object.
// These checks need a different instance, even if the declaring interface
// has a Window probe. Keep each signature's effective gates independent.
fn derived_receiver(
    catalog: &Catalog<'_>,
    chain: &[Definition<'_>],
    base: &Value,
    links: &[(usize, Path<'_>)],
    rows: &[Value],
) -> (Value, Set<&'static str>) {
    let receiver = chain[0];
    let origin = chain[chain.len() - 1];
    let namespace = catalog.namespace(receiver);
    let name = namespace.map_or_else(
        || receiver.row.name.clone(),
        |ns| format!("{}.{}", ns.row.name, receiver.row.name),
    );
    let ancestors = chain.iter().flat_map(|&d| {
        [Some(d), catalog.namespace(d)]
            .into_iter()
            .flatten()
            .map(|d| &d.row.details)
    });
    let mut all = Set::new();
    let mut sources = Vec::with_capacity(links.len());
    for &(ordinal, path) in links {
        let mut link = source_link(ordinal, &rows[ordinal]);
        let effective = conditions(path.layers().into_iter().flatten().chain(ancestors.clone()));
        link["conditions"] = json!(effective);
        all.extend(effective);
        sources.push(link);
    }
    let mut check = json!({
        "global":base["global"], "receiver":name, "place":Place::Instance,
        "name":base["name"], "receiverId":receiver.id, "requiresInstance":true,
        "originId":origin.id, "originReceiver":base["receiver"], "originWindowProbe":base["windowProbe"],
        "inheritance":chain.iter().map(|d| d.id).collect::<Vec<_>>(),
        "conditions":CONDITIONS.into_iter().filter(|key| all.contains(key)).collect::<Vec<_>>(),
    });
    if let Some(ns) = namespace {
        check["namespace"] = json!(ns.id);
    }
    check["paths"] = Value::Array(sources);
    (check, all)
}

// Keep every signature and includes edge distinct, even if they lead to the
// same property or have conflicting gates. The ordinal joins the full path.
fn source_link(ordinal: usize, row: &Value) -> Value {
    let mut link = json!({"realmRow":ordinal, "source":row["source"], "host":row["host"],
        "conditions":row["conditions"], "exposed":row["exposed"]});
    for key in [
        "declaration",
        "original",
        "includes",
        "namespace",
        "constraints",
    ] {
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
        let mut counts = Counts {
            derived_conditions: CONDITIONS.map(|key| (key, 0)).into(),
            ..Default::default()
        };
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
            let window = global == "Window";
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
            let mut inherited = Map::new();
            let mut conditions = Set::new();
            for &(ordinal, path) in &links {
                conditions.extend(path.conditions(catalog));
                if target.place != Place::Global
                    && path.member.is_some_and(|m| m["type"] != "constructor")
                    && let Some(children) = self.inherited.get(&(global, path.host.id))
                {
                    inherited.extend(children);
                }
                paths.push(source_link(ordinal, &rows[ordinal]));
            }
            for condition in conditions {
                *stats.conditions.entry(condition).or_default() += 1;
            }
            // Static inheritance is between the interface objects (§3.7.1),
            // not between their instances and the global object.
            let global_id = catalog.definitions[global].id;
            let mut inherited_on_global =
                matches!(target.place, Place::Prototype | Place::Instance)
                    && inherited.contains_key(global_id);
            let mut check = json!({
                "global":global, "receiver":target.receiver, "place":target.place,
                "name":target.name, "windowProbe":probe,
                "inheritedBy":inherited.keys().collect::<Vec<_>>(), "requiresInstance":target.place == Place::Instance,
            });
            if target.place == Place::Instance {
                let mut derived = Vec::with_capacity(inherited.len());
                let mut unresolved = Vec::new();
                for (id, end) in inherited {
                    let chain = &self.lineages[id][..=end];
                    // An unresolved declaration stays in the ledger and
                    // inheritedBy, without inventing a receiver for it.
                    if chain
                        .iter()
                        .any(|&d| catalog.receiver_gap(d, Some(global)).is_some())
                    {
                        continue;
                    }
                    let (mut receiver, gates) =
                        derived_receiver(catalog, chain, &check, &links, rows);
                    let competing: Set<_> = chain
                        .iter()
                        .filter_map(|d| self.shadowed.get(&(d.id, target.name.as_str())))
                        .flatten()
                        .collect();
                    if competing.is_empty() {
                        stats.count_receiver(gates);
                        derived.push(receiver);
                    } else {
                        // The redeclaration and every receiver below it
                        // carry the same unresolved provenance, never two
                        // acquisitions of the same own property.
                        inherited_on_global &= id != global_id;
                        receiver["reason"] = json!(UNFORGEABLE_CONFLICT);
                        receiver["conflictingSources"] = json!(competing);
                        unresolved.push(receiver);
                    }
                }
                check["derivedReceivers"] = Value::Array(derived);
                if !unresolved.is_empty() {
                    check["unresolvedReceivers"] = Value::Array(unresolved);
                }
            }
            if inherited_on_global {
                stats.inherited_on_global += 1;
            }
            check["paths"] = Value::Array(paths);
            checks.push(check);
            if !window && probe.is_none() {
                additional.insert(target);
            }
        }
        for (&global, stats) in &counts.by_global {
            counts.derived += stats.derived_receiver_checks;
            if global != "Window" {
                counts.non_window_derived += stats.derived_receiver_checks;
            }
            for (&gate, &n) in &stats.derived_receiver_conditions {
                *counts.derived_conditions.entry(gate).or_default() += n;
            }
        }
        counts.distinct_additional = additional.len();
        (checks, counts)
    }
}
