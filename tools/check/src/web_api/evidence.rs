//! Reject duplicate JSON keys before a map can discard an observation.
//! This also checks nested results and decoded spellings such as "\u0061".
use serde::de::{self, DeserializeSeed, Deserializer, Visitor};
use serde_json::Value;
use std::fmt;

#[derive(Clone, Copy)]
struct Observation;

impl<'de> DeserializeSeed<'de> for Observation {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, de: D) -> Result<Value, D::Error> {
        de.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Observation {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON observation with unique keys")
    }

    fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut values = serde_json::Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if values.contains_key(&key) {
                return Err(de::Error::custom(format!(
                    "duplicate observation key {key}"
                )));
            }
            values.insert(key, map.next_value_seed(self)?);
        }
        Ok(Value::Object(values))
    }

    fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut values = Vec::new();
        while let Some(value) = seq.next_element_seed(self)? {
            values.push(value);
        }
        Ok(Value::Array(values))
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }
    fn visit_bool<E>(self, value: bool) -> Result<Value, E> {
        Ok(value.into())
    }
    fn visit_str<E>(self, value: &str) -> Result<Value, E> {
        Ok(value.into())
    }
    fn visit_u64<E>(self, value: u64) -> Result<Value, E> {
        Ok(value.into())
    }
    fn visit_i64<E>(self, value: i64) -> Result<Value, E> {
        Ok(value.into())
    }
    fn visit_f64<E>(self, value: f64) -> Result<Value, E> {
        Ok(value.into())
    }
}

pub(super) fn read<'de, D: Deserializer<'de>>(de: D) -> Result<Value, D::Error> {
    Observation.deserialize(de)
}

pub(super) fn from_str(input: &str) -> serde_json::Result<Value> {
    let mut de = serde_json::Deserializer::from_str(input);
    let value = read(&mut de)?;
    de.end()?;
    Ok(value)
}
