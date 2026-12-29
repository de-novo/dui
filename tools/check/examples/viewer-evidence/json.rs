//! Ordered JSON with the number and string text the saved evidence hashes were computed from.
//! `serde_json` sorts keys in this workspace, and checksums cover the bytes of a report row.
use crate::Result;
use std::{cmp::Ordering, collections::HashMap, fmt::Write, ops::Index};

#[derive(Clone, Debug, Default)]
pub enum Json {
    /// A value that was never recorded. An object drops it, as a saved report does.
    #[default]
    Undef,
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

static UNDEF: Json = Json::Undef;

/// An object from `key => value` pairs, in this order. An unrecorded value leaves no key.
macro_rules! obj {
    ($($key:expr => $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut object = $crate::json::Json::Obj(Vec::new());
        $(object.set($key, $value);)*
        object
    }};
}
pub(crate) use obj;

/// Array-like names come first in ascending order, whatever the order of insertion.
fn array_index(key: &str) -> Option<u32> {
    let index: u32 = key.parse().ok()?;
    (index != u32::MAX && index.to_string() == key).then_some(index)
}

pub fn order(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

pub fn sorted(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut names: Vec<_> = names.into_iter().collect();
    names.sort_by(|a, b| order(a, b));
    names
}

impl Json {
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<Json>) {
        let (key, value) = (key.into(), value.into());
        let Json::Obj(entries) = self else { return };
        if matches!(value, Json::Undef) {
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
    pub fn extend(&mut self, other: Json) {
        if let Json::Obj(entries) = other {
            for (key, value) in entries {
                self.set(key, value);
            }
        }
    }

    pub fn entries(&self) -> &[(String, Json)] {
        if let Json::Obj(entries) = self {
            entries
        } else {
            &[]
        }
    }

    pub fn is_object(&self) -> bool {
        matches!(self, Json::Obj(_))
    }

    pub fn has(&self, key: &str) -> bool {
        self.entries().iter().any(|(name, _)| name == key)
    }

    /// Neither recorded nor explicitly empty.
    pub fn is_none(&self) -> bool {
        matches!(self, Json::Undef | Json::Null)
    }

    pub fn is_undef(&self) -> bool {
        matches!(self, Json::Undef)
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Json::Null)
    }

    pub fn truthy(&self) -> bool {
        match self {
            Json::Undef | Json::Null => false,
            Json::Bool(value) => *value,
            Json::Num(value) => *value != 0.0 && !value.is_nan(),
            Json::Str(value) => !value.is_empty(),
            Json::Arr(_) | Json::Obj(_) => true,
        }
    }

    pub fn str(&self) -> Option<&str> {
        if let Json::Str(text) = self {
            Some(text)
        } else {
            None
        }
    }

    pub fn bool(&self) -> Option<bool> {
        if let Json::Bool(value) = self {
            Some(*value)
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

    /// A non-negative integer that a double holds exactly.
    pub fn count(&self) -> Option<u64> {
        let value = self.num()?;
        (value >= 0.0 && value.fract() == 0.0 && value <= 9_007_199_254_740_991.0)
            .then_some(value as u64)
    }

    pub fn arr(&self) -> Option<&[Json]> {
        if let Json::Arr(items) = self {
            Some(items)
        } else {
            None
        }
    }

    /// The items of an array, none for anything else.
    pub fn items(&self) -> &[Json] {
        self.arr().unwrap_or_default()
    }

    /// The items when every one of them is text.
    pub fn strings(&self) -> Option<Vec<&str>> {
        self.arr()?.iter().map(Json::str).collect()
    }

    /// Report an absent value as an explicit null.
    pub fn or_null(&self) -> Json {
        if self.is_none() {
            Json::Null
        } else {
            self.clone()
        }
    }

    pub fn or<'a>(&'a self, other: &'a Json) -> &'a Json {
        if self.is_none() { other } else { self }
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, None);
        out
    }

    pub fn pretty(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, Some(0));
        out
    }

    fn write(&self, out: &mut String, depth: Option<usize>) {
        match self {
            Json::Undef | Json::Null => out.push_str("null"),
            Json::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Json::Num(value) if value.is_finite() => out.push_str(&number(*value)),
            Json::Num(_) => out.push_str("null"),
            Json::Str(text) => quote(text, out),
            Json::Arr(items) => {
                out.push('[');
                let inner = depth.map(|depth| depth + 1);
                for (index, item) in items.iter().enumerate() {
                    separate(out, index, inner);
                    item.write(out, inner);
                }
                close(out, items.is_empty(), depth);
                out.push(']');
            }
            Json::Obj(entries) => {
                out.push('{');
                let inner = depth.map(|depth| depth + 1);
                for (index, (key, value)) in entries.iter().enumerate() {
                    separate(out, index, inner);
                    quote(key, out);
                    out.push_str(if depth.is_some() { ": " } else { ":" });
                    value.write(out, inner);
                }
                close(out, entries.is_empty(), depth);
                out.push('}');
            }
        }
    }
}

fn line(out: &mut String, depth: usize) {
    out.push('\n');
    out.extend(std::iter::repeat_n("  ", depth));
}

fn separate(out: &mut String, index: usize, depth: Option<usize>) {
    if index > 0 {
        out.push(',');
    }
    if let Some(depth) = depth {
        line(out, depth);
    }
}

fn close(out: &mut String, empty: bool, depth: Option<usize>) {
    if let (false, Some(depth)) = (empty, depth) {
        line(out, depth);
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
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Key order never decides whether two values are the same.
impl PartialEq for Json {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Json::Undef, Json::Undef) | (Json::Null, Json::Null) => true,
            (Json::Bool(a), Json::Bool(b)) => a == b,
            (Json::Num(a), Json::Num(b)) => a == b,
            (Json::Str(a), Json::Str(b)) => a == b,
            (Json::Arr(a), Json::Arr(b)) => a == b,
            (Json::Obj(a), Json::Obj(b)) => {
                a.len() == b.len()
                    && a.iter().zip(b).all(|((key, value), (name, same))| {
                        let same = if key == name {
                            same
                        } else {
                            &other[key.as_str()]
                        };
                        same == value
                    })
            }
            _ => false,
        }
    }
}

impl Index<&str> for Json {
    type Output = Json;
    fn index(&self, key: &str) -> &Json {
        self.entries()
            .iter()
            .find(|(name, _)| name == key)
            .map_or(&UNDEF, |(_, value)| value)
    }
}

impl Index<usize> for Json {
    type Output = Json;
    fn index(&self, index: usize) -> &Json {
        self.items().get(index).unwrap_or(&UNDEF)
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
impl From<u64> for Json {
    fn from(value: u64) -> Self {
        Json::Num(value as f64)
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
        value.map_or(Json::Undef, Into::into)
    }
}
impl<T: Into<Json>> From<Vec<T>> for Json {
    fn from(values: Vec<T>) -> Self {
        Json::Arr(values.into_iter().map(Into::into).collect())
    }
}

/// The object that setting these entries one by one would give, in linear time. A saved
/// model can hold tens of thousands of names in one object.
fn ordered(entries: Vec<(String, Json)>) -> Json {
    let mut places: HashMap<String, usize> = HashMap::with_capacity(entries.len());
    let mut unique: Vec<(String, Json)> = Vec::with_capacity(entries.len());
    for (key, value) in entries {
        if let Some(place) = places.get(&key) {
            unique[*place].1 = value;
        } else {
            places.insert(key.clone(), unique.len());
            unique.push((key, value));
        }
    }
    if unique.iter().any(|(key, _)| array_index(key).is_some()) {
        unique.sort_by_cached_key(|(key, _)| array_index(key).unwrap_or(u32::MAX));
    }
    Json::Obj(unique)
}

pub fn parse(bytes: &[u8]) -> Result<Json> {
    let text = std::str::from_utf8(bytes).map_err(|_| "Expected UTF-8 JSON")?;
    let mut reader = Reader { text, at: 0 };
    let value = reader.value()?;
    reader.space();
    if reader.at != text.len() {
        return Err(reader.fail());
    }
    Ok(value)
}

/// `serde_json` rounds long decimals unless a workspace-wide feature is on. A checksum
/// needs the exact double, so read the text here.
struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn fail(&self) -> crate::Error {
        format!("Invalid JSON at byte {}", self.at).into()
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.at += 1;
        }
    }

