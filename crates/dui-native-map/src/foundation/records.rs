//! Maintain the declaration order of object members when expanding a fact.
use super::fact::{FactValue as F, Number};
use serde::{Serialize, Serializer};

impl Serialize for F {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Record(fields) => s.collect_map(fields.iter().map(|(k, v)| (k, v))),
            Self::List(items) => s.collect_seq(items),
            Self::Null => s.serialize_none(),
            Self::Bool(b) => s.serialize_bool(*b),
            Self::Text(t) => s.serialize_str(t),
            Self::Number(n) => s.serialize_f64(n.value),
        }
    }
}

impl F {
    pub fn object<const N: usize>(fields: [(&str, F); N]) -> Self {
        Self::Record(fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    }

    pub fn numeric(n: f64) -> Self {
        Self::Number(Number {
            value: n,
            whole: n.fract() == 0.,
        })
    }

    pub fn pairs(&self) -> &[(String, F)] {
        if let Self::Record(items) = self {
            items
        } else {
            &[]
        }
    }

    pub fn items(&self) -> &[F] {
        if let Self::List(items) = self {
            items
        } else {
            &[]
        }
    }

    pub fn at(&self, key: &str) -> &F {
        self.field(key).unwrap_or(&F::Null)
    }

    pub fn string(&self, key: &str) -> Option<&str> {
        self.at(key).text()
    }

    pub fn has(&self, key: &str) -> bool {
        self.field(key).is_some()
    }

    pub fn is_object(&self) -> bool {
        matches!(self, F::Record(_))
    }

    pub fn put(&mut self, key: &str, value: F) {
        if let F::Record(items) = self {
            if let Some((_, v)) = items.iter_mut().find(|(k, _)| k == key) {
                *v = value
            } else {
                items.push((key.to_owned(), value))
            }
        }
    }

    pub fn assign(&mut self, key: &str, value: Option<&F>) {
        if let Some(value) = value {
            self.put(key, value.clone())
        } else if let F::Record(items) = self {
            items.retain(|(k, _)| k != key)
        }
    }
}
