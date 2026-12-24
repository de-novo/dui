//! Built-ins of numbers.

use crate::runtime::js_number::{js_number, js_to_fixed};
use crate::runtime::js_value::runtime_number;
use crate::runtime::value::RuntimeValue as V;

pub(super) fn map_finite(values: &[V], change: fn(f64) -> f64) -> Option<V> {
    let [V::Number(value), ..] = values else {
        return None;
    };
    value.is_finite().then(|| V::Number(change(*value)))
}

/// `Math.round`: halves go up, and a negative number that rounds to zero keeps its sign.
pub(super) fn round_half_up(value: f64) -> f64 {
    let rounded = (value + 0.5).floor();
    if rounded == 0.0 && value.is_sign_negative() {
        -0.0
    } else {
        rounded
    }
}

pub(super) fn extreme(values: &[V], start: f64, pick: fn(f64, f64) -> f64) -> Option<V> {
    if values.is_empty() {
        return None;
    }
    let mut out = start;
    for value in values {
        let number = runtime_number(value)?;
        if number.is_nan() {
            return Some(V::Number(f64::NAN));
        }
        out = pick(out, number);
    }
    Some(V::Number(out))
}

pub(super) fn hypot(values: &[V]) -> Option<V> {
    let mut sum = 0.0;
    for value in values {
        let number = runtime_number(value).filter(|number| number.is_finite())?;
        sum += number * number;
    }
    Some(V::Number(sum.sqrt()))
}

pub(super) fn to_fixed(values: &[V]) -> Option<V> {
    let [V::Number(value), rest @ ..] = values else {
        return None;
    };
    let digits = match rest.first() {
        Some(digits) => js_number(digits)?,
        None => 0.0,
    };
    js_to_fixed(*value, digits).map(V::String)
}
