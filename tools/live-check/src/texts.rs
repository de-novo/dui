//! Compares two models.

use serde_json::Value;

/// The first place where two values differ, with what they have there.
pub fn difference(one: &Value, other: &Value) -> Option<String> {
    match (one, other) {
        (Value::Array(one), Value::Array(other)) if one.len() == other.len() => {
            let mut pairs = one.iter().zip(other).enumerate();
            pairs.find_map(|(index, (one, other))| {
                difference(one, other).map(|place| format!("/{index}{place}"))
            })
        }
        (Value::Object(one), Value::Object(other)) if one.keys().eq(other.keys()) => {
            let mut fields = one.iter();
            fields.find_map(|(name, one)| {
                difference(one, &other[name]).map(|place| format!("/{name}{place}"))
            })
        }
        (one, other) if one == other => None,
        (one, other) => {
            let short = |value: &Value| value.to_string().chars().take(200).collect::<String>();
            Some(format!(": {} and {}", short(one), short(other)))
        }
    }
}
