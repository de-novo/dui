//! Owns checking that inputs name slots and expressions of the model.

use super::problem::invalid;
use crate::failure;
use dui_core::source_model::SourceModel;
use serde_json::Value;
use std::collections::BTreeSet;

fn collect_opaque(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("opaque")
                && let Some(text) = object.get("text").and_then(Value::as_str)
            {
                out.insert(text.to_owned());
            }
            for child in object.values() {
                collect_opaque(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_opaque(child, out);
            }
        }
        _ => {}
    }
}

pub(super) fn validate_references(model: &SourceModel, inputs: &Value) -> Result<(), (u8, Value)> {
    let slots: BTreeSet<&str> = model
        .components
        .iter()
        .flat_map(|component| component.slots.iter().map(|slot| slot.id.as_str()))
        .collect();
    let model_json = serde_json::to_value(model).map_err(|e| failure(3, &e.to_string()))?;
    let mut opaque = BTreeSet::new();
    collect_opaque(&model_json, &mut opaque);
    let mut unknown_slots = Vec::new();
    let mut unknown_expressions = Vec::new();
    for (state, entry) in inputs["states"]
        .as_object()
        .map(|states| states.iter().collect::<Vec<_>>())
        .unwrap_or_default()
    {
        for key in entry["slots"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|v| v.0)
        {
            if !slots.contains(key.as_str()) {
                unknown_slots.push(format!("{state}:{key}"));
            }
        }
        for key in entry["expressions"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|v| v.0)
        {
            if !opaque.contains(key.as_str()) {
                unknown_expressions.push(format!("{state}:{key}"));
            }
        }
    }
    if !unknown_slots.is_empty() {
        unknown_slots.sort();
        unknown_slots.truncate(8);
        return Err(invalid(format!(
            "slot keys do not exist in the extracted model: {}",
            unknown_slots.join(", ")
        )));
    }
    if !unknown_expressions.is_empty() {
        unknown_expressions.sort();
        unknown_expressions.truncate(8);
        return Err(invalid(format!(
            "expression keys do not exist as opaque source in the extracted model: {}",
            unknown_expressions.join(", ")
        )));
    }
    Ok(())
}
