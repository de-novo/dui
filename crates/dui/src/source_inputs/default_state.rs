//! Owns the default state that the source itself proves.

use super::{assets::static_asset_paths, mockable_slots::MockInput};
use dui_core::source_model::{Expr, Location, Slot, SlotKind, SourceModel};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

fn location_label(location: &Location) -> String {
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

/// Values a state gives to slots and expressions, with where each one comes from. The first
/// value of a key stays.
#[derive(Default)]
struct StateValues {
    slots: Map<String, Value>,
    expressions: Map<String, Value>,
    slot_provenance: Map<String, Value>,
    expression_provenance: Map<String, Value>,
}

impl StateValues {
    fn set_slot(&mut self, id: &str, value: Value, provenance: String) {
        self.slots.entry(id).or_insert(value);
        self.slot_provenance
            .entry(id)
            .or_insert_with(|| provenance.into());
    }

    fn set_expression(&mut self, text: &str, value: Value, provenance: String) {
        self.expressions.entry(text).or_insert(value);
        self.expression_provenance
            .entry(text)
            .or_insert_with(|| provenance.into());
    }

    fn into_state(self) -> Value {
        let non_empty = |fields: [(&str, Map<String, Value>); 2]| -> Map<String, Value> {
            fields
                .into_iter()
                .filter(|(_, values)| !values.is_empty())
                .map(|(field, values)| (field.to_owned(), Value::Object(values)))
                .collect()
        };
        let mut state = non_empty([("slots", self.slots), ("expressions", self.expressions)]);
        let provenance = non_empty([
            ("slots", self.slot_provenance),
            ("expressions", self.expression_provenance),
        ]);
        state.insert("provenance".into(), Value::Object(provenance));
        Value::Object(state)
    }
}

fn first_visit_input_value(project: &Path, model: &SourceModel, expr: &Expr) -> Option<Value> {
    let encoded = serde_json::to_value(expr).ok()?;
    let mut assets = BTreeMap::new();
    for (sha256, path) in static_asset_paths(&encoded) {
        let bytes = fs::read(project.join(path)).ok()?;
        assets.insert(sha256, serde_json::from_slice(&bytes).ok()?);
    }
    dui_expand::evaluate_static_expression(model, expr, assets)
}

/// Build the product-defined first-visit state. Values come only from the state
/// contract itself (empty storage/query) or from a fallback/catalog value already present
/// in the extracted source model. Custom host globals deliberately receive no value.
pub(super) fn generated_default_state(project: &Path, model: &SourceModel) -> Option<Value> {
    let mut values = StateValues::default();
    for slot in model.components.iter().flat_map(|c| &c.slots) {
        set_proven_slot_value(&mut values, project, model, slot);
        set_first_visit_expressions(&mut values, slot);
    }
    Some(json!({"defaultState":"default","states":{"default": values.into_state()}}))
}

fn set_proven_slot_value(
    values: &mut StateValues,
    project: &Path,
    model: &SourceModel,
    slot: &Slot,
) {
    let at = location_label(&slot.location);
    if slot.kind == SlotKind::Query
        && matches!(slot.initial, Some(Expr::Literal { value: Value::Null }))
    {
        let key = slot.source.as_deref().unwrap_or(&slot.name);
        values.set_slot(
            &slot.id,
            Value::Null,
            format!("default state: URL query empty → no {key:?} parameter at {at}"),
        );
    }
    if let Some(Expr::StaticAsset { sha256, path }) = &slot.initial {
        values.set_slot(
            &slot.id,
            json!({"$asset":sha256}),
            format!("static-asset: {path}"),
        );
    }
    if let Some(first_visit) = &slot.first_visit
        && let Some(value) = first_visit_input_value(project, model, first_visit)
    {
        values.set_slot(
            &slot.id,
            value,
            format!(
                "default state: first client external-store snapshot proven from project source at {at}"
            ),
        );
    }
    if slot.source.as_deref() == Some("useI18n()")
        && let Some((locale, value)) = slot
            .initial
            .as_ref()
            .and_then(|initial| i18n_fallback(&slot.name, initial))
    {
        values.set_slot(
            &slot.id,
            value,
            format!(
                "default state: locale {locale:?} is the source-declared i18n fallback at {at}"
            ),
        );
    }
}

/// The source-declared locale and what it gives to the hook's `locale` or `t`.
fn i18n_fallback(slot_name: &str, initial: &Expr) -> Option<(String, Value)> {
    match (slot_name, initial) {
        (
            "locale",
            Expr::Literal {
                value: Value::String(locale),
            },
        ) => Some((locale.clone(), Value::String(locale.clone()))),
        ("t", _) => catalog_value(initial),
        _ => None,
    }
}

/// Browser reads whose first-visit answer is fixed: the URL query and storage are empty.
fn set_first_visit_expressions(values: &mut StateValues, slot: &Slot) {
    let mut texts = BTreeSet::new();
    if let Some(initial) = &slot.initial {
        opaque_texts(initial, &mut texts);
    }
    for text in texts {
        let read = text.trim();
        let (value, rule) = if read == "location.search" {
            (json!(""), "URL query empty → location.search is empty")
        } else if read.starts_with("localStorage.getItem(")
            || read.starts_with("window.localStorage.getItem(")
        {
            (Value::Null, "localStorage empty → getItem is null")
        } else if read.starts_with("new URLSearchParams(location.search).get(") {
            (Value::Null, "URL query empty → search parameter is null")
        } else {
            continue;
        };
        let at = location_label(&slot.location);
        values.set_expression(text, value, format!("default state: {rule} at {at}"));
    }
}

/// Gives the default state the first-render value of each measured control that the source
/// proves, unless the state sets the slot itself.
pub(super) fn add_measured_defaults(
    states: &mut Map<String, Value>,
    model: &SourceModel,
    measured_controls: &[&MockInput],
) {
    let Some(state) = states.get_mut("default").and_then(Value::as_object_mut) else {
        return;
    };
    for input in measured_controls {
        let Some((slot, value)) = first_render_value(model, input) else {
            continue;
        };
        let text = format!(
            "default state: first-render measured value proven from project source at {}",
            location_label(&slot.location)
        );
        fill_default(state, "slots", &slot.id, &value, Some(&json!(text)));
    }
}

fn first_render_value<'a>(model: &'a SourceModel, input: &MockInput) -> Option<(&'a Slot, Value)> {
    let slot = model
        .components
        .iter()
        .flat_map(|component| &component.slots)
        .find(|slot| slot.id == input.slot_id)?;
    let value = partial_json(slot.measurement.as_ref()?.first_render.as_ref()?)?;
    let is_possible = input.measured_control.as_ref()?.contains(&value);
    is_possible.then_some((slot, value))
}

