//! Built-ins of strings and regular expressions.

use crate::runtime::js_string::{
    js_string, regex_test_pure, replace_pure, string_char_at_utf16, string_index_of_utf16,
    string_split_utf16,
};
use crate::runtime::js_value::{array_items, runtime_number};
use crate::runtime::value::{RuntimeObject, RuntimeValue as V};
use regex::Regex;

pub(super) fn map(values: &[V], change: impl Fn(&str) -> Option<String>) -> Option<V> {
    let [V::String(text), ..] = values else {
        return None;
    };
    change(text).map(V::String)
}

pub(super) fn map_ascii(values: &[V], change: fn(&str) -> String) -> Option<V> {
    map(values, |text| text.is_ascii().then(|| change(text)))
}

pub(super) fn encode_uri_component(values: &[V]) -> Option<V> {
    map(values, |text| {
        let mut out = String::new();
        for byte in text.as_bytes() {
            let c = *byte as char;
            if c.is_ascii_alphanumeric()
                || matches!(c, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')')
            {
                out.push(c);
            } else {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
        Some(out)
    })
}

pub(super) fn test(values: &[V], holds: fn(&str, &str) -> bool) -> Option<V> {
    let [V::String(text), V::String(part)] = values else {
        return None;
    };
    Some(V::Bool(holds(text, part)))
}

pub(super) fn char_at(values: &[V]) -> Option<V> {
    let [V::String(text), V::Number(index)] = values else {
        return None;
    };
    string_char_at_utf16(text, *index).map(V::String)
}

pub(super) fn index_of(values: &[V]) -> Option<V> {
    let [V::String(text), V::String(part), rest @ ..] = values else {
        return None;
    };
    let position = match rest.first().and_then(runtime_number) {
        Some(value) if value.is_finite() => value as isize,
        Some(_) => return None,
        None => 0,
    };
    let index = string_index_of_utf16(text, part, position);
    Some(V::Number(index as f64))
}

pub(super) fn replace(values: &[V]) -> Option<V> {
    let [V::String(input), pattern, V::String(replacement), ..] = values else {
        return None;
    };
    replace_pure(input, pattern, replacement).map(V::String)
}

pub(super) fn regex_test(values: &[V]) -> Option<V> {
    let [regex, V::String(input), ..] = values else {
        return None;
    };
    regex_test_pure(regex, input).map(V::Bool)
}

fn is_set(object: &RuntimeObject, field: &str) -> bool {
    matches!(object.fields.get(field), Some(V::Bool(true)))
}

/// A regular expression that finds the same parts of `input` in JavaScript and in Rust.
/// Capture groups and empty matches add results this subset does not model, and only ASCII
/// input makes the accepted escape classes agree.
fn matching_regex(regex: &RuntimeObject, input: &str) -> Option<Regex> {
    let Some(V::String(pattern)) = regex.fields.get("pattern") else {
        return None;
    };
    if !is_set(regex, "$duiPureRegex") || !input.is_ascii() {
        return None;
    }
    let regex = Regex::new(pattern).ok()?;
    (regex.captures_len() == 1 && !regex.is_match("")).then_some(regex)
}

/// Global `String.prototype.match`, which returns the full matches only.
/// https://tc39.es/ecma262/#sec-string.prototype.match
pub(super) fn matches(values: &[V]) -> Option<V> {
    let [V::String(input), V::Object(regex), ..] = values else {
        return None;
    };
    if !is_set(regex, "global") {
        return None;
    }
    let found: Vec<V> = matching_regex(regex, input)?
        .find_iter(input)
        .map(|found| V::String(found.as_str().to_owned()))
        .collect();
    Some(if found.is_empty() {
        V::Null
    } else {
        V::local_array(found)
    })
}

pub(super) fn split(values: &[V]) -> Option<V> {
    let [V::String(input), separator, rest @ ..] = values else {
        return None;
    };
    let limit = match rest.first().and_then(runtime_number) {
        Some(value) if value.is_finite() && value >= 0.0 => Some(value as usize),
        Some(_) => return None,
        None => None,
    };
    match separator {
        V::String(separator) => string_split_utf16(input, separator, limit).map(V::local_array),
        V::Object(regex) => {
            let regex = matching_regex(regex, input)?;
            let parts = regex.split(input).take(limit.unwrap_or(usize::MAX));
            Some(V::local_array(
                parts.map(|part| V::String(part.to_owned())).collect(),
            ))
        }
        _ => None,
    }
}

pub(super) fn join(values: &[V]) -> Option<V> {
    let items = array_items(values.first()?)?;
    let separator = match values.get(1) {
        Some(V::String(value)) => value.as_str(),
        None => ",",
        Some(_) => return None,
    };
    let part = |item: &V| match item {
        V::Null | V::Undefined => Some(String::new()),
        item => js_string(item),
    };
    let parts: Option<Vec<String>> = items.iter().map(part).collect();
    Some(V::String(parts?.join(separator)))
}
