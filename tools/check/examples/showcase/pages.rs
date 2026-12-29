//! The published demo: its staged copy and the evidence for its screens.
mod evidence;
pub(crate) mod stage;

use serde_json::Value;

/// The items of an array. Anything else has none.
fn rows(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}