/// The object below `key`, added when it is missing.
fn object_entry<'a>(
    object: &'a mut Map<String, Value>,
    key: &str,
) -> Option<&'a mut Map<String, Value>> {
    object
        .entry(key)
        .or_insert_with(|| json!({}))
        .as_object_mut()
}

/// A project-supplied value and its provenance always belong together. An
/// explicit null is just as authoritative as a non-empty value.
fn fill_default(
    state: &mut Map<String, Value>,
    field: &str,
    key: &str,
    value: &Value,
    source: Option<&Value>,
) {
    let Some(values) = object_entry(state, field) else {
        return;
    };
    let serde_json::map::Entry::Vacant(entry) = values.entry(key) else {
        return;
    };
    entry.insert(value.clone());
    if let Some(source) = source
        && let Some(provenance) =
            object_entry(state, "provenance").and_then(|origins| object_entry(origins, field))
    {
        provenance.insert(key.to_owned(), source.clone());
    }
}

fn fill_first_visit(declared: &mut Value, first: &Value) {
    let Some(state) = declared.as_object_mut() else {
        return;
    };
    for field in ["slots", "expressions"] {
        let Some(values) = first[field].as_object() else {
            continue;
        };
        for (key, value) in values {
            let source = first["provenance"][field].get(key);
            fill_default(state, field, key, value, source);
        }
    }
}

pub(super) fn with_generated_default(
    configured: Option<Value>,
    generated: Option<Value>,
) -> Option<Value> {
    let Some(generated) = generated else {
        return configured;
    };
    let Some(mut configured) = configured else {
        return Some(generated);
    };
    if let (Some(states), Some(generated_states)) = (
        configured.get_mut("states").and_then(Value::as_object_mut),
        generated.get("states").and_then(Value::as_object),
    ) {
        for (name, first) in generated_states {
            if name == "default"
                && let Some(declared) = states.get_mut(name)
            {
                // Preserve the project's execution plan, responses and environment.
                fill_first_visit(declared, first);
            } else {
                states.entry(name).or_insert_with(|| first.clone());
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
    fn first_visit_only_fills_missing_values_and_their_origins() {
        let generated = json!({"states":{"default":{
            "slots":{"a":1,"b":2,"c":3}, "expressions":{"code":true},
            "provenance":{"slots":{"a":"source a","b":"source b","c":"source c"},"expressions":{"code":"source code"}}
        }}});
        let declared = json!({"defaultState":"ready", "states":{
            "ready":{"slots":{"a":42}},
            "default":{
                "slots":{"a":null,"b":false},"expressions":{"code":false},
                "environment":{"language":"ko"},"textSelection":{"start":{"node":"n","offset":0},"end":{"node":"n","offset":2}},
                "execution":{"resources":{"/items":{"body":[]}}},
                "provenance":{"slots":{"b":"fixture"},"execution":{"resources":{"/items":"catalog"}}}
            }
        }});
        let mut expected = declared.clone();
        expected["states"]["default"]["slots"]["c"] = json!(3);
        expected["states"]["default"]["provenance"]["slots"]["c"] = json!("source c");
        assert_eq!(
            super::with_generated_default(Some(declared), Some(generated)),
            Some(expected)
        );
    }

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
