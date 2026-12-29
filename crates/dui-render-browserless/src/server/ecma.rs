//! ECMAScript conversions of JSON values. A built entry reads the text that
//! its own language would make of a declared value.
use serde_json::Value;

/// `String(value)`.
pub fn text(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => number(value.as_f64().unwrap_or(f64::NAN)),
        Value::String(value) => value.clone(),
        Value::Array(items) => join(items, ","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// `Array.prototype.join`, which leaves out what null would say.
pub fn join(items: &[Value], separator: &str) -> String {
    let words: Vec<_> = items
        .iter()
        .map(|item| {
            if item.is_null() {
                String::new()
            } else {
                text(item)
            }
        })
        .collect();
    words.join(separator)
}

/// Both languages choose the shortest digits; only the notation differs.
fn number(value: f64) -> String {
    if value == 0. {
        return "0".into();
    }
    if !value.is_finite() {
        return if value.is_nan() {
            "NaN"
        } else if value > 0. {
            "Infinity"
        } else {
            "-Infinity"
        }
        .into();
    }
    let scientific = format!("{:e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').expect("exponent");
    let digits = mantissa.replace('.', "");
    let point = exponent.parse::<i32>().expect("exponent") + 1;
    let length = digits.len() as i32;
    let sign = if value < 0. { "-" } else { "" };
    let zeros = |count: i32| "0".repeat(count.unsigned_abs() as usize);
    let body = match point {
        1..=21 if length <= point => digits + &zeros(point - length),
        1..=21 => {
            let (whole, part) = digits.split_at(point as usize);
            format!("{whole}.{part}")
        }
        -5..=0 => format!("0.{}{digits}", zeros(point)),
        _ => {
            let (first, rest) = digits.split_at(1);
            let dot = if rest.is_empty() { "" } else { "." };
            format!("{first}{dot}{rest}e{:+}", point - 1)
        }
    };
    format!("{sign}{body}")
}

/// `Object.entries`: integer keys first and in order, then the others as declared.
pub fn entries(value: &Value) -> Vec<(String, Value)> {
    let mut items: Vec<(String, Value)> = match value {
        Value::Object(items) => items
            .iter()
            .map(|(name, item)| (name.clone(), item.clone()))
            .collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| (index.to_string(), item.clone()))
            .collect(),
        // Indexed strings expose one UTF-16 unit per property. A lone surrogate
        // becomes the replacement character, as in every conversion that follows.
        Value::String(text) => text
            .encode_utf16()
            .map(|unit| char::from_u32(unit.into()).unwrap_or(char::REPLACEMENT_CHARACTER))
            .enumerate()
            .map(|(index, unit)| (index.to_string(), unit.to_string().into()))
            .collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) => Vec::new(),
    };
    items.sort_by_key(|(name, _)| index(name).unwrap_or(u32::MAX));
    items
}

/// The number that a property name stands for, if it is one of an array.
fn index(name: &str) -> Option<u32> {
    let index = name.parse::<u32>().ok().filter(|&index| index < u32::MAX)?;
    (index.to_string() == name).then_some(index)
}

/// `encodeURIComponent`.
pub fn encode_component(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_have_the_notation_of_ecmascript() {
        for (value, expected) in [
            (json!(0), "0"),
            (json!(-0.0), "0"),
            (json!(2.0), "2"),
            (json!(-12.5), "-12.5"),
            (json!(1e20), "100000000000000000000"),
            (json!(1e21), "1e+21"),
            (json!(1.25e21), "1.25e+21"),
            (json!(0.000001), "0.000001"),
            (json!(1.5e-7), "1.5e-7"),
            (json!(5e-324), "5e-324"),
            (json!(9_007_199_254_740_993_u64), "9007199254740992"),
            (json!(u64::MAX), "18446744073709552000"),
        ] {
            assert_eq!(text(&value), expected);
        }
    }

    #[test]
    fn nested_values_and_components_are_converted_as_a_script_would() {
        assert_eq!(
            text(&json!([1, [null, true], {}])),
            "1,,true,[object Object]"
        );
        assert_eq!(
            join(&[json!("a"), json!(null), json!([1, 2])], ", "),
            "a, , 1,2"
        );
        assert_eq!(encode_component("a b+!()/한"), "a%20b%2B!()%2F%ED%95%9C");
    }

    #[test]
    fn only_canonical_indexes_come_first() {
        let names = |value: &Value| -> Vec<String> {
            entries(value).into_iter().map(|(name, _)| name).collect()
        };
        assert_eq!(names(&json!({"10": 0, "2": 0}))[..], ["2", "10"]);
        assert_eq!(index("4294967294"), Some(4_294_967_294));
        for name in ["4294967295", "02", "-1", "+1", ""] {
            assert_eq!(index(name), None, "{name}");
        }
        assert_eq!(
            entries(&json!("a😀")),
            [("0", "a"), ("1", "�"), ("2", "�")].map(|(name, unit)| (name.to_owned(), json!(unit)))
        );
        assert!(entries(&json!(5)).is_empty());
    }
}
