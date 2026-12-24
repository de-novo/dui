//! Runtime values read from and written to JSON.

use super::value::{Eval, RuntimeObject, RuntimeValue};
use crate::options::InputExactness;
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::rc::Rc;

fn json_runtime_with_closed(value: &Value, closed: bool) -> RuntimeValue {
    match value {
        Value::Null => RuntimeValue::Null,
        Value::Bool(value) => RuntimeValue::Bool(*value),
        Value::Number(value) => RuntimeValue::Number(value.as_f64().unwrap_or(f64::NAN)),
        Value::String(value) => RuntimeValue::String(value.clone()),
        Value::Array(items) => RuntimeValue::Array(
            items
                .iter()
                .map(|item| json_runtime_with_closed(item, closed))
                .collect(),
        ),
        Value::Object(fields) => RuntimeValue::Object(Rc::new(RuntimeObject {
            excluded_keys: BTreeSet::new(),
            fields: fields
                .iter()
                .map(|(k, v)| (k.clone(), json_runtime_with_closed(v, closed)))
                .collect(),
            closed,
        })),
    }
}

pub(crate) fn json_runtime(value: &Value) -> RuntimeValue {
    json_runtime_with_closed(value, false)
}

pub(crate) fn exact_json_runtime(value: &Value) -> RuntimeValue {
    json_runtime_with_closed(value, true)
}

pub(crate) fn input_json_runtime(
    value: &Value,
    exactness: Option<&InputExactness>,
    inherited_exact: bool,
) -> RuntimeValue {
    let exact = inherited_exact || exactness.is_some_and(|exactness| exactness.exact);
    match value {
        Value::Array(items) => RuntimeValue::Array(
            items
                .iter()
                .enumerate()
                .map(|(index, item)| {
                    input_json_runtime(
                        item,
                        exactness.and_then(|exactness| exactness.array.get(index)),
                        exact,
                    )
                })
                .collect(),
        ),
        Value::Object(fields) => RuntimeValue::Object(Rc::new(RuntimeObject {
            excluded_keys: BTreeSet::new(),
            fields: fields
                .iter()
                .map(|(key, value)| {
                    (
                        key.clone(),
                        input_json_runtime(
                            value,
                            exactness.and_then(|exactness| exactness.object.get(key)),
                            exact,
                        ),
                    )
                })
                .collect(),
            closed: exact,
        })),
        _ => json_runtime_with_closed(value, false),
    }
}

pub(crate) fn runtime_json(value: &RuntimeValue) -> Option<Value> {
    match value {
        RuntimeValue::Null => Some(Value::Null),
        RuntimeValue::Bool(value) => Some(Value::Bool(*value)),
        RuntimeValue::Number(value) if value.is_finite() => {
            serde_json::Number::from_f64(*value).map(Value::Number)
        }
        RuntimeValue::String(value) => Some(Value::String(value.clone())),
        RuntimeValue::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(runtime_json(item).unwrap_or(Value::Null));
            }
            Some(Value::Array(out))
        }
        RuntimeValue::LocalArray(items) => {
            runtime_json(&RuntimeValue::Array(items.borrow().clone()))
        }
        RuntimeValue::LocalMap(entries) => {
            let entries = entries
                .borrow()
                .iter()
                .map(|(key, value)| {
                    Some(Value::Array(vec![runtime_json(key)?, runtime_json(value)?]))
                })
                .collect::<Option<Vec<_>>>()?;
            let mut out = Map::new();
            out.insert("$duiPureMap".into(), Value::Array(entries));
            Some(Value::Object(out))
        }
        RuntimeValue::Object(object) => {
            let mut out = Map::new();
            for (key, value) in &object.fields {
                if matches!(value, RuntimeValue::Undefined | RuntimeValue::Unknown) {
                    continue;
                }
                out.insert(key.clone(), runtime_json(value)?);
            }
            Some(Value::Object(out))
        }
        _ => None,
    }
}

pub(crate) fn lookup_path(value: &RuntimeValue, path: &[String]) -> Eval {
    let mut current = value.clone();
    for (index, key) in path.iter().enumerate() {
        let next = match &current {
            RuntimeValue::Object(object) => match object.fields.get(key) {
                Some(value) => Some(value.clone()),
                None if object.closed && index + 1 == path.len() => Some(RuntimeValue::Undefined),
                None => None,
            },
            RuntimeValue::String(text) if key == "length" => {
                Some(RuntimeValue::Number(text.encode_utf16().count() as f64))
            }
            RuntimeValue::Array(items) => {
                if key == "length" {
                    Some(RuntimeValue::Number(items.len() as f64))
                } else if let Ok(index) = key.parse::<usize>() {
                    items.get(index).cloned()
                } else {
                    None
                }
            }
            RuntimeValue::LocalArray(items) => {
                let items = items.borrow();
                if key == "length" || key == "size" {
                    Some(RuntimeValue::Number(items.len() as f64))
                } else if let Ok(index) = key.parse::<usize>() {
                    items.get(index).cloned()
                } else {
                    None
                }
            }
            RuntimeValue::LocalMap(entries) if key == "size" => {
                Some(RuntimeValue::Number(entries.borrow().len() as f64))
            }
            _ => None,
        };
        let Some(next) = next else {
            return Eval::unknown();
        };
        current = next;
    }
    if matches!(current, RuntimeValue::Unknown) {
        Eval::unknown()
    } else {
        Eval::known(current)
    }
}
