//! Declaration paths through concrete Web IDL globals. These are candidates
//! for independent measurements, never evidence of runtime behavior.
mod constraints;
mod globals;
mod projection;
#[cfg(test)]
mod tests;

use super::{
    Map, Set,
    idl::{Probe, Target, attribute},
    records::{Inventory, Row, text},
};
use crate::Result;
use constraints::Overloads;
use globals::Locations;
use serde_json::{Value, json};

const CONDITIONS: [&str; 2] = ["SecureContext", "CrossOriginIsolated"];
const UNFORGEABLE_CONFLICT: &str = "inherited-unforgeable-conflict";

#[derive(Clone, Copy)]
struct Definition<'a> {
    id: &'a str,
    row: &'a Row,
}

impl Definition<'_> {
    fn mixin(self) -> bool {
        self.row.details["kind"] == "interface mixin"
    }

    fn partial(self) -> bool {
        self.row.details["partial"] == true
    }
}

// Keep absence distinct from '*' and the empty intersection. Web IDL §3.3.7
// intersects the named sets before expanding a global name to interfaces.
fn exposure(value: &Value, attr: &str) -> Result<Option<Set<String>>> {
    let mut attributes = value["extAttrs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["name"] == attr);
    let Some(a) = attributes.next() else {
        return Ok(None);
    };
    if attributes.next().is_some() {
        return Err(format!("repeated Web IDL {attr} attribute").into());
    }
    let rhs = &a["rhs"];
    let names = match text(rhs, "type")? {
        "*" if attr == "Exposed" => vec!["*"],
        "identifier" => vec![text(rhs, "value")?],
        "identifier-list" => rhs["value"]
            .as_array()
            .ok_or("missing IDL global names")?
            .iter()
            .map(|name| text(name, "value"))
            .collect::<Result<Vec<_>>>()?,
        _ => return Err(format!("invalid Web IDL {attr} attribute").into()),
    };
    let unique: Set<_> = names.iter().map(|name| name.to_string()).collect();
    if unique.is_empty()
        || unique.len() != names.len()
        || (rhs["type"] != "*" && unique.contains("*"))
    {
        return Err(format!("empty, invalid or repeated Web IDL {attr} name").into());
    }
    Ok(Some(unique))
}

fn intersection(names: &Set<String>, host: &Set<String>) -> Set<String> {
    if names.contains("*") {
        host.clone()
    } else if host.contains("*") {
        names.clone()
    } else {
        names.intersection(host).cloned().collect()
    }
}

#[derive(Default)]
struct Catalog<'a> {
    definitions: Map<&'a str, Definition<'a>>,
    includes: Map<&'a str, Vec<Definition<'a>>>,
    exposed: Map<&'a str, Set<String>>,
    globals: Map<&'a str, Set<String>>,
    names: Set<String>,
    window: Map<&'a Target, (usize, &'a Set<String>)>,
    linked: Set<&'a str>,
    constants: Set<&'a str>,
}

impl<'a> Catalog<'a> {
    fn collect(inventory: &'a Inventory, probes: &'a [Probe]) -> Result<Self> {
        let mut catalog = Self::default();
        for (id, row) in &inventory.rows {
            if !row.kind.starts_with("idl-") {
                continue;
            }
            // Retain every own exposure set, including partials, unattached
            // mixins and labels that will disappear during intersection.
            let source = if row.kind == "idl-declaration" {
                &row.details
            } else {
                &row.details["signature"]
            };
            if let Some(names) = exposure(source, "Exposed").map_err(|e| format!("{e} at {id}"))? {
                catalog.exposed.insert(id, names);
            }
            if row.kind == "idl-const" {
                catalog.constants.insert(text(&row.details, "owner")?);
            }
            if row.kind != "idl-declaration" || row.details["partial"] == true {
                continue;
            }
            let def = Definition { id, row };
            if row.details["kind"] == "includes" {
                let mixin = text(&row.details, "includes")?;
                catalog.includes.entry(mixin).or_default().push(def);
            } else {
                if catalog.definitions.insert(&row.name, def).is_some() {
                    return Err(format!("duplicate Web IDL definition {}", row.name).into());
                }
                if let Some(names) =
                    exposure(&row.details, "Global").map_err(|e| format!("{e} at {id}"))?
                {
                    if row.details["kind"] != "interface" {
                        return Err(format!("invalid Web IDL global interface at {id}").into());
                    }
                    catalog.names.extend(names.iter().cloned());
                    catalog.globals.insert(&row.name, names);
                }
            }
        }
        for (i, probe) in probes.iter().enumerate() {
            if catalog
                .window
                .insert(&probe.target, (i, &probe.sources))
                .is_some()
            {
                return Err("duplicate Window target".into());
            }
            catalog
                .linked
                .extend(probe.sources.iter().map(String::as_str));
        }
        Ok(catalog)
    }

