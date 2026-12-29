//! JSON that keeps the order of its keys. A model is compared and stored as text, and
//! `serde_json` sorts the keys of an object in this workspace.
use super::Result;
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, SeqAccess, Visitor},
};
use std::{fmt, fs, ops::Index, path::Path};

#[derive(Clone, Debug, Default)]
pub enum Json {
    /// A value that is not there. An object does not keep it.
    #[default]
    Absent,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

/// Two objects with the same entries are equal in whatever order they stand.
impl PartialEq for Json {
    fn eq(&self, other: &Json) -> bool {
        match (self, other) {
            (Json::Absent, Json::Absent) | (Json::Null, Json::Null) => true,
            (Json::Bool(a), Json::Bool(b)) => a == b,
            (Json::Num(a), Json::Num(b)) => a == b,
            (Json::Str(a), Json::Str(b)) => a == b,
            (Json::Arr(a), Json::Arr(b)) => a == b,
            (Json::Obj(a), Json::Obj(b)) => {
                a.len() == b.len() && a.iter().all(|(key, value)| other[key.as_str()] == *value)
            }
            (_, _) => false,
        }
    }
}

static ABSENT: Json = Json::Absent;

/// An object with these entries in this order, without those that are absent.
macro_rules! obj {
    ($($key:expr => $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut object = $crate::platform::json::Json::Obj(Vec::new());
        $(object.set($key, $value);)*
        object
    }};
}
pub(crate) use obj;

/// Names that are array indices stand before all others, in ascending order.
fn array_index(key: &str) -> Option<u32> {
    let index: u32 = key.parse().ok()?;
    (index != u32::MAX && index.to_string() == key).then_some(index)
}

impl Json {
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<Json>) {
        let (key, value) = (key.into(), value.into());
        let Json::Obj(entries) = self else { return };
        if value == Json::Absent {
            entries.retain(|(name, _)| *name != key);
        } else if let Some((_, current)) = entries.iter_mut().find(|(name, _)| *name == key) {
            *current = value;
        } else if let Some(index) = array_index(&key) {
            let at = entries
                .iter()
                .position(|(name, _)| array_index(name).is_none_or(|other| other > index))
                .unwrap_or(entries.len());
            entries.insert(at, (key, value));
        } else {
            entries.push((key, value));
        }
    }

    /// Copies every entry of another object over this one.
    pub fn extend(&mut self, other: &Json) {
        for (key, value) in other.entries() {
            self.set(key.as_str(), value);
        }
    }

    pub fn with(mut self, key: &str, value: impl Into<Json>) -> Json {
        self.set(key, value);
        self
    }

    /// Takes an entry out of an object.
    pub fn take(&mut self, key: &str) -> Json {
        let Json::Obj(entries) = self else {
            return Json::Absent;
        };
        entries
            .iter()
            .position(|(name, _)| name == key)
            .map_or(Json::Absent, |at| entries.remove(at).1)
    }

    pub fn entries(&self) -> &[(String, Json)] {
        if let Json::Obj(entries) = self {
            entries
        } else {
            &[]
        }
    }

    pub fn items(&self) -> &[Json] {
        if let Json::Arr(items) = self {
            items
        } else {
            &[]
        }
    }

    /// The items of an array, or any other value as the only one.
    pub fn listed(&self) -> &[Json] {
        if let Json::Arr(items) = self {
            items
        } else {
            std::slice::from_ref(self)
        }
    }