    fn take(&mut self, byte: u8) -> bool {
        self.space();
        let found = self.peek() == Some(byte);
        self.at += usize::from(found);
        found
    }

    fn word(&mut self, word: &str, value: Json) -> Result<Json> {
        if !self.text[self.at..].starts_with(word) {
            return Err(self.fail());
        }
        self.at += word.len();
        Ok(value)
    }

    fn value(&mut self) -> Result<Json> {
        self.space();
        match self.peek() {
            Some(b'n') => self.word("null", Json::Null),
            Some(b't') => self.word("true", Json::Bool(true)),
            Some(b'f') => self.word("false", Json::Bool(false)),
            Some(b'"') => self.string().map(Json::Str),
            Some(b'[') => {
                self.at += 1;
                let mut items = Vec::new();
                if self.take(b']') {
                    return Ok(Json::Arr(items));
                }
                loop {
                    items.push(self.value()?);
                    if self.take(b']') {
                        return Ok(Json::Arr(items));
                    }
                    if !self.take(b',') {
                        return Err(self.fail());
                    }
                }
            }
            Some(b'{') => self.object(),
            Some(_) | None => self.number(),
        }
    }

    fn object(&mut self) -> Result<Json> {
        self.at += 1;
        let mut entries = Vec::new();
        if self.take(b'}') {
            return Ok(Json::Obj(entries));
        }
        loop {
            self.space();
            let key = self.string()?;
            if !self.take(b':') {
                return Err(self.fail());
            }
            let value = self.value()?;
            entries.push((key, value));
            if self.take(b'}') {
                return Ok(ordered(entries));
            }
            if !self.take(b',') {
                return Err(self.fail());
            }
        }
    }

