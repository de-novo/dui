//! Text and number rules of the recorded inputs: both sides were written by a browser's
//! `JSON.stringify` and CSSOM, so whitespace, number text and rounding follow ECMAScript.

use serde_json::Value;

/// `\s` of ECMAScript as a class for the `regex` crate.
pub const SPACE: &str = r"[\s\x{FEFF}--\x{85}]";

pub fn is_space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

pub fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

pub fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_space).filter(|word| !word.is_empty())
}

/// One space for each run of whitespace, none at the ends.
pub fn collapse(text: &str) -> String {
    words(text).collect::<Vec<_>>().join(" ")
}

pub fn without_spaces(text: &str) -> String {
    text.chars().filter(|c| !is_space(*c)).collect()
}

/// The length a script sees, in UTF-16 units.
pub fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `parseFloat`: the longest decimal number the text starts with.
pub fn parse_float(text: &str) -> f64 {
    let text = text.trim_start_matches(is_space);
    let bytes = text.as_bytes();
    let digits = |mut at: usize| {
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        at
    };
    let start = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let whole = digits(start);
    let mut end = whole;
    let mut any = whole > start;
    if bytes.get(whole) == Some(&b'.') {
        let fraction = digits(whole + 1);
        any |= fraction > whole + 1;
        end = fraction;
    }
    if !any {
        return f64::NAN;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = end + 1 + usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(sign);
        if exponent > sign {
            end = exponent;
        }
    }
    text[..end].parse().unwrap_or(f64::NAN)
}

/// `Math.round`: halves go up, also below zero.
pub fn round(value: f64) -> f64 {
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor + 1.
    } else {
        floor
    }
}

/// `Math.max` and `Math.min` let an unknown value stay unknown.
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

pub fn number_text(value: f64) -> String {
    if value == 0. {
        return "0".into();
    }
    if value.is_infinite() {
        return if value > 0. { "Infinity" } else { "-Infinity" }.into();
    }
    // An exact tie between two shortest texts goes to the even digit, as in `JSON.stringify`.
    if (1e-5..1e16).contains(&value.abs()) {
        let text = Value::from(value).to_string();
        return text.strip_suffix(".0").unwrap_or(&text).into();
    }
    if value.is_nan() || (1e-6..1e21).contains(&value.abs()) {
        return value.to_string();
    }
    let text = format!("{value:e}");
    if text.contains("e-") {
        text
    } else {
        text.replace('e', "e+")
    }
}

/// `toFixed(2)`: an exact tie goes up.
pub fn two_decimals(value: f64) -> String {
    let tie = (value * 8.).fract() == 0.;
    format!(
        "{:.2}",
        if tie {
            round(value * 100.) / 100.
        } else {
            value
        }
    )
}

/// A JSON number without a fraction when it is whole, as a script writes it.
pub fn number(value: f64) -> Value {
    if value.fract() == 0. && value.abs() <= MAX_SAFE {
        Value::from(value as i64)
    } else {
        Value::from(value)
    }
}

const MAX_SAFE: f64 = 9_007_199_254_740_991.;

/// The value when it is a number that holds an exact integer.
pub fn safe_integer(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .filter(|n| n.fract() == 0. && n.abs() <= MAX_SAFE)
}

/// `String(value)`, with an absent value as the empty string.
pub fn text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Number(number) => number_text(number.as_f64().unwrap_or(f64::NAN)),
        Value::Bool(_) | Value::Array(_) | Value::Object(_) => value.to_string(),
    }
}

/// `Number(value ?? fallback)` for a recorded number.
pub fn number_or(value: &Value, fallback: f64) -> f64 {
    match value {
        Value::Null => fallback,
        Value::String(text) => parse_number(text),
        Value::Number(_) | Value::Bool(_) | Value::Array(_) | Value::Object(_) => {
            value.as_f64().unwrap_or(f64::NAN)
        }
    }
}

/// `Number(text)` for decimal text.
pub fn parse_number(text: &str) -> f64 {
    match trim(text) {
        "" => 0.,
        text => text.parse().unwrap_or(f64::NAN),
    }
}

pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// The items of an array, none for anything else.
pub fn items(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

pub fn lower(value: &Value) -> String {
    text(value).to_lowercase()
}

/// The value of a literal expression. An expression of another kind has none.
pub fn literal(value: &Value) -> Option<&Value> {
    match value {
        Value::Object(object) if object.get("kind").and_then(Value::as_str) == Some("literal") => {
            object.get("value")
        }
        Value::Object(_) => None,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Some(value)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_numbers_follow_the_recording_browser() {
        assert_eq!(collapse("\u{feff} a\u{a0}\n b\u{85}"), "a b\u{85}");
        for (text, expected) in [
            ("1.2.3", 1.2),
            (" -.5px", -0.5),
            ("7.", 7.),
            ("2e3x", 2000.),
            ("2ex", 2.),
        ] {
            assert_eq!(parse_float(text), expected, "{text}");
        }
        assert!(parse_float(".").is_nan() && parse_float("-px").is_nan());
        assert_eq!([round(-0.5), round(0.5), round(-1.6)], [0., 1., -2.]);
        for (value, expected) in [
            (-0., "0"),
            (0.1 + 0.2, "0.30000000000000004"),
            (1e21, "1e+21"),
            (1.5e-7, "1.5e-7"),
            (35.2, "35.2"),
            (-300., "-300"),
            (137.459_381_103_515_62, "137.45938110351562"),
        ] {
            assert_eq!(number_text(value), expected);
        }
        assert_eq!(two_decimals(0.125), "0.13");
        assert_eq!(two_decimals(0.285), "0.28");
        assert!(max(f64::NAN, 1.).is_nan());
        assert_eq!(number(4.).to_string(), "4");
        assert_eq!(length("a😀"), 3);
    }
}
