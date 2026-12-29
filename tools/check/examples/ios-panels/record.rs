//! Keep the declaration order of case inputs and named probes. Extending
//! an existing record replaces matching fields without moving them.
use serde::{Serialize, Serializer};
use serde_json::value::RawValue;
use std::ops::Index;

#[derive(Clone, Debug, Default)]
pub(super) enum Value {
    #[default]
    Missing,
    Text(String),
    Num(f64),
    List(Vec<Value>),
    Object(Vec<(String, Value)>),
    Recorded(Box<RawValue>),
}
impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Missing => serializer.serialize_none(),
            Self::Text(s) => serializer.serialize_str(s),
            Self::Num(n) if n.fract() == 0. => serializer.serialize_i64(*n as i64),
            Self::Num(n) => serializer.serialize_f64(*n),
            Self::List(items) => serializer.collect_seq(items),
            Self::Object(fields) => serializer.collect_map(fields.iter().map(|(k, v)| (k, v))),
            Self::Recorded(value) => value.serialize(serializer),
        }
    }
}
impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Self::Text(s.to_owned())
    }
}
impl From<String> for Value {
    fn from(s: String) -> Self {
        Self::Text(s)
    }
}
impl From<i32> for Value {
    fn from(n: i32) -> Self {
        Self::Num(n.into())
    }
}
impl From<f64> for Value {
    fn from(n: f64) -> Self {
        Self::Num(n)
    }
}
impl From<&Value> for Value {
    fn from(v: &Self) -> Self {
        v.clone()
    }
}
impl<T: Into<Value>, const N: usize> From<[T; N]> for Value {
    fn from(items: [T; N]) -> Self {
        Self::List(items.into_iter().map(Into::into).collect())
    }
}
impl Index<&str> for Value {
    type Output = Self;
    fn index(&self, key: &str) -> &Self {
        self.fields()
            .iter()
            .find(|(k, _)| k == key)
            .map_or(&Self::Missing, |(_, v)| v)
    }
}
impl Value {
    pub fn object() -> Self {
        Self::Object(Vec::new())
    }
    pub fn fields(&self) -> &[(String, Self)] {
        if let Self::Object(entries) = self {
            entries
        } else {
            &[]
        }
    }
    pub fn items(&self) -> &[Self] {
        if let Self::List(entries) = self {
            entries
        } else {
            &[]
        }
    }
    pub fn text(&self) -> Option<&str> {
        if let Self::Text(s) = self {
            Some(s)
        } else {
            None
        }
    }
    pub fn number(&self) -> f64 {
        if let Self::Num(n) = self { *n } else { 0. }
    }
    pub fn coords<const N: usize>(&self) -> [f64; N] {
        std::array::from_fn(|i| self.items()[i].number())
    }
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<Self>) {
        let Self::Object(fields) = self else {
            unreachable!("only panel records have named fields")
        };
        let key = key.into();
        let value = value.into();
        if matches!(value, Self::Missing) {
            return;
        }
        if let Some((_, item)) = fields.iter_mut().find(|(name, _)| *name == key) {
            *item = value;
        } else {
            fields.push((key, value));
        }
    }
    pub fn extend(mut self, more: &Self) -> Self {
        for (k, v) in more.fields() {
            self.set(k, v);
        }
        self
    }
}
macro_rules! record {
    () => {Value::object()};
    ($(($k:expr, $v:expr $(,)?)),+ $(,)?) => {{
        let mut fields=Value::object();
        $(fields.set($k,$v);)+
        fields
    }};
}
pub(super) use record;
