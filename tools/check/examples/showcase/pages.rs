//! The published demo: its archive, its staged copy and their verification.
pub(crate) mod build;
pub(crate) mod evidence;
pub(crate) mod graph;
pub(crate) mod media;
pub(crate) mod model;
pub(crate) mod public;
pub(crate) mod screens;
pub(crate) mod stage;
pub(crate) mod verify;

use serde_json::Value;

/// The items of an array. Anything else has none.
pub(crate) fn rows(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

pub(crate) fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}

pub(crate) fn is_true(value: &Value) -> bool {
    value == &Value::Bool(true)
}
