//! Explicit runtime inputs for source-model cards. These values are reviewer-supplied
//! fixtures, not source facts: the frozen model stays unchanged and the archive stores the
//! inputs beside it for the viewer to pass through its renderer boundary.
use crate::failure;
use dui_core::source_model::{Expr, SlotKind, SourceModel};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

pub(crate) const ARCHIVE_FILE: &str = "source-inputs.json";

fn invalid(reason: impl AsRef<str>) -> (u8, Value) {
    failure(2, &format!("invalid sourceInputs: {}", reason.as_ref()))
}

fn object<'a>(value: &'a Value, context: &str) -> Result<&'a Map<String, Value>, (u8, Value)> {
    value
        .as_object()
        .ok_or_else(|| invalid(format!("{context} must be an object")))
}

fn reject_unknown(
    object: &Map<String, Value>,
    allowed: &[&str],
    context: &str,
) -> Result<(), (u8, Value)> {
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(invalid(format!("unknown field {context}.{key}")));
        }
    }
    Ok(())
}

fn normalized(value: &Value) -> Result<Value, (u8, Value)> {
    let root = object(value, "sourceInputs")?;
    reject_unknown(root, &["defaultState", "states"], "sourceInputs")?;
    let states_value = root
        .get("states")
        .ok_or_else(|| invalid("states is required"))?;
    let states_object = object(states_value, "sourceInputs.states")?;
    if states_object.is_empty() {
        return Err(invalid("states must name at least one state"));
    }
    let default_state = match root.get("defaultState") {
        None => None,
        Some(value) => {
            let state = value
                .as_str()
                .filter(|state| !state.is_empty())
                .ok_or_else(|| invalid("defaultState must be a non-empty string"))?;
            if !states_object.contains_key(state) {
                return Err(invalid(format!("defaultState {state} has no state entry")));
            }
            Some(state.to_owned())
        }
    };
    let mut states = Map::new();
    for (state, raw) in states_object {
        if state.is_empty() {
            return Err(invalid("state names must be non-empty"));
        }
        let entry = object(raw, &format!("sourceInputs.states.{state}"))?;
        reject_unknown(
            entry,
            &["slots", "expressions", "provenance"],
            &format!("sourceInputs.states.{state}"),
        )?;
        if !entry.contains_key("slots")
            && !entry.contains_key("expressions")
            && !entry.contains_key("provenance")
        {
            return Err(invalid(format!(
                "state {state} must define slots or expressions"
            )));
        }
        let mut clean = Map::new();
        for field in ["slots", "expressions"] {
            if let Some(raw_values) = entry.get(field) {
                let values = object(raw_values, &format!("sourceInputs.states.{state}.{field}"))?;
                for key in values.keys() {
                    if key.is_empty() {
                        return Err(invalid(format!("state {state} has an empty {field} key")));
                    }
                }
                clean.insert(field.into(), raw_values.clone());
            }
        }
        if let Some(raw_provenance) = entry.get("provenance") {
            let provenance = object(
                raw_provenance,
                &format!("sourceInputs.states.{state}.provenance"),
            )?;
            reject_unknown(
                provenance,
                &["slots", "expressions"],
                &format!("sourceInputs.states.{state}.provenance"),
            )?;
            for field in ["slots", "expressions"] {
                if let Some(raw_values) = provenance.get(field) {
                    let values = object(
                        raw_values,
                        &format!("sourceInputs.states.{state}.provenance.{field}"),
                    )?;
                    for (key, value) in values {
                        if key.is_empty() {
                            return Err(invalid(format!(
                                "state {state} has an empty provenance {field} key"
                            )));
                        }
                        if value.as_str().is_none_or(str::is_empty) {
                            return Err(invalid(format!(
                                "state {state} provenance {field}.{key} must be a non-empty string"
                            )));
                        }
                    }
                }
            }
            clean.insert("provenance".into(), raw_provenance.clone());
        }
        states.insert(state.clone(), Value::Object(clean));
    }
    let mut clean = Map::new();
    if let Some(state) = default_state {
        clean.insert("defaultState".into(), json!(state));
    }
    clean.insert("states".into(), Value::Object(states));
    Ok(Value::Object(clean))
}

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

