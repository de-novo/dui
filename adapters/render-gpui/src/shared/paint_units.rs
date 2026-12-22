//! Lengths in units that only layout knows: the element's fonts and lines and its query
//! containers (CSS Values 4 §6.1, CSS Contain 3 §6). Layout hands over the units of each
//! element, and the values a painter reads become pixels before anything else looks at them.

use dui_core::source_model as sm;
use dui_layout::LengthUnits;
use serde_json::Value;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// The units that count from an element's font, line height or query containers.
const UNITS: [&str; 17] = [
    "em", "ex", "ch", "cap", "ic", "lh", "rlh", "rex", "rch", "rcap", "ric", "cqw", "cqh", "cqi",
    "cqb", "cqmin", "cqmax",
];

/// What one element's units are worth.
#[derive(Clone, Copy)]
pub(crate) enum ElementUnits<'a> {
    /// Before layout: the units keep their names.
    Unknown,
    /// For a report made without a layout: some size for each unit but `em`, which the
    /// style reader knows. Layout resolves all of them, so a value in them is no gap.
    Nominal,
    Layout(&'a LengthUnits),
}

impl ElementUnits<'_> {
    fn px(self, value: f64, unit: &str) -> Option<f64> {
        match self {
            Self::Unknown => None,
            Self::Nominal => (unit != "em").then_some(value * 8.0),
            Self::Layout(units) => {
                use serde::Deserialize;
                let unit = sm::LengthUnit::deserialize(serde::de::value::StrDeserializer::<
                    serde::de::value::Error,
                >::new(unit))
                .ok()?;
                units.px(&sm::Length { value, unit })
            }
        }
    }

    /// The value of `property` with these units in pixels. A token without its own value is
    /// looked up first.
    pub(crate) fn settle<'v>(
        self,
        property: &str,
        value: &'v Value,
        tokens: &BTreeMap<String, Value>,
    ) -> Cow<'v, Value> {
        if matches!(self, Self::Unknown) || !mentions(value, tokens, 0) {
            return Cow::Borrowed(value);
        }
        if property == "fontSize" {
            // Its own units count from the parent; layout knows the result.
            return match self {
                Self::Layout(units) if value["unit"] != "em" => Cow::Owned(serde_json::json!({
                    "kind": "length", "value": units.font_size(), "unit": "px",
                })),
                Self::Layout(_) | Self::Unknown | Self::Nominal => Cow::Borrowed(value),
            };
        }
        // These count from the line height of the parent, and layout applies them itself.
        if matches!(property, "lineHeight" | "lineSpacing") {
            return Cow::Borrowed(value);
        }
        Cow::Owned(self.convert(value, tokens, 0))
    }

    fn convert(self, value: &Value, tokens: &BTreeMap<String, Value>, depth: usize) -> Value {
        if let Some(target) = token_value(value, tokens)
            && depth < 8
        {
            return self.convert(target, tokens, depth + 1);
        }
        match value {
            Value::Object(fields) => {
                let px = relative(value).and_then(|(number, unit)| self.px(number, unit));
                fields
                    .iter()
                    .map(|(name, value)| {
                        let value = match (name.as_str(), px) {
                            ("value", Some(px)) => px.into(),
                            ("unit", Some(_)) => "px".into(),
                            _ => self.convert(value, tokens, depth),
                        };
                        (name.clone(), value)
                    })
                    .collect()
            }
            Value::Array(items) => items
                .iter()
                .map(|item| self.convert(item, tokens, depth))
                .collect(),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
        }
    }
}

/// A length in one of [`UNITS`].
fn relative(value: &Value) -> Option<(f64, &str)> {
    let unit = value.get("unit")?.as_str()?;
    let number = value.get("value")?.as_f64()?;
    UNITS.contains(&unit).then_some((number, unit))
}

/// The value a token without a resolved value stands for.
fn token_value<'v>(value: &Value, tokens: &'v BTreeMap<String, Value>) -> Option<&'v Value> {
    if value.get("kind")?.as_str()? != "token" || value.get("resolved").is_some() {
        return None;
    }
    tokens.get(value.get("token")?.as_str()?)?.get("value")
}

fn mentions(value: &Value, tokens: &BTreeMap<String, Value>, depth: usize) -> bool {
    if depth < 8
        && let Some(target) = token_value(value, tokens)
    {
        return mentions(target, tokens, depth + 1);
    }
    match value {
        Value::Object(fields) => {
            relative(value).is_some() || fields.values().any(|value| mentions(value, tokens, depth))
        }
        Value::Array(items) => items.iter().any(|item| mentions(item, tokens, depth)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => false,
    }
}
