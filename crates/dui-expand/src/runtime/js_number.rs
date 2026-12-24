//! Number built-ins, number formatting and JSON text.

use super::value::RuntimeValue;

pub(crate) fn json_stringify_pure(value: &RuntimeValue, in_array: bool) -> Option<String> {
    match value {
        RuntimeValue::Undefined => in_array.then(|| "null".to_owned()),
        RuntimeValue::Null => Some("null".into()),
        RuntimeValue::Bool(value) => Some(value.to_string()),
        RuntimeValue::String(value) => serde_json::to_string(value).ok(),
        RuntimeValue::Number(value) => {
            if !value.is_finite() {
                return Some("null".into());
            }
            if *value == 0.0 {
                return Some("0".into());
            }
            serde_json::Number::from_f64(*value).map(|number| number.to_string())
        }
        RuntimeValue::Array(items) => {
            let mut parts = Vec::with_capacity(items.len());
            for item in items {
                parts.push(json_stringify_pure(item, true)?);
            }
            Some(format!("[{}]", parts.join(",")))
        }
        RuntimeValue::LocalArray(items) => {
            let items = items.borrow();
            let mut parts = Vec::with_capacity(items.len());
            for item in items.iter() {
                parts.push(json_stringify_pure(item, true)?);
            }
            Some(format!("[{}]", parts.join(",")))
        }
        _ => None,
    }
}

pub(crate) fn js_number(value: &RuntimeValue) -> Option<f64> {
    match value {
        RuntimeValue::Undefined => Some(f64::NAN),
        RuntimeValue::Null => Some(0.0),
        RuntimeValue::Bool(value) => Some(if *value { 1.0 } else { 0.0 }),
        RuntimeValue::Number(value) => Some(*value),
        RuntimeValue::String(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                Some(0.0)
            } else {
                trimmed.parse::<f64>().ok().or(Some(f64::NAN))
            }
        }
        _ => None,
    }
}

fn exact_fixed_decimal_tie(value: f64, digits: i32) -> bool {
    if value == 0.0 || !value.is_finite() {
        return false;
    }
    let bits = value.abs().to_bits();
    let exponent_bits = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1_u64 << 52) - 1);
    let (mantissa, exponent) = if exponent_bits == 0 {
        (fraction, -1074)
    } else {
        ((1_u64 << 52) | fraction, exponent_bits - 1075)
    };
    mantissa.trailing_zeros() as i32 + exponent + digits + 1 == 0
}

fn round_fixed_decimal_tie_away(value: f64, digits: usize) -> Option<String> {
    let precise = format!("{:.*}", digits + 1, value.abs());
    let point = precise.find('.')?;
    let mut digits_text = precise
        .bytes()
        .filter(|byte| *byte != b'.')
        .collect::<Vec<_>>();
    let mut position = point as isize + digits as isize - 1;
    let mut carried = false;
    while position >= 0 {
        let digit = &mut digits_text[position as usize];
        if *digit == b'9' {
            *digit = b'0';
            position -= 1;
        } else {
            *digit += 1;
            break;
        }
    }
    if position < 0 {
        digits_text.insert(0, b'1');
        carried = true;
    }
    digits_text.pop();
    let point = point + usize::from(carried);
    let mut out = String::new();
    for (index, byte) in digits_text.iter().enumerate() {
        if digits > 0 && index == point {
            out.push('.');
        }
        out.push(*byte as char);
    }
    Some(out)
}

pub(crate) fn js_to_fixed(value: f64, digits: f64) -> Option<String> {
    if !value.is_finite()
        || !digits.is_finite()
        || digits.fract() != 0.0
        || !(0.0..=100.0).contains(&digits)
        || value.abs() >= 1e21
    {
        return None;
    }
    let digits = digits as usize;
    if value == 0.0 {
        return Some(if digits == 0 {
            "0".to_owned()
        } else {
            format!("0.{}", "0".repeat(digits))
        });
    }
    let magnitude = if exact_fixed_decimal_tie(value, digits as i32) {
        round_fixed_decimal_tie_away(value, digits)?
    } else {
        format!("{:.*}", digits, value.abs())
    };
    Some(if value < 0.0 {
        format!("-{magnitude}")
    } else {
        magnitude
    })
}

pub(crate) fn type_of(value: &RuntimeValue) -> &'static str {
    match value {
        RuntimeValue::Unknown | RuntimeValue::Undefined => "undefined",
        RuntimeValue::Null
        | RuntimeValue::Array(_)
        | RuntimeValue::LocalArray(_)
        | RuntimeValue::LocalMap(_)
        | RuntimeValue::Object(_) => "object",
        RuntimeValue::Bool(_) => "boolean",
        RuntimeValue::Number(_) => "number",
        RuntimeValue::String(_) => "string",
        RuntimeValue::NodeContent(_)
        | RuntimeValue::FunctionContent(_)
        | RuntimeValue::PureFunction(_) => "function",
    }
}
