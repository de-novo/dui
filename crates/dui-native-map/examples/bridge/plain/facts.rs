//! Plain values as the facts of the shipped crate, and back.
use super::values::*;
use dui_native_map::foundation::fact::{FactValue as F, Number};

/// The fact that a value is, with its members in their order.
pub(super) fn fact_of(value: &Value) -> F {
    match value {
        Value::Missing | Value::Null | Value::Operation(_) => F::Null,
        Value::Bool(value) => F::Bool(*value),
        Value::Number(value) if value.is_finite() => F::Number(Number {
            // A fact has no -0, and a whole number is written without a fraction.
            value: value + 0.,
            whole: value.fract() == 0. && value.abs() < 1e21,
        }),
        Value::Number(_) => F::Null,
        Value::Text(text) => F::Text(text.to_string()),
        Value::Instant(time) => iso_text(*time).map_or(F::Null, F::Text),
        Value::List(_) => F::List(value.items().iter().map(fact_of).collect()),
        Value::Record(_) => F::Record(
            value
                .fields()
                .into_iter()
                .filter(|(_, value)| !matches!(value, Value::Missing | Value::Operation(_)))
                .map(|(name, value)| (name.to_string(), fact_of(&value)))
                .collect(),
        ),
    }
}
/// The JSON of a fact as the Node tools write it: a whole number has no fraction, because a reader
/// can tell `1` from `1.0`.
pub(super) fn written(fact: &F) -> String {
    let quoted = |text: &str| serde_json::Value::from(text).to_string();
    match fact {
        F::Null => "null".to_owned(),
        F::Bool(value) => value.to_string(),
        F::Number(number) => dui_native_map::foundation::number::js_text(number.value),
        F::Text(value) => quoted(value),
        F::List(items) => {
            let items: Vec<_> = items.iter().map(written).collect();
            format!("[{}]", items.join(","))
        }
        F::Record(fields) => {
            let member =
                |(name, value): &(String, F)| format!("{}:{}", quoted(name), written(value));
            let members: Vec<_> = fields.iter().map(member).collect();
            format!("{{{}}}", members.join(","))
        }
    }
}
/// The plain value of a fact.
pub(super) fn live(fact: &F) -> Js {
    match fact {
        F::Null => hold(Value::Null),
        F::Bool(value) => boolean(*value),
        F::Number(number) => numeric(number.value),
        F::Text(value) => text(value),
        F::List(items) => {
            let out = array();
            for item in items {
                append(out, live(item))
            }
            out
        }
        F::Record(entries) => {
            let out = fresh();
            for (name, item) in entries {
                set(out, text(name), live(item))
            }
            out
        }
    }
}
