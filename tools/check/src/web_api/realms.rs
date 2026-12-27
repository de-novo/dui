//! Declaration paths through concrete Web IDL globals. These are candidates
//! for independent measurements, never evidence of runtime behavior.
mod projection;
#[cfg(test)]
mod tests;

use super::{
    Map, Set,
    idl::{Probe, Target, attribute},
    records::{Inventory, Row, text},
};
use crate::Result;
use serde_json::{Value, json};

#[derive(Clone, Copy)]
struct Definition<'a> {
    id: &'a str,
    row: &'a Row,
}

impl Definition<'_> {
    fn mixin(self) -> bool {
        self.row.details["kind"] == "interface mixin"
    }
}

// Keep absence distinct from '*' and the empty intersection. Web IDL §3.3.7
// intersects the named sets before expanding a global name to interfaces.
fn exposure(value: &Value, attr: &str) -> Result<Option<Set<String>>> {
    let Some(a) = attribute(value, attr) else {
        return Ok(None);
    };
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
    if unique.is_empty() || unique.len() != names.len() {
        return Err(format!("empty or repeated Web IDL {attr} name").into());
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
                if let Some(names) = exposure(&row.details, "Global")? {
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
}

#[derive(Default)]
struct Report<'a> {
    rows: Vec<Value>,
    outside: Set<&'a str>,
    other_hosts: Set<(&'a str, &'a str)>,
    unlinked: Map<&'static str, Set<&'a str>>,
    structural: Map<&'a str, usize>,
    conflicts: Set<(&'a str, &'static str)>,
    matched: Set<(usize, &'a str)>,
    missing: Vec<Value>,
    unknown: Set<String>,
}

impl<'a> Report<'a> {
    fn unresolved(
        &mut self,
        id: &'a str,
        edge: Option<&str>,
        unlinked_member: bool,
        reason: &'static str,
    ) {
        let mut row = json!({"source":id, "global":null, "reason":reason});
        if let Some(edge) = edge {
            row["includes"] = json!(edge);
        }
        self.rows.push(row);
        if unlinked_member {
            self.unlinked.entry(reason).or_default().insert(id);
        }
    }
}

// A partial or mixin does not own a separate interface object. Resolve each
// member against its original definition and every concrete includes edge.
#[derive(Clone, Copy)]
struct Path<'a> {
    id: &'a str,
    decl: Definition<'a>,
    original: Definition<'a>,
    host: Definition<'a>,
    edge: Option<&'a str>,
    member: Option<&'a Value>,
}

impl<'a> Path<'a> {
    fn layers(self) -> [Option<&'a Value>; 4] {
        [
            self.member,
            Some(&self.decl.row.details),
            Some(&self.original.row.details),
            Some(&self.host.row.details),
        ]
    }

    fn globals(self) -> Result<Option<Set<String>>> {
        let mut names = None;
        for layer in self.layers().into_iter().flatten() {
            names = exposure(layer, "Exposed")?;
            if names.is_some() {
                break;
            }
        }
        if self.edge.is_some()
            && let Some(mixin) = names.as_ref()
        {
            names =
                exposure(&self.host.row.details, "Exposed")?.map(|host| intersection(mixin, &host));
        }
        Ok(names)
    }

    fn check_constraints(self, catalog: &Catalog<'a>, report: &mut Report<'a>) -> Result {
        if self.member.is_some() {
            return Ok(());
        }
        let details = &self.decl.row.details;
        if details["partial"] == true
            && let (Some(part), Some(original)) = (
                exposure(details, "Exposed")?,
                exposure(&self.original.row.details, "Exposed")?,
            )
            // A narrower alias such as DedicatedWorker can resolve to a
            // subset of Worker even when the labels have no common spelling.
            && !catalog.contexts(&part).is_subset(&catalog.contexts(&original))
        {
            report.conflicts.insert((self.id, "wider-partial-exposure"));
        }
        if let Some(parent) = details["inherits"].as_str() {
            if let Some(base) = catalog.definitions.get(parent) {
                for (condition, reason) in [
                    ("SecureContext", "secure-parent"),
                    ("CrossOriginIsolated", "isolated-parent"),
                ] {
                    if attribute(&base.row.details, condition).is_some()
                        && attribute(details, condition).is_none()
                    {
                        report.conflicts.insert((self.id, reason));
                    }
                }
            } else {
                report.conflicts.insert((self.id, "unknown-parent"));
            }
        }
        Ok(())
    }
}

pub(super) fn index(inventory: &Inventory, probes: &[Probe]) -> Result<(Vec<Value>, Value)> {
    let catalog = Catalog::collect(inventory, probes)?;
    let mut report = Report::default();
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
                .ok_or("missing IDL declaration")?;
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
                && (!catalog.definitions.contains_key(decl.row.name.as_str())
                    || !catalog
                        .definitions
                        .get(text(&decl.row.details, "includes")?)
                        .is_some_and(|d| d.mixin()))
            {
                report.conflicts.insert((id, "unresolved-includes"));
            }
            continue;
        }
        let unlinked = member.is_some() && !catalog.linked.contains(id.as_str());
        let Some(&original) = catalog.definitions.get(decl.row.name.as_str()) else {
            report.unresolved(id, None, unlinked, "missing-original");
            continue;
        };
        let path = Path {
            id,
            decl,
            original,
            host: original,
            edge: None,
            member,
        };
        path.check_constraints(&catalog, &mut report)?;
        if !original.mixin() {
            report.add(&catalog, path)?;
        } else if let Some(edges) = catalog.includes.get(decl.row.name.as_str()) {
            for edge in edges {
                if let Some(&host) = catalog.definitions.get(edge.row.name.as_str()) {
                    report.add(
                        &catalog,
                        Path {
                            host,
                            edge: Some(edge.id),
                            ..path
                        },
                    )?;
                } else {
                    report.unresolved(id, Some(edge.id), unlinked, "missing-host");
                }
            }
        } else {
            report.unresolved(id, None, unlinked, "unattached-mixin");
        }
    }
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
    let summary = json!({
        "globalInterfaces":catalog.globals, "globalNames":catalog.names,
        "rows":report.rows.len(), "structural":report.structural,
        "unknownGlobalNames":report.unknown, "constraints":report.conflicts,
        "ownersOutsideWindow":report.outside.len(), "unlinkedMembers":unlinked,
        "additionalMixinReceivers":report.other_hosts.len(),
        "windowLinks":report.matched.len(), "unmatchedWindowLinks":unmatched,
        "missingWindowTargets":report.missing,
    });
    Ok((report.rows, summary))
}
