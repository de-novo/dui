//! Declared built-server contracts. The literals live in rules/server-render.json so the
//! generic execution helper applies data rather than embedding framework construction rules.

use serde_json::Value;

pub(crate) fn contracts() -> Option<Value> {
    serde_json::from_str(include_str!("../../../rules/server-render.json")).ok()
}

pub(crate) fn contract(stack: &str) -> Option<Value> {
    contracts()?.get(stack)?.clone().into()
}