    fn contexts(&self, names: &Set<String>) -> Set<&'a str> {
        self.globals
            .iter()
            .filter(|(_, labels)| names.contains("*") || !labels.is_disjoint(names))
            .map(|(&global, _)| global)
            .collect()
    }

    fn visible(&self, id: &str, global: &str) -> bool {
        self.exposed
            .get(id)
            .is_some_and(|names| names.contains("*") || !self.globals[global].is_disjoint(names))
    }

    fn host(&self, name: &str) -> Option<Definition<'a>> {
        self.definitions
            .get(name)
            .copied()
            .filter(|d| d.row.details["kind"] == "interface")
    }

    fn namespace(&self, host: Definition<'_>) -> Option<Definition<'a>> {
        let attr = attribute(&host.row.details, "LegacyNamespace")?;
        self.definitions
            .get(attr["rhs"]["value"].as_str()?)
            .copied()
            .filter(|d| d.row.details["kind"] == "namespace")
    }

    fn receiver_gap(&self, host: Definition<'_>, global: Option<&str>) -> Option<&'static str> {
        if attribute(&host.row.details, "LegacyNoInterfaceObject").is_some() {
            return Some("legacy-no-interface-object");
        }
        if let Some(global) = global
            && attribute(&host.row.details, "LegacyNamespace").is_some()
        {
            let Some(namespace) = self.namespace(host) else {
                return Some("missing-namespace");
            };
            if !self.visible(namespace.id, global) {
                return Some("receiver-not-exposed");
            }
        }
        None
    }
}

#[derive(Default)]
struct Report<'a> {
    rows: Vec<Value>,
    locations: Locations<'a>,
    overloads: Overloads<'a>,
    outside: Set<&'a str>,
    other_hosts: Set<(&'a str, &'a str)>,
    unlinked: Map<&'static str, Set<&'a str>>,
    structural: Map<&'a str, usize>,
    conflicts: Set<(&'a str, &'static str)>,
    matched: Set<(usize, &'a str)>,
    missing: Vec<Value>,
    unknown: Map<String, Set<&'a str>>,
}

impl<'a> Report<'a> {
    fn unresolved(&mut self, catalog: &Catalog<'a>, path: Path<'a>) {
        let reason = if path.original.is_none() {
            "missing-original"
        } else if path.edge.is_some() {
            "missing-host"
        } else {
            "unattached-mixin"
        };
        let mut row = path.provenance(catalog);
        row["global"] = Value::Null;
        row["reason"] = json!(reason);
        if path.edge.is_some() && !path.host.mixin() {
            row["host"] = json!(path.host.id);
        }
        self.rows.push(row);
        if path.member.is_some() && !catalog.linked.contains(path.id) {
            self.unlinked.entry(reason).or_default().insert(path.id);
        }
    }
}

fn conditions<'a>(layers: impl Iterator<Item = &'a Value> + Clone) -> Vec<&'static str> {
    CONDITIONS
        .into_iter()
        .filter(|key| layers.clone().any(|v| attribute(v, key).is_some()))
        .collect()
}

// A partial or mixin does not own a separate interface object. Resolve each
// member against its original definition and every concrete includes edge.
#[derive(Clone, Copy)]
struct Path<'a> {
    id: &'a str,
    decl: Definition<'a>,
    original: Option<Definition<'a>>,
    // An unresolved path still needs a group for overload diagnostics.
    // Only complete paths project this owner to a property location.
    host: Definition<'a>,
    edge: Option<&'a str>,
    member: Option<&'a Value>,
    // A global factory can be reachable through a different route from
    // the interface object (§3.8, define the global property references).
    factories_only: bool,
}