fn validate_references(model: &SourceModel, inputs: &Value) -> Result<(), (u8, Value)> {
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

fn input_file(project: &Path, raw: &str) -> Result<PathBuf, (u8, Value)> {
    if raw.is_empty() || raw.starts_with('/') || raw.contains('\\') {
        return Err(invalid("file path must be relative to the project"));
    }
    let root = project
        .canonicalize()
        .map_err(|e| failure(2, &format!("cannot resolve project: {e}")))?;
    let path = root
        .join(raw)
        .canonicalize()
        .map_err(|e| invalid(format!("{raw}: {e}")))?;
    if !path.starts_with(&root) || !path.is_file() {
        return Err(invalid("file path must stay inside the project"));
    }
    Ok(path)
}

fn location_label(location: &dui_core::source_model::Location) -> String {
    format!("{}:{}", location.file, location.line)
}

/// Convert the closed literal parts of a modeled catalog object. Opaque function entries
/// stay absent rather than becoming invented strings or executable values.
fn partial_json(expr: &Expr) -> Option<Value> {
    match expr {
        Expr::Literal { value } => Some(value.clone()),
        Expr::Array { items } => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(partial_json(item).unwrap_or(Value::Null));
            }
            Some(Value::Array(out))
        }
        Expr::Object { properties } => {
            let mut out = Map::new();
            for (key, value) in properties {
                if let Some(value) = partial_json(value) {
                    out.insert(key.clone(), value);
                }
            }
            Some(Value::Object(out))
        }
        _ => None,
    }
}

fn catalog_value(initial: &Expr) -> Option<(String, Value)> {
    let Expr::Index { object, key } = initial else {
        return None;
    };
    let Expr::Object { properties } = object.as_ref() else {
        return None;
    };
    let Expr::Literal {
        value: Value::String(locale),
    } = key.as_ref()
    else {
        return None;
    };
    let catalog = properties.get(locale).and_then(partial_json)?;
    Some((locale.clone(), catalog))
}

fn opaque_texts<'a>(expr: &'a Expr, out: &mut BTreeSet<&'a str>) {
    match expr {
        Expr::Opaque { text, .. } => {
            out.insert(text);
        }
        Expr::Array { items } => {
            for item in items {
                opaque_texts(item, out);
            }
        }
        Expr::Object { properties } => {
            for value in properties.values() {
                opaque_texts(value, out);
            }
        }
        Expr::Index { object, key } | Expr::OptionalIndex { object, key } => {
            opaque_texts(object, out);
            opaque_texts(key, out);
        }
        Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            opaque_texts(condition, out);
            opaque_texts(consequent, out);
            opaque_texts(alternate, out);
        }
        Expr::Unary { value, .. } => opaque_texts(value, out),
        Expr::Binary { left, right, .. } => {
            opaque_texts(left, out);
            opaque_texts(right, out);
        }
        Expr::Record { base, fields } => {
            if let Some(base) = base {
                opaque_texts(base, out);
            }
            for value in fields.values() {
                opaque_texts(value, out);
            }
        }
        Expr::Project { source, body, .. } => {
            opaque_texts(source, out);
            opaque_texts(body, out);
        }
        Expr::SelectRows { source, equals, .. } => {
            opaque_texts(source, out);
            opaque_texts(equals, out);
        }
        Expr::Entries { source } | Expr::MapPairs { source } => opaque_texts(source, out),
        _ => {}
    }
}

fn insert_state_value(
    slots: &mut Map<String, Value>,
    expressions: &mut Map<String, Value>,
    slot_provenance: &mut Map<String, Value>,
    expression_provenance: &mut Map<String, Value>,
    slot_id: Option<&str>,
    expression: Option<&str>,
    value: Value,
    provenance: String,
) {
    if let Some(id) = slot_id {
        slots.entry(id).or_insert_with(|| value.clone());
        slot_provenance
            .entry(id)
            .or_insert_with(|| provenance.clone().into());
    }
    if let Some(text) = expression {
        expressions.entry(text).or_insert_with(|| value.clone());
        expression_provenance
            .entry(text)
            .or_insert_with(|| provenance.into());
    }
}

