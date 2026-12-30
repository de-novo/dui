//! The published demo: its staged copy and the evidence for its screens.
mod archive;
mod browser;
pub(crate) mod build;
mod demo;
mod evidence;
mod expand;
pub(crate) mod export;
mod model;
mod private;
mod projection;
mod screens;
mod server;
pub(crate) mod stage;
#[cfg(test)]
mod tests;
pub(crate) mod verify;

use crate::Result;
use serde_json::{Map, Value};

/// The objects of a list that must exist. Any other value or item would hide evidence that a
/// check must see.
fn required<'a>(value: &'a Value, key: &str) -> Result<&'a [Value]> {
    value
        .get(key)
        .and_then(Value::as_array)
        .filter(|items| items.iter().all(Value::is_object))
        .map(Vec::as_slice)
        .ok_or_else(|| format!("Expected a list of {key}").into())
}

/// The objects of an optional list. Only an object without the list, or with `null`, has none.
fn rows<'a>(value: &'a Value, key: &str) -> Result<&'a [Value]> {
    if value.is_object() && value[key].is_null() {
        return Ok(&[]);
    }
    required(value, key)
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}

/// A string that must exist. Another value never stands for an empty one.
fn string<'a>(value: &'a Value, key: &str) -> Result<&'a str> {
    value[key]
        .as_str()
        .ok_or_else(|| format!("Expected a string {key}").into())
}

/// The items of a list that may be absent.
fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

/// Removes a key and keeps the order of the others, so that an archive stays comparable.
fn omit(object: &mut Map<String, Value>, key: &str) {
    object.retain(|name, _| name != key);
}

/// The expanded models in the order of `VIEWPORTS`.
const MODELS: [&str; 2] = ["expanded-model.json", "expanded-model-1440x920.json"];
