//! The published demo: its staged copy and the evidence for its screens.
mod evidence;
pub(crate) mod stage;

use crate::Result;
use serde_json::Value;

/// The items of an optional list. A missing or `null` list has none. Any other value would hide
/// evidence that a check must see.
fn rows<'a>(value: &'a Value, key: &str) -> Result<&'a [Value]> {
    match &value[key] {
        Value::Null => Ok(&[]),
        Value::Array(items) => Ok(items),
        Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_) => {
            Err(format!("Expected a list of {key}").into())
        }
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}
