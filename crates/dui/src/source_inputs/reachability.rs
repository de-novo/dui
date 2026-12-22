//! Owns which components, slots and expressions a screen can reach.

use dui_core::source_model::SourceModel;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn json_component_refs(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(object) => {
            if let Some(component) = object.get("component").and_then(Value::as_str) {
                out.insert(component.to_owned());
            }
            for child in object.values() {
                json_component_refs(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                json_component_refs(child, out);
            }
        }
        _ => {}
    }
}

/// Rank components by their distance from declared screens. Screen roots come first;
/// directly instantiated inputs (for example a screen's view child) come next. This keeps
/// the deterministic compiler budget focused on values that decide visible screen structure.
pub(super) fn screen_component_depths(model: &SourceModel) -> BTreeMap<String, usize> {
    let mut depths = BTreeMap::new();
    let mut queue = Vec::new();
    for screen in &model.screens {
        if depths.insert(screen.component.clone(), 0usize).is_none() {
            queue.push(screen.component.clone());
        }
    }
    let by_id: BTreeMap<_, _> = model
        .components
        .iter()
        .map(|component| (component.id.clone(), component))
        .collect();
    let mut cursor = 0usize;
    while cursor < queue.len() && depths.len() < model.components.len() {
        let id = queue[cursor].clone();
        cursor += 1;
        let Some(depth) = depths.get(&id).copied() else {
            continue;
        };
        if depth >= 8 {
            continue;
        }
        let Some(component) = by_id.get(&id) else {
            continue;
        };
        let Ok(json) = serde_json::to_value(&component.root) else {
            continue;
        };
        let mut refs = BTreeSet::new();
        json_component_refs(&json, &mut refs);
        for target in refs {
            if target != id && !depths.contains_key(&target) && by_id.contains_key(&target) {
                depths.insert(target.clone(), depth + 1);
                queue.push(target);
            }
        }
    }
    depths
}

pub(super) fn reachable_components(model: &SourceModel, root: &str) -> BTreeSet<String> {
    let by_id: BTreeMap<_, _> = model
        .components
        .iter()
        .map(|component| (component.id.clone(), component))
        .collect();
    let mut seen = BTreeSet::new();
    let mut queue = vec![root.to_owned()];
    let mut cursor = 0usize;
    while cursor < queue.len() {
        let id = queue[cursor].clone();
        cursor += 1;
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(component) = by_id.get(&id) else {
            continue;
        };
        let Ok(json) = serde_json::to_value(&component.root) else {
            continue;
        };
        let mut refs = BTreeSet::new();
        json_component_refs(&json, &mut refs);
        for target in refs {
            if !seen.contains(&target) {
                queue.push(target);
            }
        }
    }
    seen
}

/// Collects the source text of every expression that extraction left opaque.
pub(super) fn opaque_expression_keys(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("opaque")
                && let Some(text) = object.get("text").and_then(Value::as_str)
            {
                out.insert(text.to_owned());
            }
            for child in object.values() {
                opaque_expression_keys(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                opaque_expression_keys(child, out);
            }
        }
        _ => {}
    }
}

pub(super) fn reachable_input_keys(
    model: &SourceModel,
    component: &str,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let reachable = reachable_components(model, component);
    let mut slots = BTreeSet::new();
    let mut expressions = BTreeSet::new();
    for component in model
        .components
        .iter()
        .filter(|entry| reachable.contains(&entry.id))
    {
        for slot in &component.slots {
            slots.insert(slot.id.clone());
            if let Some(initial) = &slot.initial
                && let Ok(json) = serde_json::to_value(initial)
            {
                opaque_expression_keys(&json, &mut expressions);
            }
        }
        if let Ok(json) = serde_json::to_value(&component.root) {
            opaque_expression_keys(&json, &mut expressions);
        }
    }
    (slots, expressions)
}