/// Build the product-defined first-visit state. Values come only from the state
/// contract itself (empty storage/query) or from a fallback/catalog value already present
/// in the extracted source model. Custom host globals deliberately receive no value.
fn generated_default_state(project: &Path, model: &SourceModel) -> Option<Value> {
    let mut slots = Map::new();
    let mut expressions = Map::new();
    let mut slot_provenance = Map::new();
    let mut expression_provenance = Map::new();
    let index_html = project.join("index.html");
    let static_archive = fs::read_to_string(&index_html).ok().map(|html| {
        html.contains("name=\"dui-static-archive\"") || html.contains("name='dui-static-archive'")
    });
    for component in &model.components {
        for slot in &component.slots {
            let at = location_label(&slot.location);
            if slot.kind == SlotKind::Query
                && matches!(slot.initial, Some(Expr::Literal { value: Value::Null }))
            {
                let key = slot.source.as_deref().unwrap_or(&slot.name);
                insert_state_value(
                    &mut slots,
                    &mut expressions,
                    &mut slot_provenance,
                    &mut expression_provenance,
                    Some(&slot.id),
                    None,
                    Value::Null,
                    format!("default state: URL query empty → no {key:?} parameter at {at}"),
                );
            }
            if slot.name == "staticDemo"
                && slot.source.as_deref() == Some("isStaticArchiveMode()")
                && let Some(present) = static_archive
            {
                let evidence = if present {
                    "static archive meta tag is declared"
                } else {
                    "no static archive meta tag is declared"
                };
                insert_state_value(
                    &mut slots,
                    &mut expressions,
                    &mut slot_provenance,
                    &mut expression_provenance,
                    Some(&slot.id),
                    None,
                    Value::Bool(present),
                    format!(
                        "default state: {evidence} in index.html → isStaticArchiveMode() at {at}"
                    ),
                );
            }
            if slot.name == "locale"
                && slot.source.as_deref() == Some("useI18n()")
                && let Some(Expr::Literal {
                    value: Value::String(locale),
                }) = &slot.initial
            {
                insert_state_value(
                    &mut slots,
                    &mut expressions,
                    &mut slot_provenance,
                    &mut expression_provenance,
                    Some(&slot.id),
                    None,
                    Value::String(locale.clone()),
                    format!(
                        "default state: locale {locale:?} is the source-declared i18n fallback at {at}"
                    ),
                );
            }
            if slot.name == "t"
                && slot.source.as_deref() == Some("useI18n()")
                && let Some(initial) = &slot.initial
                && let Some((locale, catalog)) = catalog_value(initial)
            {
                insert_state_value(
                    &mut slots,
                    &mut expressions,
                    &mut slot_provenance,
                    &mut expression_provenance,
                    Some(&slot.id),
                    None,
                    catalog,
                    format!(
                        "default state: locale {locale:?} is the source-declared i18n fallback at {at}"
                    ),
                );
            }
            if let Some(initial) = &slot.initial {
                let mut texts = BTreeSet::new();
                opaque_texts(initial, &mut texts);
                for text in texts {
                    let trimmed = text.trim();
                    let (value, rule) = if trimmed == "location.search" {
                        (
                            Value::String(String::new()),
                            "URL query empty → location.search is empty".to_owned(),
                        )
                    } else if trimmed.starts_with("localStorage.getItem(")
                        || trimmed.starts_with("window.localStorage.getItem(")
                    {
                        (
                            Value::Null,
                            "localStorage empty → getItem is null".to_owned(),
                        )
                    } else if trimmed.starts_with("new URLSearchParams(location.search).get(") {
                        (
                            Value::Null,
                            "URL query empty → search parameter is null".to_owned(),
                        )
                    } else {
                        continue;
                    };
                    insert_state_value(
                        &mut slots,
                        &mut expressions,
                        &mut slot_provenance,
                        &mut expression_provenance,
                        None,
                        Some(text),
                        value,
                        format!("default state: {rule} at {at}"),
                    );
                }
            }
        }
    }
    let mut state = Map::new();
    if !slots.is_empty() {
        state.insert("slots".into(), Value::Object(slots));
    }
    if !expressions.is_empty() {
        state.insert("expressions".into(), Value::Object(expressions));
    }
    let mut provenance = Map::new();
    if !slot_provenance.is_empty() {
        provenance.insert("slots".into(), Value::Object(slot_provenance));
    }
    if !expression_provenance.is_empty() {
        provenance.insert("expressions".into(), Value::Object(expression_provenance));
    }
    state.insert("provenance".into(), Value::Object(provenance));
    let mut states = Map::new();
    states.insert("default".into(), Value::Object(state));
    Some(json!({"defaultState":"default","states":states}))
}

