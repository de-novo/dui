//! Truthiness, equality and property reads on runtime values.

use super::value::{RuntimeObject, RuntimeValue};
use std::rc::Rc;

pub(crate) fn truthy(value: &RuntimeValue) -> bool {
    match value {
        RuntimeValue::Unknown | RuntimeValue::Undefined | RuntimeValue::Null => false,
        RuntimeValue::Bool(value) => *value,
        RuntimeValue::Number(value) => *value != 0.0 && !value.is_nan(),
        RuntimeValue::String(value) => !value.is_empty(),
        RuntimeValue::Array(_)
        | RuntimeValue::LocalArray(_)
        | RuntimeValue::LocalMap(_)
        | RuntimeValue::Object(_)
        | RuntimeValue::NodeContent(_)
        | RuntimeValue::FunctionContent(_)
        | RuntimeValue::PureFunction(_) => true,
    }
}

pub(crate) fn scalar_strict_equal(left: &RuntimeValue, right: &RuntimeValue) -> bool {
    match (left, right) {
        (RuntimeValue::Undefined, RuntimeValue::Undefined) => true,
        (RuntimeValue::Null, RuntimeValue::Null) => true,
        (RuntimeValue::Bool(left), RuntimeValue::Bool(right)) => left == right,
        (RuntimeValue::Number(left), RuntimeValue::Number(right)) => left == right,
        (RuntimeValue::String(left), RuntimeValue::String(right)) => left == right,
        _ => false,
    }
}

pub(crate) fn is_scalar(value: &RuntimeValue) -> bool {
    matches!(
        value,
        RuntimeValue::Undefined
            | RuntimeValue::Null
            | RuntimeValue::Bool(_)
            | RuntimeValue::Number(_)
            | RuntimeValue::String(_)
    )
}

pub(crate) fn same_json(left: &RuntimeValue, right: &RuntimeValue) -> bool {
    match (left, right) {
        (RuntimeValue::Undefined, RuntimeValue::Undefined) => true,
        (RuntimeValue::Null, RuntimeValue::Null) => true,
        (RuntimeValue::Bool(a), RuntimeValue::Bool(b)) => a == b,
        (RuntimeValue::Number(a), RuntimeValue::Number(b)) => {
            if a == &0.0 && b == &0.0 {
                a.is_sign_negative() == b.is_sign_negative()
            } else {
                a == b
            }
        }
        (RuntimeValue::String(a), RuntimeValue::String(b)) => a == b,
        (RuntimeValue::Array(a), RuntimeValue::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_json(a, b))
        }
        (RuntimeValue::LocalArray(a), RuntimeValue::LocalArray(b)) => {
            Rc::ptr_eq(a, b)
                || same_json(
                    &RuntimeValue::Array(a.borrow().clone()),
                    &RuntimeValue::Array(b.borrow().clone()),
                )
        }
        (RuntimeValue::LocalArray(a), RuntimeValue::Array(b))
        | (RuntimeValue::Array(b), RuntimeValue::LocalArray(a)) => same_json(
            &RuntimeValue::Array(a.borrow().clone()),
            &RuntimeValue::Array(b.clone()),
        ),
        (RuntimeValue::LocalMap(a), RuntimeValue::LocalMap(b)) => {
            if Rc::ptr_eq(a, b) {
                true
            } else {
                let a = a.borrow();
                let b = b.borrow();
                a.len() == b.len()
                    && a.iter()
                        .zip(b.iter())
                        .all(|((ak, av), (bk, bv))| same_json(ak, bk) && same_json(av, bv))
            }
        }
        (RuntimeValue::Object(a), RuntimeValue::Object(b)) => {
            a.fields.len() == b.fields.len()
                && a.fields
                    .iter()
                    .all(|(key, a)| b.fields.get(key).is_some_and(|b| same_json(a, b)))
        }
        (RuntimeValue::NodeContent(a), RuntimeValue::NodeContent(b)) => Rc::ptr_eq(a, b),
        (RuntimeValue::FunctionContent(a), RuntimeValue::FunctionContent(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

pub(crate) fn object_get<'a>(value: &'a RuntimeValue, key: &str) -> Option<&'a RuntimeValue> {
    match value {
        RuntimeValue::Object(object) => object.fields.get(key),
        _ => None,
    }
}

/// Whether an object has a key of its own. `None` when it may have more keys than are known.
pub(crate) fn has_own(object: &RuntimeObject, key: &str) -> Option<bool> {
    if object.fields.contains_key(key) {
        Some(true)
    } else {
        object.closed.then_some(false)
    }
}

/// The two items of a list entry that holds a key and a value.
pub(crate) fn pair_items(entry: &RuntimeValue) -> Option<(RuntimeValue, RuntimeValue)> {
    let [key, value] = <[RuntimeValue; 2]>::try_from(array_items(entry)?).ok()?;
    Some((key, value))
}

pub(crate) fn array_items(value: &RuntimeValue) -> Option<Vec<RuntimeValue>> {
    match value {
        RuntimeValue::Array(items) => Some(items.clone()),
        RuntimeValue::LocalArray(items) => Some(items.borrow().clone()),
        _ => None,
    }
}

pub(crate) fn runtime_number(value: &RuntimeValue) -> Option<f64> {
    match value {
        RuntimeValue::Number(value) => Some(*value),
        _ => None,
    }
}

pub(crate) fn runtime_string(value: &RuntimeValue) -> Option<String> {
    match value {
        RuntimeValue::String(value) => Some(value.clone()),
        RuntimeValue::Number(value) if value.is_finite() => {
            if value.fract() == 0.0 {
                Some(format!("{}", *value as i64))
            } else {
                Some(value.to_string())
            }
        }
        _ => None,
    }
}
