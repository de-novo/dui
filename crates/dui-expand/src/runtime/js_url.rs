//! URL built-ins and the markers that stand for maps and search parameters.

use super::js_value::runtime_string;
use super::value::{RuntimeObject, RuntimeValue};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub(crate) fn url_create_pure(
    input: &RuntimeValue,
    base: Option<&RuntimeValue>,
) -> Option<RuntimeValue> {
    let input = runtime_string(input)?;
    let parsed = if let Some(base) = base {
        let base_text = match base {
            RuntimeValue::String(value) => Some(value.clone()),
            RuntimeValue::Object(object) => match object.fields.get("href") {
                Some(RuntimeValue::String(value)) => Some(value.clone()),
                _ => None,
            },
            _ => None,
        }?;
        let base = url::Url::parse(&base_text).ok()?;
        base.join(&input).ok()?
    } else {
        url::Url::parse(&input).ok()?
    };
    let mut fields = BTreeMap::new();
    let insert = |fields: &mut BTreeMap<String, RuntimeValue>, key: &str, value: String| {
        fields.insert(key.into(), RuntimeValue::String(value));
    };
    insert(&mut fields, "href", parsed.as_str().to_owned());
    insert(&mut fields, "origin", parsed.origin().ascii_serialization());
    insert(&mut fields, "pathname", parsed.path().to_owned());
    insert(
        &mut fields,
        "search",
        parsed
            .query()
            .map(|query| format!("?{query}"))
            .unwrap_or_default(),
    );
    insert(
        &mut fields,
        "hash",
        parsed
            .fragment()
            .map(|fragment| format!("#{fragment}"))
            .unwrap_or_default(),
    );
    Some(RuntimeValue::Object(Rc::new(RuntimeObject {
        excluded_keys: BTreeSet::new(),
        fields,
        closed: true,
    })))
}

fn form_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                let hex = |byte: u8| -> Option<u8> {
                    match byte {
                        b'0'..=b'9' => Some(byte - b'0'),
                        b'a'..=b'f' => Some(byte - b'a' + 10),
                        b'A'..=b'F' => Some(byte - b'A' + 10),
                        _ => None,
                    }
                };
                out.push(hex(bytes[index + 1])? * 16 + hex(bytes[index + 2])?);
                index += 3;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

pub(crate) fn url_search_param(input: &str, wanted: &str) -> Option<Option<String>> {
    let query = input.strip_prefix('?').unwrap_or(input);
    for part in query.split('&') {
        if part.is_empty() {
            continue;
        }
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        if form_decode(key).as_deref() == Some(wanted) {
            return Some(Some(form_decode(value)?));
        }
    }
    Some(None)
}

pub(crate) fn spread_marker(items: Vec<RuntimeValue>) -> RuntimeValue {
    let mut fields = BTreeMap::new();
    fields.insert("$duiPureSpread".to_owned(), RuntimeValue::Array(items));
    RuntimeValue::Object(Rc::new(RuntimeObject {
        excluded_keys: BTreeSet::new(),
        fields,
        closed: true,
    }))
}

fn marker_object(key: &str, value: RuntimeValue) -> RuntimeValue {
    let mut fields = BTreeMap::new();
    fields.insert(key.to_owned(), value);
    RuntimeValue::Object(Rc::new(RuntimeObject {
        excluded_keys: BTreeSet::new(),
        fields,
        closed: true,
    }))
}

pub(crate) fn url_params_marker(input: String) -> RuntimeValue {
    marker_object("$duiUrlSearchParams", RuntimeValue::String(input))
}

pub(crate) fn map_entries(value: &RuntimeValue) -> Option<Vec<(RuntimeValue, RuntimeValue)>> {
    if let RuntimeValue::LocalMap(entries) = value {
        return Some(entries.borrow().clone());
    }
    let RuntimeValue::Object(object) = value else {
        return None;
    };
    if object.fields.len() != 1 {
        return None;
    }
    let Some(RuntimeValue::Array(entries)) = object.fields.get("$duiPureMap") else {
        return None;
    };
    entries
        .iter()
        .map(|entry| match entry {
            RuntimeValue::Array(pair) if pair.len() == 2 => {
                Some((pair[0].clone(), pair[1].clone()))
            }
            _ => None,
        })
        .collect()
}
