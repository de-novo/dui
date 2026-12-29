//! Keep the published screens of a source model with everything they need.
use super::{rows, text};
use serde_json::{Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    time::Duration,
};

/// Finds each node ID and each component that a tree uses.
fn references(value: &Value, nodes: &mut BTreeSet<String>, components: &mut Vec<String>) {
    if let (Some(kind), Some(id)) = (value["kind"].as_str(), value["id"].as_str()) {
        nodes.insert(id.to_owned());
        if kind == "instance"
            && let Some(component) = value["component"].as_str()
        {
            components.push(component.to_owned());
        }
    }
    match value {
        Value::Array(items) => {
            for item in items {
                references(item, nodes, components);
            }
        }
        Value::Object(fields) => {
            for field in fields.values() {
                references(field, nodes, components);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn retain(document: &mut Map<String, Value>, key: &str, keep: impl Fn(&Value) -> bool) {
    if let Some(items) = document.get_mut(key).and_then(Value::as_array_mut) {
        items.retain(keep);
    }
}

/// Drops the evidence of removed screens. Global rules and entries without an owner stay.
fn prune_style(style: &mut Map<String, Value>, components: &[&str], screens: &BTreeSet<&str>) {
    if let Some(classes) = style
        .get_mut("displayClasses")
        .and_then(Value::as_object_mut)
    {
        for id in components.iter().filter(|id| **id != "*") {
            classes.remove(*id);
        }
        if classes.is_empty() {
            style.remove("displayClasses");
        }
    }
    if let Some(evidence) = style.get_mut("styleEvidence").and_then(Value::as_array_mut) {
        evidence.retain(|entry| !screens.contains(text(entry, "screen")));
        if evidence.is_empty() {
            style.remove("styleEvidence");
        }
    }
}

pub(crate) fn prune(document: &Value, keep: &BTreeSet<String>) -> Value {
    let kept = |screen: &Value| keep.contains(text(screen, "id"));
    let all = &document["components"];
    let components: BTreeMap<_, _> = rows(all).iter().map(|c| (text(c, "id"), c)).collect();
    let mut queue: VecDeque<String> = rows(&document["screens"])
        .iter()
        .filter(|screen| kept(screen))
        .flat_map(|screen| {
            [&screen["component"]]
                .into_iter()
                .chain(rows(&screen["layoutChain"]))
        })
        .filter_map(|id| id.as_str().map(ToOwned::to_owned))
        .collect();
    let mut nodes = BTreeSet::new();
    let mut used = BTreeSet::new();
    while let Some(id) = queue.pop_front() {
        let Some(component) = components.get(id.as_str()) else {
            continue;
        };
        if used.insert(id) {
            let mut found = Vec::new();
            references(&component["root"], &mut nodes, &mut found);
            queue.extend(found);
        }
    }
    let mut result = document.clone();
    let Some(fields) = result.as_object_mut() else {
        return result;
    };
    for key in ["screens", "components"] {
        fields
            .entry(key)
            .or_insert_with(|| Value::Array(Vec::new()));
    }
    retain(fields, "screens", kept);
    retain(fields, "components", |c| used.contains(text(c, "id")));
    retain(fields, "edges", |edge| {
        nodes.contains(text(edge, "from"))
            && (edge["to"]["kind"] != "screen" || keep.contains(text(&edge["to"], "screen")))
    });
    retain(fields, "motion", |motion| {
        nodes.contains(text(motion, "target"))
    });
    if let Some(style) = fields
        .get_mut("documentStyle")
        .and_then(Value::as_object_mut)
        .filter(|style| !style.is_empty())
    {
        let removed: Vec<_> = components
            .keys()
            .filter(|id| !used.contains(**id))
            .copied()
            .collect();
        let screens = rows(&document["screens"])
            .iter()
            .filter(|screen| !kept(screen))
            .map(|screen| text(screen, "id"))
            .collect();
        prune_style(style, &removed, &screens);
        if style.is_empty() {
            fields.remove("documentStyle");
        }
    }
    result
}

/// CPU time one screen may use while the demo is built. The heaviest showcase screen needs about
/// the CLI default of 10 s, so slower CI machines crossed it. The CLI default is unchanged.
pub(crate) const SCREEN_EXECUTION_MS: u64 = 20_000;

/// The CLI executes the retained screens one after another within one viewport command. This outer
/// deadline does not change the sandbox limits on individual runs.
pub(crate) fn viewport_timeout(screens: usize) -> Duration {
    Duration::from_secs((screens as u64).saturating_mul(90).clamp(300, 900))
}

/// The text of the first `h1` in the component that GPUI loads for a route. A product name also
/// occurs in the other route's link.
pub(crate) fn heading(model: &Value, route: &str) -> Option<String> {
    fn find(node: &Value) -> Option<&Value> {
        if node["kind"] == "element" && node["tag"] == "h1" {
            return Some(node);
        }
        rows(&node["children"]).iter().find_map(find)
    }
    fn content(node: &Value) -> String {
        if node["kind"] == "text" {
            rows(&node["parts"])
                .iter()
                .filter(|part| part["kind"] == "literal")
                .map(|part| text(part, "value"))
                .collect()
        } else {
            rows(&node["children"]).iter().map(content).collect()
        }
    }
    let screen = rows(&model["screens"])
        .iter()
        .find(|s| s["route"] == route)?;
    let component = rows(&model["components"])
        .iter()
        .find(|c| c["id"] == screen["component"])?;
    find(&component["root"]).map(content)
}
