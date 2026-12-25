//! The resolved facts of a native element, as a reader of the application gives them: one input
//! of a platform (`platform`, `path`), its value and unit, and where the source says it.

use dui_core::source_model as sm;
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use std::fmt;

/// A number as the fact wrote it. `whole` tells `1` from `1.0`, which only the text shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number {
    pub value: f64,
    pub whole: bool,
}

/// The value of a fact. A record keeps its fields in the order the fact wrote them.
#[derive(Clone, Debug, PartialEq)]
pub enum FactValue {
    Null,
    Bool(bool),
    Number(Number),
    Text(String),
    List(Vec<FactValue>),
    Record(Vec<(String, FactValue)>),
}

impl FactValue {
    pub fn number(&self) -> Option<f64> {
        match self {
            FactValue::Number(number) => Some(number.value),
            FactValue::Null | FactValue::Bool(_) | FactValue::Text(_) => None,
            FactValue::List(_) | FactValue::Record(_) => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            FactValue::Text(text) => Some(text),
            FactValue::Null | FactValue::Bool(_) | FactValue::Number(_) => None,
            FactValue::List(_) | FactValue::Record(_) => None,
        }
    }

    pub fn field(&self, name: &str) -> Option<&FactValue> {
        match self {
            FactValue::Record(fields) => fields
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value),
            FactValue::Null | FactValue::Bool(_) | FactValue::Number(_) => None,
            FactValue::Text(_) | FactValue::List(_) => None,
        }
    }
}

impl FactValue {
    /// The value as JSON, for a table constant that is a model value as it stands.
    pub fn to_json(&self) -> serde_json::Value {
        use serde_json::Value as Json;
        match self {
            FactValue::Null => Json::Null,
            FactValue::Bool(flag) => Json::Bool(*flag),
            FactValue::Number(Number { value, whole }) => {
                if *whole && value.abs() < 9.0e15 {
                    Json::from(*value as i64)
                } else {
                    serde_json::Number::from_f64(*value).map_or(Json::Null, Json::Number)
                }
            }
            FactValue::Text(text) => Json::String(text.clone()),
            FactValue::List(items) => Json::Array(items.iter().map(FactValue::to_json).collect()),
            FactValue::Record(fields) => Json::Object(
                fields
                    .iter()
                    .map(|(key, value)| (key.clone(), value.to_json()))
                    .collect(),
            ),
        }
    }
}

struct FactValueVisitor;

impl<'de> Visitor<'de> for FactValueVisitor {
    type Value = FactValue;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_unit<E: de::Error>(self) -> Result<FactValue, E> {
        Ok(FactValue::Null)
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<FactValue, E> {
        Ok(FactValue::Bool(value))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<FactValue, E> {
        Ok(FactValue::Number(Number {
            value: value as f64,
            whole: true,
        }))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<FactValue, E> {
        Ok(FactValue::Number(Number {
            value: value as f64,
            whole: true,
        }))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<FactValue, E> {
        Ok(FactValue::Number(Number {
            value,
            whole: false,
        }))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<FactValue, E> {
        Ok(FactValue::Text(value.to_owned()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<FactValue, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element()? {
            items.push(item);
        }
        Ok(FactValue::List(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<FactValue, A::Error> {
        let mut fields = Vec::new();
        while let Some((key, value)) = map.next_entry::<String, FactValue>()? {
            fields.push((key, value));
        }
        Ok(FactValue::Record(fields))
    }
}

impl<'de> Deserialize<'de> for FactValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<FactValue, D::Error> {
        deserializer.deserialize_any(FactValueVisitor)
    }
}

/// The units that facts are written in.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Dp,
    Px,
    Sp,
    Pt,
    Em,
    Rem,
    Percent,
    Deg,
    Rad,
    S,
    Ms,
    Vh,
    Lh,
    Fr,
    Fraction,
    Alignment,
}

impl Unit {
    pub fn named(text: &str) -> Option<Unit> {
        Some(match text {
            "dp" => Unit::Dp,
            "px" => Unit::Px,
            "sp" => Unit::Sp,
            "pt" => Unit::Pt,
            "em" => Unit::Em,
            "rem" => Unit::Rem,
            "percent" => Unit::Percent,
            "deg" => Unit::Deg,
            "rad" => Unit::Rad,
            "s" => Unit::S,
            "ms" => Unit::Ms,
            "vh" => Unit::Vh,
            "lh" => Unit::Lh,
            "fr" => Unit::Fr,
            "fraction" => Unit::Fraction,
            "alignment" => Unit::Alignment,
            _ => return None,
        })
    }

    /// The model's length unit of the same name, where the model has one.
    pub fn length_unit(self) -> Option<sm::LengthUnit> {
        Some(match self {
            Unit::Dp => sm::LengthUnit::Dp,
            Unit::Px => sm::LengthUnit::Px,
            Unit::Sp => sm::LengthUnit::Sp,
            Unit::Pt => sm::LengthUnit::Pt,
            Unit::Em => sm::LengthUnit::Em,
            Unit::Rem => sm::LengthUnit::Rem,
            Unit::Percent => sm::LengthUnit::Percent,
            Unit::Vh => sm::LengthUnit::Vh,
            Unit::Lh => sm::LengthUnit::Lh,
            Unit::Deg
            | Unit::Rad
            | Unit::S
            | Unit::Ms
            | Unit::Fr
            | Unit::Fraction
            | Unit::Alignment => return None,
        })
    }
}

/// The unit of a fact: none, one of the known ones, or a text that names none of them.
#[derive(Clone, Debug, Eq, PartialEq, Default)]
pub enum FactUnit {
    #[default]
    None,
    Known(Unit),
    Unknown(String),
}

impl<'de> Deserialize<'de> for FactUnit {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<FactUnit, D::Error> {
        let text = Option::<String>::deserialize(deserializer)?;
        Ok(match text {
            None => FactUnit::None,
            Some(text) => Unit::named(&text).map_or(FactUnit::Unknown(text), FactUnit::Known),
        })
    }
}

/// One resolved fact of an element.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeFact {
    pub platform: String,
    pub path: String,
    /// Absent when the fact has no value at all; `null` is a value.
    #[serde(default, deserialize_with = "present")]
    pub value: Option<FactValue>,
    #[serde(default)]
    pub unit: FactUnit,
    pub from: sm::StyleSource,
    /// Why the reader could not resolve the fact.
    #[serde(default)]
    pub problem: Option<String>,
}

/// A value that is there, `null` included.
pub fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<FactValue>, D::Error> {
    FactValue::deserialize(deserializer).map(Some)
}

impl NativeFact {
    /// The input the tables name it by: `platform/path`.
    pub fn input(&self) -> String {
        format!("{}/{}", self.platform, self.path)
    }
}
