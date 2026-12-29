//! Read the fields needed to select a compiler. JavaScript accepts escaped
//! lone surrogates in JSON keys and strings. Unrelated npm metadata must
//! not hide an otherwise valid installation or declaration.
use serde::{Deserialize, Deserializer, de};
use serde_json::{Value, json, value::RawValue};
use std::{collections::BTreeMap, fmt};

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Key(Option<String>);

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct KeyVisitor;

        impl de::Visitor<'_> for KeyVisitor {
            type Value = Key;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a package manifest key")
            }

            fn visit_bytes<E: de::Error>(self, bytes: &[u8]) -> Result<Key, E> {
                Ok(Key(std::str::from_utf8(bytes).ok().map(str::to_owned)))
            }
        }

        deserializer.deserialize_bytes(KeyVisitor)
    }
}

// Validate the whole JSON document while leaving member values borrowed.
// Repeated keys keep the last value, as they do in JSON.parse.
pub(super) fn object(text: &str) -> serde_json::Result<BTreeMap<String, &RawValue>> {
    if !text.trim_start().starts_with('{') {
        serde_json::from_str::<&RawValue>(text)?;
        return Ok(BTreeMap::new());
    }
    let fields: BTreeMap<Key, &RawValue> = serde_json::from_str(text)?;
    Ok(fields
        .into_iter()
        .filter_map(|(Key(key), value)| Some((key?, value)))
        .collect())
}

pub(super) fn public(bytes: &[u8]) -> serde_json::Result<Value> {
    let text = String::from_utf8_lossy(bytes);
    let fields = object(&text)?;
    let mut selected = json!({});
    for key in ["name", "version", "exports", "bin"] {
        if let Some(value) = fields.get(key) {
            selected[key] = serde_json::from_str(value.get())?;
        }
    }
    Ok(selected)
}
