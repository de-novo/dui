//! A part that the look draws itself: paths with gradients and shadows, where a glyph in one
//! color is not enough. The table writes the drawing as the model does; a color may name a
//! token.

use super::value::{Context, Style, color};
use crate::source_model::{Drawing, LengthUnit, StyleProperty as P, StyleValue as V};
use serde_json::Value;

/// The drawing with each color token replaced by its color.
pub(super) fn drawing(value: &Value, context: &dyn Context) -> Result<Drawing, String> {
    let mut value = value.clone();
    paint(&mut value, context)?;
    let drawing: Drawing =
        serde_json::from_value(value).map_err(|error| format!("drawing: {error}"))?;
    match drawing.first_invalid() {
        Some((place, problem)) => Err(format!("drawing{place}: {problem}")),
        None => Ok(drawing),
    }
}

/// A drawing writes every color with its opacity.
fn paint(value: &mut Value, context: &dyn Context) -> Result<(), String> {
    match value {
        Value::String(text) if text.starts_with(['$', '#']) => {
            *text = color(text, context)?;
            if text.len() == 7 {
                text.push_str("ff");
            }
        }
        Value::Array(items) => {
            for item in items {
                paint(item, context)?;
            }
        }
        Value::Object(fields) => {
            for field in fields.values_mut() {
                paint(field, context)?;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    Ok(())
}

/// A glyph or a drawing covers the part that holds it.
pub(super) fn whole() -> Style {
    let whole = V::Length {
        value: 100.0,
        unit: LengthUnit::Percent,
    };
    Style::from([
        (
            P::Display,
            V::Keyword {
                value: "block".to_owned(),
            },
        ),
        (P::Width, whole.clone()),
        (P::Height, whole),
    ])
}
