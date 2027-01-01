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
        // Nothing of a set is in its JSON.
        Value::List(_) if is_set(hold(value.clone())) => F::Record(Vec::new()),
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
