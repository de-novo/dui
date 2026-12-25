//! The model with its roles and state conditions settled, as the layout reads it.

use dui_core::source_model::SourceModel;
use serde::Deserialize;
use serde_json::Value;

/// The settled model, or `None` when it is the given one. Only a model that has a role, a
/// condition on the state or a value that points at another is read as a whole.
pub(crate) fn settled(model: &Value) -> Option<Value> {
    if !open(model) {
        return None;
    }
    let source = SourceModel::deserialize(model).ok()?;
    let shown = dui_core::source_model::settled(&source)?;
    serde_json::to_value(shown).ok()
}

fn open(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.iter().any(open),
        Value::Object(fields) => {
            fields.get("role").is_some_and(|role| role != "image")
                || fields
                    .get("when")
                    .is_some_and(|when| when.get("expr").is_some())
                || fields.get("property").is_some()
                    && fields.get("value").is_some_and(|value| {
                        value["kind"] == "token" || value["value"] == "inherit"
                    })
                || fields.values().any(open)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
    }
}
