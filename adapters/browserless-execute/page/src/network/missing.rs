//! Pictures on the application's own address that no file of a static build answers.
//!
//! A static host sends "not found" or its start page for such an address, and both make a picture
//! fail. That holds only for a build without a server of its own, which the host proves, and not
//! for an address that dui made up itself by answering a request of the page.
use super::{
    declared::{self, is_written},
    facts::is,
    is_same, record,
    served::{self, Address},
};
use crate::{Output, get, text::text};
use js_sys::{Array, JSON, JsString, Object, decode_uri_component};
use std::collections::BTreeSet;
use wasm_bindgen::prelude::*;

/// Why the picture at `url` fails (`true`) or waits. `None` when the build does not say whether the
/// file exists. `written` is the address as the page wrote it.
pub fn file(written: &JsString, url: &JsString) -> Output<Option<(bool, &'static str)>> {
    if !declared::is_static_build()? || served::is_mounted() {
        return Ok(None);
    }
    let own = Address::resolve(url, &JsValue::UNDEFINED)?;
    if !is_same(&own.origin(), &served::executed_origin()) {
        return Ok(None);
    }
    Ok(Some(if comes_from_answer(&String::from(written))? {
        let reason = "the address comes from a mocked answer, so no file is expected for it";
        (false, reason)
    } else {
        (true, "no file in the served build answers this path")
    }))
}

/// Whether the page can have the address from an answer that it received and no server gave.
fn comes_from_answer(address: &str) -> Output<bool> {
    let mut mocked = false;
    for entry in record::all_answered() {
        let kind = get(&entry, "type")?;
        if is(&get(&entry, "source")?, "declared")
            && (is(&kind, "fetch") || is(&kind, "XMLHttpRequest"))
        {
            mocked = true;
            break;
        }
    }
    if !mocked {
        return Ok(false);
    }
    let mut values = BTreeSet::new();
    for entry in Object::values(declared::resources()?.unchecked_ref()) {
        let answers = if Array::is_array(&entry) {
            entry.unchecked_into()
        } else {
            Array::of1(&entry)
        };
        for answer in answers.iter().filter(is_written) {
            let body = get(&answer, "body")?;
            let parsed = body
                .dyn_ref::<JsString>()
                .and_then(|text| JSON::parse(&String::from(text)).ok());
            collect(&parsed.unwrap_or(body), &mut values)?;
        }
    }
    let decoded = decode_uri_component(address).ok().map(String::from);
    Ok(values.iter().any(|value| {
        stands_in(address, value)
            || decoded
                .as_deref()
                .is_some_and(|text| stands_in(text, value))
    }))
}

/// The texts and numbers inside the body of an answer.
fn collect(value: &JsValue, into: &mut BTreeSet<String>) -> Output<()> {
    if let Some(text) = value.as_string() {
        if !text.is_empty() {
            into.insert(text);
        }
    } else if value.as_f64().is_some() {
        into.insert(text(value)?.into());
    } else if value.is_object() {
        for inner in Object::values(value.unchecked_ref()) {
            collect(&inner, into)?;
        }
    }
    Ok(())
}

/// Whether `value` stands in the address as a part of its own, and not inside a longer word.
fn stands_in(address: &str, value: &str) -> bool {
    let word = |character: Option<char>| character.is_some_and(char::is_alphanumeric);
    let (first, last) = (value.chars().next(), value.chars().next_back());
    let Some(step) = first.map(char::len_utf8) else {
        return false;
    };
    let mut from = 0;
    while let Some(found) = address.get(from..).and_then(|rest| rest.find(value)) {
        let start = from + found;
        let before = address[..start].chars().next_back();
        let after = address[start + value.len()..].chars().next();
        if !(word(before) && word(first) || word(last) && word(after)) {
            return true;
        }
        from = start + step;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::stands_in;

    #[test]
    fn a_value_is_a_part_of_its_own() {
        for (address, value, expected) in [
            ("/users/42.png", "42", true),
            ("/users/142.png", "42", false),
            ("/users/142/42.png", "42", true),
            ("/a/kim.png", "kim", true),
            ("/a/kimono.png", "kim", false),
            ("/a/김철수.png", "김철수", true),
            ("/a/김철수씨.png", "김철수", false),
            ("/avatars/a.png", "/avatars/a.png", true),
            ("/a.png", "", false),
            ("/faces/70-7.png", "7", true),
            ("/undefined", "fin", false),
        ] {
            assert_eq!(stands_in(address, value), expected, "{address} {value}");
        }
    }
}
