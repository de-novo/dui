//! String built-ins with UTF-16 semantics.

use super::value::RuntimeValue;

pub(crate) fn replace_pure(
    input: &str,
    pattern: &RuntimeValue,
    replacement: &str,
) -> Option<String> {
    if replacement.contains('$') {
        return None;
    }
    if let RuntimeValue::String(pattern) = pattern {
        return Some(input.replacen(pattern, replacement, 1));
    }
    let RuntimeValue::Object(object) = pattern else {
        return None;
    };
    if !matches!(
        object.fields.get("$duiPureRegex"),
        Some(RuntimeValue::Bool(true))
    ) {
        return None;
    }
    let Some(RuntimeValue::String(pattern)) = object.fields.get("pattern") else {
        return None;
    };
    if !input.is_ascii() {
        return None;
    }
    let regex = regex::Regex::new(pattern).ok()?;
    let global = matches!(object.fields.get("global"), Some(RuntimeValue::Bool(true)));
    if global {
        Some(regex.replace_all(input, replacement).into_owned())
    } else {
        Some(regex.replace(input, replacement).into_owned())
    }
}

pub(crate) fn regex_test_pure(regex: &RuntimeValue, input: &str) -> Option<bool> {
    let RuntimeValue::Object(object) = regex else {
        return None;
    };
    if !matches!(
        object.fields.get("$duiPureRegex"),
        Some(RuntimeValue::Bool(true))
    ) {
        return None;
    }
    let Some(RuntimeValue::String(pattern)) = object.fields.get("pattern") else {
        return None;
    };
    // JavaScript regular expressions operate on UTF-16 text, while Rust strings are
    // Unicode scalar values. Restricting the proof to ASCII without line terminators
    // makes the accepted subset mean exactly the same existence test in both engines:
    // `\w`, `\d`, `\s` and `.` have no wider Unicode or line-terminator cases there,
    // and no capture or replacement semantics are interpreted.
    if !input.is_ascii() || input.bytes().any(|byte| matches!(byte, b'\n' | b'\r')) {
        return None;
    }
    regex::Regex::new(pattern)
        .ok()
        .map(|regex| regex.is_match(input))
}

pub(crate) fn string_index_of_utf16(input: &str, needle: &str, position: isize) -> isize {
    let haystack: Vec<u16> = input.encode_utf16().collect();
    let needle: Vec<u16> = needle.encode_utf16().collect();
    let start = usize::try_from(position.max(0)).unwrap_or(usize::MAX);
    if needle.is_empty() {
        return start.min(haystack.len()) as isize;
    }
    if start >= haystack.len() || needle.len() > haystack.len() {
        return -1;
    }
    for index in start..=haystack.len().saturating_sub(needle.len()) {
        if haystack[index..index + needle.len()] == needle[..] {
            return index as isize;
        }
    }
    -1
}

pub(crate) fn string_split_utf16(
    input: &str,
    separator: &str,
    limit: Option<usize>,
) -> Option<Vec<RuntimeValue>> {
    if separator.is_empty() {
        let units: Vec<u16> = input.encode_utf16().collect();
        let mut out = Vec::new();
        for unit in units {
            let value = String::from_utf16(&[unit]).ok()?;
            out.push(RuntimeValue::String(value));
        }
        if let Some(limit) = limit {
            out.truncate(limit);
        }
        return Some(out);
    }
    let mut parts: Vec<&str> = input.split(separator).collect();
    if let Some(limit) = limit {
        parts.truncate(limit);
    }
    Some(
        parts
            .into_iter()
            .map(|part| RuntimeValue::String(part.to_owned()))
            .collect(),
    )
}

pub(crate) fn string_char_at_utf16(input: &str, index: f64) -> Option<String> {
    if !index.is_finite() {
        return Some(String::new());
    }
    let index = index.trunc();
    if index < 0.0 {
        return Some(String::new());
    }
    let units: Vec<u16> = input.encode_utf16().collect();
    let index = usize::try_from(index as u128).ok()?;
    let unit = units.get(index)?;
    String::from_utf16(std::slice::from_ref(unit)).ok()
}

pub(crate) fn string_slice_utf16(input: &str, start: isize, end: Option<isize>) -> Option<String> {
    let units: Vec<u16> = input.encode_utf16().collect();
    let len = units.len() as isize;
    let clamp = |value: isize| {
        if value < 0 {
            (len + value).max(0)
        } else {
            value.min(len)
        }
    };
    let start = clamp(start) as usize;
    let end = clamp(end.unwrap_or(len)) as usize;
    if end <= start {
        return Some(String::new());
    }
    String::from_utf16(&units[start..end]).ok()
}

pub(crate) fn js_string(value: &RuntimeValue) -> Option<String> {
    match value {
        RuntimeValue::Undefined => Some("undefined".into()),
        RuntimeValue::Null => Some("null".into()),
        RuntimeValue::Bool(value) => Some(value.to_string()),
        RuntimeValue::String(value) => Some(value.clone()),
        RuntimeValue::Number(value) if value.is_finite() => {
            if *value == 0.0 || (value.abs() >= 1e-6 && value.abs() < 1e21) {
                if value.fract() == 0.0 && value.abs() <= 9_007_199_254_740_991.0 {
                    Some(format!("{}", *value as i64))
                } else {
                    serde_json::Number::from_f64(*value).map(|n| n.to_string())
                }
            } else {
                None
            }
        }
        _ => None,
    }
}