    fn digits(&mut self) -> Result<()> {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
        }
        if start == self.at {
            return Err(self.fail());
        }
        Ok(())
    }

    fn number(&mut self) -> Result<Json> {
        let start = self.at;
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        if self.peek() == Some(b'0') {
            self.at += 1;
        } else {
            self.digits()?;
        }
        if self.peek() == Some(b'.') {
            self.at += 1;
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            self.digits()?;
        }
        Ok(Json::Num(self.text[start..self.at].parse()?))
    }

    fn unit(&mut self) -> Result<u32> {
        let digits = self.text.get(self.at..self.at + 4);
        let digits = digits.filter(|text| text.bytes().all(|c| c.is_ascii_hexdigit()));
        let unit = u32::from_str_radix(digits.ok_or_else(|| self.fail())?, 16)?;
        self.at += 4;
        Ok(unit)
    }

    fn string(&mut self) -> Result<String> {
        if self.peek() != Some(b'"') {
            return Err(self.fail());
        }
        self.at += 1;
        let mut out = String::new();
        loop {
            let rest = &self.text[self.at..];
            let end = rest
                .find(|c: char| c == '"' || c == '\\' || c < ' ')
                .ok_or_else(|| self.fail())?;
            out.push_str(&rest[..end]);
            self.at += end + 1;
            if rest.as_bytes()[end] == b'"' {
                return Ok(out);
            }
            if rest.as_bytes()[end] != b'\\' {
                return Err(self.fail());
            }
            let escape = self.peek().ok_or_else(|| self.fail())?;
            self.at += 1;
            out.push(match escape {
                b'"' => '"',
                b'\\' => '\\',
                b'/' => '/',
                b'b' => '\u{8}',
                b'f' => '\u{c}',
                b'n' => '\n',
                b'r' => '\r',
                b't' => '\t',
                b'u' => {
                    let mut unit = self.unit()?;
                    if (0xd800..0xdc00).contains(&unit) && self.text[self.at..].starts_with("\\u") {
                        self.at += 2;
                        let low = self.unit()?;
                        if !(0xdc00..0xe000).contains(&low) {
                            return Err(self.fail());
                        }
                        unit = 0x10000 + ((unit - 0xd800) << 10) + (low - 0xdc00);
                    }
                    // Half a surrogate pair has no UTF-8 form, so no hash could cover it.
                    char::from_u32(unit).ok_or_else(|| self.fail())?
                }
                _ => return Err(self.fail()),
            });
        }
    }
}