    /// The values of an object or an array.
    pub fn values(&self) -> Vec<&Json> {
        let own = self.entries().iter().map(|(_, value)| value);
        own.chain(self.items()).collect()
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Json> {
        let Json::Obj(entries) = self else {
            return None;
        };
        entries
            .iter_mut()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    pub fn items_mut(&mut self, key: &str) -> &mut [Json] {
        match self.get_mut(key) {
            Some(Json::Arr(items)) => items,
            Some(_) | None => &mut [],
        }
    }

    /// Adds an item to the array of this name, which it makes where there is none.
    pub fn push(&mut self, key: &str, item: impl Into<Json>) {
        if !self.has(key) {
            self.set(key, Json::Arr(Vec::new()));
        }
        if let Some(Json::Arr(items)) = self.get_mut(key) {
            items.push(item.into());
        }
    }

    pub fn has(&self, key: &str) -> bool {
        self[key] != Json::Absent
    }

    pub fn is_none(&self) -> bool {
        matches!(self, Json::Absent | Json::Null)
    }

    pub fn or<'a>(&'a self, other: &'a Json) -> &'a Json {
        if self.is_none() { other } else { self }
    }

    pub fn truthy(&self) -> bool {
        match self {
            Json::Absent | Json::Null => false,
            Json::Bool(value) => *value,
            Json::Num(value) => *value != 0.0 && !value.is_nan(),
            Json::Str(value) => !value.is_empty(),
            Json::Arr(_) | Json::Obj(_) => true,
        }
    }

    /// The value where it says something.
    pub fn told(&self) -> Option<&Json> {
        self.truthy().then_some(self)
    }

    pub fn str(&self) -> Option<&str> {
        if let Json::Str(text) = self {
            Some(text)
        } else {
            None
        }
    }

    pub fn is(&self, text: &str) -> bool {
        self.str() == Some(text)
    }

    pub fn num(&self) -> Option<f64> {
        if let Json::Num(value) = self {
            Some(*value)
        } else {
            None
        }
    }

    /// The number, or none for all calculations with it.
    pub fn number(&self) -> f64 {
        self.num().unwrap_or(f64::NAN)
    }

    /// The value as a part of a text.
    pub fn shown(&self) -> String {
        match self {
            Json::Absent => "undefined".into(),
            Json::Str(text) => text.clone(),
            Json::Null | Json::Bool(_) | Json::Num(_) | Json::Arr(_) | Json::Obj(_) => self.text(),
        }
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, None, 0);
        out
    }

    /// The same with every value on a line of its own, `step` spaces further in for each level.
    pub fn indented(&self, step: usize) -> String {
        let mut out = String::new();
        self.write(&mut out, Some(step), 0);
        out
    }

    fn write(&self, out: &mut String, step: Option<usize>, depth: usize) {
        let line = |out: &mut String, depth: usize| {
            if let Some(step) = step {
                out.push('\n');
                out.extend(std::iter::repeat_n(' ', step * depth));
            }
        };
        match self {
            Json::Absent | Json::Null => out.push_str("null"),
            Json::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Json::Num(value) if value.is_finite() => out.push_str(&number(*value)),
            Json::Num(_) => out.push_str("null"),
            Json::Str(text) => quote(text, out),
            Json::Arr(items) => {
                out.push('[');
                for (at, item) in items.iter().enumerate() {
                    if at > 0 {
                        out.push(',');
                    }
                    line(out, depth + 1);
                    item.write(out, step, depth + 1);
                }
                if !items.is_empty() {
                    line(out, depth);
                }
                out.push(']');
            }
            Json::Obj(entries) => {
                out.push('{');
                for (at, (key, value)) in entries.iter().enumerate() {
                    if at > 0 {
                        out.push(',');
                    }
                    line(out, depth + 1);
                    quote(key, out);
                    out.push_str(if step.is_some() { ": " } else { ":" });
                    value.write(out, step, depth + 1);
                }
                if !entries.is_empty() {
                    line(out, depth);
                }
                out.push('}');
            }
        }
    }
}

/// The shortest decimal text, with an exponent only outside 1e-6 to 1e21.
pub fn number(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    if (1e-6..1e21).contains(&value.abs()) {
        return value.to_string();
    }
    let text = format!("{value:e}");
    match text.split_once('e') {
        Some((digits, exponent)) if !exponent.starts_with('-') => format!("{digits}e+{exponent}"),
        Some(_) | None => text,
    }
}

fn quote(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
}

impl Index<&str> for Json {
    type Output = Json;
    fn index(&self, key: &str) -> &Json {
        self.entries()
            .iter()
            .find(|(name, _)| name == key)
            .map_or(&ABSENT, |(_, value)| value)
    }
}

impl Index<usize> for Json {
    type Output = Json;
    fn index(&self, at: usize) -> &Json {
        self.items().get(at).unwrap_or(&ABSENT)
    }
}

impl From<&Json> for Json {
    fn from(value: &Json) -> Self {
        value.clone()
    }
}
impl From<bool> for Json {
    fn from(value: bool) -> Self {
        Json::Bool(value)
    }
}
impl From<f64> for Json {
    fn from(value: f64) -> Self {
        Json::Num(value)
    }
}
impl From<i32> for Json {
    fn from(value: i32) -> Self {
        Json::Num(value.into())
    }
}
impl From<usize> for Json {
    fn from(value: usize) -> Self {
        Json::Num(value as f64)
    }
}
impl From<&str> for Json {
    fn from(value: &str) -> Self {
        Json::Str(value.into())
    }
}
impl From<String> for Json {
    fn from(value: String) -> Self {
        Json::Str(value)
    }
}
impl<T: Into<Json>> From<Option<T>> for Json {
    fn from(value: Option<T>) -> Self {
        value.map_or(Json::Absent, Into::into)
    }
}
impl<T: Into<Json>> From<Vec<T>> for Json {
    fn from(values: Vec<T>) -> Self {
        Json::Arr(values.into_iter().map(Into::into).collect())
    }
}
impl<T: Into<Json>, const N: usize> From<[T; N]> for Json {
    fn from(values: [T; N]) -> Self {
        Json::Arr(values.into_iter().map(Into::into).collect())
    }
}

impl<'de> Deserialize<'de> for Json {
    fn deserialize<D: Deserializer<'de>>(input: D) -> std::result::Result<Self, D::Error> {
        struct Reader;
        type Found<E> = std::result::Result<Json, E>;
        impl<'de> Visitor<'de> for Reader {
            type Value = Json;
            fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
                out.write_str("a JSON value")
            }
            fn visit_unit<E>(self) -> Found<E> {
                Ok(Json::Null)
            }
            fn visit_bool<E>(self, value: bool) -> Found<E> {
                Ok(Json::Bool(value))
            }
            fn visit_u64<E>(self, value: u64) -> Found<E> {
                Ok(Json::Num(value as f64))
            }
            fn visit_i64<E>(self, value: i64) -> Found<E> {
                Ok(Json::Num(value as f64))
            }
            fn visit_f64<E>(self, value: f64) -> Found<E> {
                Ok(Json::Num(value))
            }
            fn visit_str<E>(self, value: &str) -> Found<E> {
                Ok(Json::Str(value.into()))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Found<A::Error> {
                let mut found = Vec::new();
                while let Some(item) = items.next_element()? {
                    found.push(item);
                }
                Ok(Json::Arr(found))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Found<A::Error> {
                let mut found = Vec::new();
                let mut names = std::collections::HashMap::new();
                while let Some((key, value)) = entries.next_entry::<String, Json>()? {
                    if let Some(&at) = names.get(&key) {
                        let entry: &mut (String, Json) = &mut found[at];
                        entry.1 = value;
                    } else {
                        names.insert(key.clone(), found.len());
                        found.push((key, value));
                    }
                }
                if found.iter().any(|(key, _)| array_index(key).is_some()) {
                    found.sort_by_cached_key(|(key, _)| array_index(key).unwrap_or(u32::MAX));
                }
                Ok(Json::Obj(found))
            }
        }
        input.deserialize_any(Reader)
    }
}

pub fn parse(text: &str) -> Result<Json> {
    Ok(serde_json::from_str(text)?)
}

pub fn read(file: &Path) -> Result<Json> {
    let text = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    parse(&text).map_err(|e| format!("{}: {e}", file.display()).into())
}
