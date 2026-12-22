//! Owns the default state that the source itself proves.

use super::assets::collect_static_asset_refs;
use dui_core::source_model::{Expr, SlotKind, SourceModel};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

pub(super) fn location_label(location: &dui_core::source_model::Location) -> String {
    format!("{}:{}", location.file, location.line)
}

/// Convert the closed literal parts of a modeled catalog object. Opaque function entries
/// stay absent rather than becoming invented strings or executable values.
pub(super) fn partial_json(expr: &Expr) -> Option<Value> {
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
        Expr::Function { body, .. } => opaque_texts(body, out),
        Expr::Call { callee, arguments } => {
            opaque_texts(callee, out);
            for argument in arguments {
                opaque_texts(argument, out);
            }
        }
        Expr::Builtin { arguments, .. } => {
            for argument in arguments {
                opaque_texts(argument, out);
            }
        }
        Expr::SelectRows { source, equals, .. } => {
            opaque_texts(source, out);
            opaque_texts(equals, out);
        }
        Expr::Entries { source } | Expr::MapPairs { source } => opaque_texts(source, out),
        _ => {}
    }
}

struct StateValueTarget<'a> {
    slots: &'a mut Map<String, Value>,
    expressions: &'a mut Map<String, Value>,
    slot_provenance: &'a mut Map<String, Value>,
    expression_provenance: &'a mut Map<String, Value>,
}

fn insert_state_value(
    target: &mut StateValueTarget<'_>,
    slot_id: Option<&str>,
    expression: Option<&str>,
    value: Value,
    provenance: String,
) {
    if let Some(id) = slot_id {
        target.slots.entry(id).or_insert_with(|| value.clone());
        target
            .slot_provenance
            .entry(id)
            .or_insert_with(|| provenance.clone().into());
    }
    if let Some(text) = expression {
        target
            .expressions
            .entry(text)
            .or_insert_with(|| value.clone());
        target
            .expression_provenance
            .entry(text)
            .or_insert_with(|| provenance.into());
    }
}

fn first_visit_input_value(project: &Path, model: &SourceModel, expr: &Expr) -> Option<Value> {
    let encoded = serde_json::to_value(expr).ok()?;
    let mut refs = BTreeMap::new();
    collect_static_asset_refs(&encoded, &mut refs);
    let mut assets = BTreeMap::new();
    for (sha256, path) in refs {
        let bytes = fs::read(project.join(path)).ok()?;
        assets.insert(sha256, serde_json::from_slice(&bytes).ok()?);
    }
    dui_expand::evaluate_static_expression(model, expr, assets)
}

pub(super) fn generated_default_state(project: &Path, model: &SourceModel) -> Option<Value> {
    let mut slots = Map::new();
    let mut expressions = Map::new();
    let mut slot_provenance = Map::new();
    let mut expression_provenance = Map::new();
    let mut target = StateValueTarget {
        slots: &mut slots,
        expressions: &mut expressions,
        slot_provenance: &mut slot_provenance,
        expression_provenance: &mut expression_provenance,
    };
    for component in &model.components {
        for slot in &component.slots {
            let at = location_label(&slot.location);
            if slot.kind == SlotKind::Query
                && matches!(slot.initial, Some(Expr::Literal { value: Value::Null }))
            {
                let key = slot.source.as_deref().unwrap_or(&slot.name);
                insert_state_value(
                    &mut target,
                    Some(&slot.id),
                    None,
                    Value::Null,
                    format!("default state: URL query empty → no {key:?} parameter at {at}"),
                );
            }
            if let Some(Expr::StaticAsset { sha256, path }) = &slot.initial {
                insert_state_value(
                    &mut target,
                    Some(&slot.id),
                    None,
                    json!({"$asset":sha256}),
                    format!("static-asset: {path}"),
                );
            }
            if let Some(first_visit) = &slot.first_visit
                && let Some(value) = first_visit_input_value(project, model, first_visit)
            {
                insert_state_value(
                    &mut target,
                    Some(&slot.id),
                    None,
                    value,
                    format!(
                        "default state: first client external-store snapshot proven from project source at {at}"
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
                    &mut target,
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
                    &mut target,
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
                        &mut target,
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

pub(super) fn with_generated_default(
    configured: Option<Value>,
    generated: Option<Value>,
) -> Option<Value> {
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

#[cfg(test)]
mod tests {
    use crate::source_inputs::configured_with_root;
    use dui_core::source_model::SourceModel;
    use serde_json::{Value, json};

    #[test]
    fn proven_first_visit_snapshots_enter_only_the_default_layer() {
        let mut raw: Value = serde_json::from_str(include_str!(
            "../../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        let slot_id = "src/routes/login.tsx#LoginPage.session";
        let slot = raw["components"]
            .as_array_mut()
            .expect("components")
            .iter_mut()
            .flat_map(|component| component["slots"].as_array_mut().expect("slots").iter_mut())
            .find(|slot| slot["id"] == json!(slot_id))
            .expect("slot");
        slot["firstVisit"] = json!({"kind":"literal","value":false});
        let model: SourceModel = serde_json::from_value(raw).expect("model");
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root(dir.path(), dir.path(), &model)
            .expect("inputs")
            .expect("generated");
        assert_eq!(inputs["states"]["default"]["slots"][slot_id], json!(false));
        assert!(
            inputs["states"]["default"]["provenance"]["slots"][slot_id]
                .as_str()
                .expect("provenance")
                .starts_with("default state: first client external-store snapshot")
        );
        assert!(
            inputs["states"]
                .as_object()
                .expect("states")
                .keys()
                .all(|state| {
                    state == "default"
                        || !state.starts_with("mock:src/routes/login.tsx#LoginPage.session")
                })
        );
    }
    #[test]
    fn compiled_first_visit_pure_data_enters_only_the_default_layer() {
        let mut raw: Value = serde_json::from_str(include_str!(
            "../../../dui-expand/tests/fixtures/obora-shaped-model.json"
        ))
        .expect("fixture");
        let slot_id = "src/routes/login.tsx#LoginPage.session";
        let slot = raw["components"]
            .as_array_mut()
            .expect("components")
            .iter_mut()
            .flat_map(|component| component["slots"].as_array_mut().expect("slots").iter_mut())
            .find(|slot| slot["id"] == json!(slot_id))
            .expect("slot");
        slot["firstVisit"] = json!({
            "kind":"call",
            "callee":{
                "kind":"function",
                "parameters":[{"kind":"identifier","name":"raw"}],
                "body":{"kind":"object","properties":{
                    "total":{"kind":"index","object":{"kind":"binding","name":"raw"},"key":{"kind":"literal","value":"total"}}
                }}
            },
            "arguments":[{"kind":"literal","value":{"total":7}}]
        });
        let model: SourceModel = serde_json::from_value(raw).expect("model");
        let dir = tempfile::tempdir().expect("project");
        let inputs = configured_with_root(dir.path(), dir.path(), &model)
            .expect("inputs")
            .expect("generated");
        assert_eq!(
            inputs["states"]["default"]["slots"][slot_id],
            json!({"total":7.0})
        );
        assert!(
            inputs["states"]
                .as_object()
                .expect("states")
                .keys()
                .all(|name| name == "default" || !name.starts_with("mock:")),
            "compiled first-render data must not become a mock override"
        );
    }
}
