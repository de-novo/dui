//! Owns sample values of a proven shape.

use serde_json::{Map, Value, json};

pub(super) fn scalar_shape_value(shape: &Value) -> Option<Value> {
    match shape.get("kind").and_then(Value::as_str)? {
        "literal" => shape.get("value").cloned(),
        "union" => shape
            .get("members")?
            .as_array()?
            .iter()
            .filter(|member| {
                member.get("kind").and_then(Value::as_str) != Some("literal")
                    || !member.get("value").is_some_and(Value::is_null)
            })
            .find_map(scalar_shape_value),
        "string" => Some(json!("mock value")),
        "boolean" => Some(json!(true)),
        "number" => Some(json!(1)),
        _ => None,
    }
}

pub(super) fn object_shape_value(shape: &Value, index: usize, depth: usize) -> Option<Value> {
    if depth > 7 {
        return None;
    }
    match shape.get("kind").and_then(Value::as_str)? {
        "object" => {
            let mut object = Map::new();
            for field in shape.get("fields")?.as_array()? {
                if field.get("optional").and_then(Value::as_bool) == Some(true) {
                    continue;
                }
                let name = field.get("name")?.as_str()?;
                object.insert(
                    name.to_owned(),
                    object_shape_value(field.get("shape")?, index, depth + 1)?,
                );
            }
            Some(Value::Object(object))
        }
        "array" => Some(Value::Array(
            (0..3)
                .map(|row| object_shape_value(shape.get("item")?, index + row + 1, depth + 1))
                .collect::<Option<Vec<_>>>()?,
        )),
        "union" => shape
            .get("members")?
            .as_array()?
            .iter()
            .filter(|member| {
                member.get("kind").and_then(Value::as_str) != Some("literal")
                    || !member.get("value").is_some_and(Value::is_null)
            })
            .find_map(|member| object_shape_value(member, index, depth + 1)),
        "literal" => shape.get("value").cloned(),
        "string" => Some(json!(format!("mock value {index}"))),
        "boolean" => Some(json!(index.is_multiple_of(2))),
        "number" => Some(json!(index + 1)),
        _ => None,
    }
}