impl<'a> Path<'a> {
    fn namespace(self, catalog: &Catalog<'a>) -> Option<Definition<'a>> {
        if self.factories_only {
            None
        } else {
            catalog.namespace(self.host)
        }
    }

    fn layers(self) -> [Option<&'a Value>; 4] {
        [
            self.member,
            Some(&self.decl.row.details),
            self.original.map(|d| &d.row.details),
            Some(&self.host.row.details),
        ]
    }

    fn conditions(self, catalog: &Catalog<'a>) -> Vec<&'static str> {
        let namespace = self.namespace(catalog);
        conditions(
            self.layers()
                .into_iter()
                .flatten()
                .chain(namespace.map(|d| &d.row.details)),
        )
    }

    fn provenance(self, catalog: &Catalog<'a>) -> Value {
        let mut row = json!({"source":self.id,"conditions":self.conditions(catalog)});
        if let Some(namespace) = self.namespace(catalog) {
            row["namespace"] = json!(namespace.id);
        }
        if let Some(original) = self.original.filter(|d| d.id != self.decl.id) {
            row["original"] = json!(original.id);
        }
        if let Some(edge) = self.edge {
            row["includes"] = json!(edge);
        }
        if self.member.is_some() {
            row["declaration"] = json!(self.decl.id);
        }
        row
    }

    fn globals(self, catalog: &Catalog<'a>) -> Option<Set<String>> {
        let names = [self.id, self.decl.id, self.original?.id, self.host.id]
            .into_iter()
            .find_map(|id| catalog.exposed.get(id))?;
        Some(if self.edge.is_some() {
            intersection(names, catalog.exposed.get(self.host.id)?)
        } else {
            names.clone()
        })
    }
}

/// The source-oriented ledger and its inverse, one row per concrete location.
#[derive(Debug, PartialEq)]
pub(super) struct Rows {
    paths: Vec<Value>,
    pub(super) globals: Vec<Value>,
}

impl Rows {
    pub(super) fn iter(&self) -> std::slice::Iter<'_, Value> {
        self.paths.iter()
    }
}

fn collect_paths<'a>(inventory: &'a Inventory, catalog: &Catalog<'a>) -> Result<Report<'a>> {
    let mut report = Report::default();
    report.check_names(catalog);
    report.check_inheritance(catalog);
    let mut paths = Vec::new();
    for (id, row) in &inventory.rows {
        if !row.kind.starts_with("idl-") {
            continue;
        }
        let (decl, member) = if row.kind == "idl-declaration" {
            (Definition { id, row }, None)
        } else if let Some(decl_id) = row.details["declaration"].as_str() {
            let decl_row = inventory
                .rows
                .get(decl_id)
                .ok_or_else(|| format!("missing IDL declaration {decl_id} for {id}"))?;
            if decl_row.kind != "idl-declaration" || row.details["owner"] != decl_row.name {
                return Err(format!("mismatched IDL declaration {decl_id} for {id}").into());
            }
            (
                Definition {
                    id: decl_id,
                    row: decl_row,
                },
                Some(&row.details["signature"]),
            )
        } else {
            continue;
        };
        let kind = text(&decl.row.details, "kind")?;
        if !matches!(
            kind,
            "interface" | "namespace" | "callback interface" | "interface mixin"
        ) {
            *report
                .structural
                .entry(if member.is_some() { &row.kind } else { kind })
                .or_default() += 1;
            if kind == "includes"
                && (catalog.host(&decl.row.name).is_none()
                    || !catalog
                        .definitions
                        .get(text(&decl.row.details, "includes")?)
                        .is_some_and(|d| d.mixin()))
            {
                report.conflicts.insert((id, "unresolved-includes"));
            }
            continue;
        }
        let original = catalog
            .definitions
            .get(decl.row.name.as_str())
            .filter(|d| d.row.details["kind"] == kind)
            .copied();
        let path = Path {
            id,
            decl,
            original,
            host: original.unwrap_or(decl),
            edge: None,
            member,
            factories_only: false,
        };
        path.check_constraints(catalog, &mut report);
        if decl.mixin()
            && let Some(edges) = catalog.includes.get(decl.row.name.as_str())
        {
            for edge in edges {
                paths.push(Path {
                    host: catalog.host(&edge.row.name).unwrap_or(path.host),
                    edge: Some(edge.id),
                    ..path
                });
            }
        } else {
            paths.push(path);
            if path.separate_factories() {
                paths.push(Path {
                    factories_only: true,
                    ..path
                });
            }
        }
    }
    let shadowed = report.check_unforgeables(&paths);
    for path in paths {
        report.add(catalog, path)?;
    }
    report.annotate_paths(catalog, shadowed);
    Ok(report)
}

pub(super) fn index(inventory: &Inventory, probes: &[Probe]) -> Result<(Rows, Value)> {
    let catalog = Catalog::collect(inventory, probes)?;
    let report = collect_paths(inventory, &catalog)?;
    let mut unmatched = Vec::new();
    for (i, probe) in probes.iter().enumerate() {
        for id in &probe.sources {
            if !report.matched.contains(&(i, id.as_str())) {
                unmatched.push(json!([i, id]));
            }
        }
    }
    let unlinked: Map<_, _> = report
        .unlinked
        .iter()
        .map(|(why, ids)| (why, ids.len()))
        .collect();
    let (globals, counts) = report.locations.finish(&catalog, &report.rows);
    let rows = Rows {
        paths: report.rows,
        globals,
    };
    let summary = json!({
        "globalInterfaces":catalog.globals, "globalNames":catalog.names,
        "rows":rows.paths.len(), "structural":report.structural,
        "unknownGlobalNames":report.unknown.keys().collect::<Vec<_>>(),
        "unknownGlobalNameSources":report.unknown, "constraints":report.conflicts,
        "globalChecks":rows.globals.len(), "byGlobal":counts.by_global,
        "derivedReceiverChecks":counts.derived, "nonWindowDerivedReceiverChecks":counts.non_window_derived,
        "derivedReceiverConditions":counts.derived_conditions,
        "nonWindowChecks":counts.non_window, "additionalToWindow":counts.additional,
        "distinctAdditionalLocations":counts.distinct_additional,
        "ownersOutsideWindow":report.outside.len(), "unlinkedMembers":unlinked,
        "additionalMixinReceivers":report.other_hosts.len(),
        "windowLinks":report.matched.len(), "unmatchedWindowLinks":unmatched,
        "missingWindowTargets":report.missing,
    });
    Ok((rows, summary))
}
