//! JavaScript operators on runtime values. `None` is an unknown result.

use super::js_number::{js_number, type_of};
use super::js_value::{has_own, is_scalar, runtime_number, runtime_string, same_json, truthy};
use super::value::RuntimeValue as V;
use std::cmp::Ordering;

pub(crate) fn is_nullish(value: &V) -> bool {
    matches!(value, V::Null | V::Undefined)
}

pub(crate) fn unary(operator: &str, value: &V) -> Option<V> {
    match operator {
        "!" => Some(V::Bool(!truthy(value))),
        "typeof" => Some(V::String(type_of(value).into())),
        "-" => runtime_number(value).map(|number| V::Number(-number)),
        _ => None,
    }
}

/// An operator that always reads both operands.
pub(crate) fn binary(operator: &str, left: &V, right: &V) -> Option<V> {
    match operator {
        "+" => add(left, right),
        "-" | "*" | "/" | "%" => {
            arithmetic(operator, runtime_number(left)?, runtime_number(right)?).map(V::Number)
        }
        "===" => Some(V::Bool(same_json(left, right))),
        "!==" => Some(V::Bool(!same_json(left, right))),
        "==" => loosely_equal(left, right).map(V::Bool),
        "!=" => loosely_equal(left, right).map(|equal| V::Bool(!equal)),
        ">" => compare(left, right, Ordering::is_gt),
        ">=" => compare(left, right, Ordering::is_ge),
        "<" => compare(left, right, Ordering::is_lt),
        "<=" => compare(left, right, Ordering::is_le),
        "in" => {
            let key = runtime_string(left)?;
            let V::Object(object) = right else {
                return None;
            };
            has_own(object, &key).map(V::Bool)
        }
        _ => None,
    }
}

fn add(left: &V, right: &V) -> Option<V> {
    if !matches!(left, V::String(_)) && !matches!(right, V::String(_)) {
        return Some(V::Number(runtime_number(left)? + runtime_number(right)?));
    }
    let text = |value: &V| match value {
        V::Null => Some("null".to_owned()),
        V::Undefined => Some("undefined".to_owned()),
        V::String(value) => Some(value.clone()),
        V::Number(_) => Some(runtime_string(value).unwrap_or_default()),
        V::Bool(value) => Some(value.to_string()),
        _ => None,
    };
    Some(V::String(format!("{}{}", text(left)?, text(right)?)))
}

fn arithmetic(operator: &str, left: f64, right: f64) -> Option<f64> {
    if !left.is_finite() || !right.is_finite() {
        return None;
    }
    let value = match operator {
        "-" => left - right,
        "*" => left * right,
        "/" if right != 0.0 => left / right,
        "%" if right != 0.0 => left % right,
        _ => return None,
    };
    value.is_finite().then_some(value)
}

fn loosely_equal(left: &V, right: &V) -> Option<bool> {
    if is_nullish(left) || is_nullish(right) {
        return Some(is_nullish(left) && is_nullish(right));
    }
    let same_type = is_scalar(left)
        && is_scalar(right)
        && std::mem::discriminant(left) == std::mem::discriminant(right);
    same_type.then(|| same_json(left, right))
}

/// Strings compare by UTF-16 unit, other values as numbers. NaN compares with nothing.
fn compare(left: &V, right: &V, holds: fn(Ordering) -> bool) -> Option<V> {
    let ordering = if let (V::String(left), V::String(right)) = (left, right) {
        Some(left.encode_utf16().cmp(right.encode_utf16()))
    } else {
        js_number(left)?.partial_cmp(&js_number(right)?)
    };
    Some(V::Bool(ordering.is_some_and(holds)))
}
