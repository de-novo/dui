//! Resolve independently declared cases to the pinned Web IDL binding list.
use super::{
    Map,
    idl::{Place, Probe, Target},
};
use crate::Result;
use serde::Deserialize;

pub(super) const MANIFEST: &str = include_str!("../../../../fixtures/web-api/cases.json");
pub(super) type Cases = Map<String, Map<String, usize>>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    bindings: Vec<String>,
}

fn label(target: &Target) -> String {
    let name = &target.name;
    let owner = &target.receiver;
    match target.place {
        Place::Prototype => format!("{owner}.prototype.{name}"),
        Place::Instance => format!("{owner}#{name}"),
        Place::Global if owner.is_empty() => name.clone(),
        Place::Global | Place::Static => format!("{owner}.{name}"),
    }
}

pub(super) fn resolve(manifest: &str, probes: &[Probe]) -> Result<Cases> {
    let mut lookup = Map::new();
    for (i, probe) in probes.iter().enumerate() {
        let key = label(&probe.target);
        if lookup.insert(key.clone(), i).is_some() {
            return Err(format!("ambiguous Web IDL binding {key}").into());
        }
    }
    let mut cases = Cases::new();
    for Case { id, bindings } in serde_json::from_str::<Vec<Case>>(manifest)? {
        if id.trim().is_empty() || bindings.is_empty() {
            return Err("empty case ID or binding list".into());
        }
        let mut links = Map::new();
        for name in bindings {
            let index = lookup
                .get(&name)
                .ok_or_else(|| format!("unknown Web IDL binding {name} in {id}"))?;
            if links.insert(name, *index).is_some() {
                return Err(format!("repeated binding in {id}").into());
            }
        }
        if cases.insert(id.clone(), links).is_some() {
            return Err(format!("duplicate Web API case {id}").into());
        }
    }
    if cases.is_empty() {
        return Err("empty Web API case list".into());
    }
    Ok(cases)
}
