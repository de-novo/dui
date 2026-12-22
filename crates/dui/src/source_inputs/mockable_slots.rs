//! Owns the slots whose values can be mocked, with their type and evidence.

use super::{compiler_answers::compiler_shapes, type_queries::mock_candidates};
use dui_core::{
    source_model::{Expr, SourceModel},
    state_domain::FiniteDomain,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
pub(super) struct MockInput {
    pub(super) slot_id: String,
    pub(super) component_id: String,
    pub(super) component_name: String,
    pub(super) slot_name: String,
    pub(super) type_name: String,
    pub(super) shape: Value,
    pub(super) syntax_shape: Value,
    pub(super) legacy_compiler_evidence: bool,
    pub(super) location: dui_core::source_model::Location,
    pub(super) first_visit: bool,
    pub(super) environment_conditional_first_visit: bool,
    pub(super) measurement: bool,
    pub(super) measured_control: Option<FiniteDomain>,
}

fn expr_has_environment_fact(expr: &Expr) -> bool {
    fn json_has_environment(value: &Value) -> bool {
        match value {
            Value::Object(object) => {
                object.get("kind").and_then(Value::as_str) == Some("environment")
                    || object.values().any(json_has_environment)
            }
            Value::Array(items) => items.iter().any(json_has_environment),
            _ => false,
        }
    }
    serde_json::to_value(expr).is_ok_and(|value| json_has_environment(&value))
}

fn shape_from_model_type(
    ty: &dui_core::source_model::TypeRef,
    schemas: &BTreeMap<String, &dui_core::source_model::ItemSchema>,
    depth: usize,
) -> Value {
    use dui_core::source_model::TypeRef as T;
    if depth > 6 {
        return json!({"kind":"unknown"});
    }
    match ty {
        T::Boolean => json!({"kind":"boolean"}),
        T::String => json!({"kind":"string"}),
        T::Number => json!({"kind":"number"}),
        T::Enum { values } => {
            json!({"kind":"union","members":values.iter().map(|value| json!({"kind":"literal","value":value})).collect::<Vec<_>>()})
        }
        T::Array { item } => {
            json!({"kind":"array","item":shape_from_model_type(item, schemas, depth + 1)})
        }
        T::Object { schema } => {
            let Some(item_schema) = schemas.get(schema) else {
                return json!({"kind":"unknown"});
            };
            let fields = item_schema
                .fields
                .iter()
                .map(|field| {
                    json!({
                        "name": field.name,
                        "optional": field.optional,
                        "shape": shape_from_model_type(&field.ty, schemas, depth + 1),
                    })
                })
                .collect::<Vec<_>>();
            json!({"kind":"object","fields":fields})
        }
        T::Node | T::Function | T::Unknown { .. } => json!({"kind":"unknown"}),
    }
}

pub(super) fn mock_inputs(model: &SourceModel, oracle: Option<&Value>) -> Vec<MockInput> {
    let schemas: BTreeMap<String, &dui_core::source_model::ItemSchema> = model
        .item_schemas
        .iter()
        .map(|schema| (schema.id.clone(), schema))
        .collect();
    let compiler = compiler_shapes(oracle);
    let candidates: BTreeSet<String> = mock_candidates(model, true)
        .into_iter()
        .map(|(_, slot)| slot)
        .collect();
    let mut out = Vec::new();
    for component in &model.components {
        for slot in &component.slots {
            if !candidates.contains(&slot.id) {
                continue;
            }
            let syntax_shape = shape_from_model_type(&slot.ty, &schemas, 0);
            let fallback_type_name = match &slot.ty {
                dui_core::source_model::TypeRef::Unknown { text } => text.clone(),
                _ => None,
            }
            .unwrap_or_else(|| match slot.ty {
                dui_core::source_model::TypeRef::Boolean => "boolean".into(),
                dui_core::source_model::TypeRef::String => "string".into(),
                dui_core::source_model::TypeRef::Number => "number".into(),
                dui_core::source_model::TypeRef::Enum { .. } => "enum".into(),
                dui_core::source_model::TypeRef::Array { .. } => "array".into(),
                dui_core::source_model::TypeRef::Object { .. } => "object".into(),
                dui_core::source_model::TypeRef::Node => "node".into(),
                dui_core::source_model::TypeRef::Function => "function".into(),
                dui_core::source_model::TypeRef::Unknown { .. } => "unknown".into(),
            });
            let compiler_shape = compiler.get(&slot.id).filter(|(_, _, checked, _)| *checked);
            let legacy_compiler_evidence = compiler_shape
                .map(|(_, _, _, legacy)| *legacy)
                .unwrap_or(false);
            let (type_name, shape) = compiler_shape
                .map(|(ty, shape, _, _)| (ty.clone(), shape.clone()))
                .unwrap_or_else(|| (fallback_type_name, syntax_shape.clone()));
            out.push(MockInput {
                slot_id: slot.id.clone(),
                component_id: component.id.clone(),
                component_name: component.name.clone(),
                slot_name: slot.name.clone(),
                type_name,
                shape,
                syntax_shape,
                legacy_compiler_evidence,
                location: slot.location.clone(),
                first_visit: slot.first_visit.is_some(),
                environment_conditional_first_visit: slot
                    .first_visit
                    .as_ref()
                    .is_some_and(expr_has_environment_fact),
                measurement: slot.measurement.is_some(),
                measured_control: None,
            });
        }
    }
    let domains: BTreeMap<String, FiniteDomain> = out
        .iter()
        .filter(|input| input.measurement)
        .filter_map(|input| {
            FiniteDomain::from_shape(&input.shape).map(|domain| (input.slot_id.clone(), domain))
        })
        .collect();
    let model_slots: BTreeMap<&str, &dui_core::source_model::Slot> = model
        .components
        .iter()
        .flat_map(|component| component.slots.iter().map(|slot| (slot.id.as_str(), slot)))
        .collect();
    for input in &mut out {
        if !input.measurement {
            continue;
        }
        let Some(domain) = domains.get(&input.slot_id).cloned() else {
            continue;
        };
        let depends_on_finite = model_slots
            .get(input.slot_id.as_str())
            .and_then(|slot| slot.measurement.as_ref())
            .is_some_and(|measurement| {
                measurement
                    .depends_on
                    .iter()
                    .any(|dependency| domains.contains_key(dependency))
            });
        input.measured_control = (!depends_on_finite).then_some(domain);
    }
    out.sort_by_key(|input| input.measured_control.is_none());
    out
}
