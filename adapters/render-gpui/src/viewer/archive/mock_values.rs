//! Makes list items from declared types.

use dui_core::source_model::{ItemSchema, TypeRef};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Deterministically synthesize one mock item value strictly from declared `TypeRef`
/// and `ItemSchema` facts. Unknown, node, function, or missing-schema types return
/// `None` so they stay explicit placeholders and are never invented.
pub(crate) fn generate_mock_value(
    ty: &TypeRef,
    schemas: &BTreeMap<String, ItemSchema>,
    field_name: &str,
    item_index: usize,
    depth: usize,
) -> Option<Value> {
    if depth > 6 {
        return None;
    }
    match ty {
        TypeRef::Boolean => Some(Value::Bool(item_index % 2 == 1)),
        TypeRef::Number => Some(json!(item_index)),
        TypeRef::String => Some(json!(format!("mock {field_name} {item_index}"))),
        TypeRef::Enum { values } => {
            (!values.is_empty()).then(|| values[(item_index - 1) % values.len()].clone())
        }
        TypeRef::Array { item } => Some(
            generate_mock_value(item, schemas, field_name, item_index, depth + 1)
                .map_or_else(|| json!([]), |entry| json!([entry])),
        ),
        TypeRef::Object { schema } => {
            let item_schema = schemas.get(schema)?;
            let mut map = Map::new();
            for field in &item_schema.fields {
                if let Some(val) =
                    generate_mock_value(&field.ty, schemas, &field.name, item_index, depth + 1)
                {
                    map.insert(field.name.clone(), val);
                }
            }
            Some(Value::Object(map))
        }
        TypeRef::Node | TypeRef::Function | TypeRef::Unknown { .. } => None,
    }
}