fn merge_state_generated(generated: &mut Value, configured: &Value) {
    let Some(generated_states) = generated
        .get_mut("states")
        .and_then(Value::as_object_mut)
        .and_then(|states| states.get_mut("default"))
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let Some(configured_state) = configured
        .get("states")
        .and_then(Value::as_object)
        .and_then(|states| states.get("default"))
        .and_then(Value::as_object)
    else {
        return;
    };
    for field in ["slots", "expressions"] {
        let Some(configured_values) = configured_state.get(field).and_then(Value::as_object) else {
            continue;
        };
        let generated_values = generated_states
            .entry(field)
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(generated_values) = generated_values.as_object_mut() else {
            continue;
        };
        let overridden = configured_values.keys().cloned().collect::<Vec<_>>();
        for (key, value) in configured_values {
            generated_values.insert(key.clone(), value.clone());
        }
        if let Some(provenance) = generated_states
            .get_mut("provenance")
            .and_then(Value::as_object_mut)
            .and_then(|p| p.get_mut(field))
            .and_then(Value::as_object_mut)
        {
            for key in overridden {
                provenance.remove(&key);
            }
        }
    }
}

fn with_generated_default(configured: Option<Value>, generated: Option<Value>) -> Option<Value> {
    let Some(mut generated) = generated else {
        return configured;
    };
    let Some(mut configured) = configured else {
        return Some(generated);
    };
    merge_state_generated(&mut generated, &configured);
    if let (Some(configured_states), Some(generated_states)) = (
        configured.get_mut("states").and_then(Value::as_object_mut),
        generated.get_mut("states").and_then(Value::as_object_mut),
    ) {
        for (name, state) in generated_states {
            if name == "default" {
                configured_states.insert(name.clone(), state.clone());
            } else {
                configured_states.entry(name).or_insert(state.clone());
            }
        }
    }
    if configured.get("defaultState").is_none() {
        configured["defaultState"] = json!("default");
    }
    Some(configured)
}

/// Read, normalize, and validate the project-supplied source renderer inputs for one
/// extraction. A malformed or unmatched input is a CLI error rather than a silent placeholder
/// because the value was explicit reviewer evidence.
pub(crate) fn configured(
    project: &Path,
    model: &SourceModel,
) -> Result<Option<Value>, (u8, Value)> {
    configured_with_root(project, project, model)
}

/// Member-local fixture files may still use the app-relative identifiers from older maps.
pub(crate) fn configured_with_root(
    project: &Path,
    source_root: &Path,
    model: &SourceModel,
) -> Result<Option<Value>, (u8, Value)> {
    let generated = generated_default_state(project, model);
    let manifest_path = project.join("dui.json");
    let Ok(manifest_bytes) = fs::read(&manifest_path) else {
        return Ok(with_generated_default(None, generated));
    };
    let manifest: Value = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| failure(2, &format!("invalid dui.json: {e}")))?;
    let Some(configured) = manifest.get("sourceInputs") else {
        return Ok(with_generated_default(None, generated));
    };
    let raw = if let Some(file) = configured.as_str() {
        let path = input_file(project, file)?;
        serde_json::from_slice(&fs::read(&path).map_err(|e| failure(2, &e.to_string()))?)
            .map_err(|e| invalid(format!("{}: {e}", path.display())))?
    } else {
        configured.clone()
    };
    let mut normalized = normalized(&raw)?;
    if project != source_root
        && let Ok(member) = project.strip_prefix(source_root)
    {
        let ids: BTreeSet<&str> = model
            .components
            .iter()
            .flat_map(|c| c.slots.iter().map(|s| s.id.as_str()))
            .collect();
        for state in normalized["states"]
            .as_object_mut()
            .into_iter()
            .flat_map(|states| states.values_mut())
        {
            if let Some(slots) = state.get_mut("slots").and_then(Value::as_object_mut) {
                for old in slots
                    .keys()
                    .filter(|id| !ids.contains(id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>()
                {
                    let new = format!("{}/{}", member.display(), old);
                    if ids.contains(new.as_str()) {
                        if slots.contains_key(&new) {
                            return Err(invalid(format!("duplicate slot after qualifying {old}")));
                        }
                        if let Some(value) = slots.remove(&old) {
                            slots.insert(new, value);
                        }
                    }
                }
            }
        }
    }
    validate_references(model, &normalized)?;
    Ok(with_generated_default(Some(normalized), generated))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalization_rejects_typos_and_bad_default_states() {
        assert!(normalized(&json!({"states":{"populated":{"slots":{"a":1}}}})).is_ok());
        assert!(normalized(&json!({"states":{"populated":{"slot":{"a":1}}}})).is_err());
        assert!(
            normalized(&json!({"defaultState":"missing","states":{"populated":{"slots":{"a":1}}}}))
                .is_err()
        );
    }
}
