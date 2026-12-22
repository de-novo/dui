//! Owns the slots whose values can be mocked, with their type and evidence.

use super::{compiler_answers::compiler_shapes, type_queries::mock_candidates};
use dui_core::{
    source_model::{Expr, ItemSchema, Location, SourceModel, TypeRef},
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
    pub(super) location: Location,
    pub(super) first_visit: bool,
    pub(super) environment_conditional_first_visit: bool,
    pub(super) measurement: bool,
    pub(super) measured_control: Option<FiniteDomain>,
}

impl MockInput {
    /// Names the type a generated value comes from, and whether the slot measures the page.
    pub(super) fn provenance(&self) -> String {
        let origin = if self.measurement { "measured" } else { "mock" };
        format!(
            "{origin}: type {} at {}:{}",
            self.type_name, self.location.file, self.location.line
        )
    }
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
    ty: &TypeRef,
    schemas: &BTreeMap<String, &ItemSchema>,
    depth: usize,
) -> Value {
    if depth > 6 {
        return json!({"kind":"unknown"});
    }
    match ty {
        TypeRef::Boolean => json!({"kind":"boolean"}),
        TypeRef::String => json!({"kind":"string"}),
        TypeRef::Number => json!({"kind":"number"}),
        TypeRef::Enum { values } => {
            json!({"kind":"union","members":values.iter().map(|value| json!({"kind":"literal","value":value})).collect::<Vec<_>>()})
        }
        TypeRef::Array { item } => {
            json!({"kind":"array","item":shape_from_model_type(item, schemas, depth + 1)})
        }
        TypeRef::Object { schema } => {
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
        TypeRef::Node | TypeRef::Function | TypeRef::Unknown { .. } => json!({"kind":"unknown"}),
    }
}

pub(super) fn mock_inputs(model: &SourceModel, oracle: Option<&Value>) -> Vec<MockInput> {
    let schemas: BTreeMap<String, &ItemSchema> = model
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
            let checked = compiler.get(&slot.id).filter(|(_, _, checked, _)| *checked);
            let (type_name, shape, legacy_compiler_evidence) = match checked {
                Some((ty, shape, _, legacy)) => (ty.clone(), shape.clone(), *legacy),
                None => (model_type_name(&slot.ty), syntax_shape.clone(), false),
            };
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
    find_measured_controls(model, &mut out);
    out.sort_by_key(|input| input.measured_control.is_none());
    out
}

fn model_type_name(ty: &TypeRef) -> String {
    match ty {
        TypeRef::Boolean => "boolean",
        TypeRef::String => "string",
        TypeRef::Number => "number",
        TypeRef::Enum { .. } => "enum",
        TypeRef::Array { .. } => "array",
        TypeRef::Object { .. } => "object",
        TypeRef::Node => "node",
        TypeRef::Function => "function",
        TypeRef::Unknown { text } => text.as_deref().unwrap_or("unknown"),
    }
    .to_owned()
}

/// A measured slot with a finite set of values controls the screen, unless it follows another
/// such slot.
fn find_measured_controls(model: &SourceModel, inputs: &mut [MockInput]) {
    let domains: BTreeMap<String, FiniteDomain> = inputs
        .iter()
        .filter(|input| input.measurement)
        .filter_map(|input| {
            FiniteDomain::from_shape(&input.shape).map(|domain| (input.slot_id.clone(), domain))
        })
        .collect();
    let follows_another: BTreeSet<&str> = model
        .components
        .iter()
        .flat_map(|component| &component.slots)
        .filter(|slot| {
            slot.measurement.as_ref().is_some_and(|measurement| {
                measurement
                    .depends_on
                    .iter()
                    .any(|dependency| domains.contains_key(dependency))
            })
        })
        .map(|slot| slot.id.as_str())
        .collect();
    for input in inputs.iter_mut().filter(|input| input.measurement) {
        if !follows_another.contains(input.slot_id.as_str()) {
            input.measured_control = domains.get(&input.slot_id).cloned();
        }
    }
}
