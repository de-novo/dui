//! Word spacing, letter spacing and line height.

use super::length::{length, nonnegative_length};
use dui_core::source_model as m;
use dui_core::source_model::StyleValue as V;

/// Percentages are of the font size (CSS Text 4 §7.2).
pub fn word_spacing(raw: &str) -> Option<V> {
    if raw.trim().eq_ignore_ascii_case("normal") {
        return Some(V::Keyword {
            value: "normal".into(),
        });
    }
    letter_spacing(raw)
}

pub fn letter_spacing(raw: &str) -> Option<V> {
    let raw = raw.trim();
    if raw.parse::<f64>().ok() == Some(0.) {
        return Some(V::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        });
    }
    length(raw)
}

pub fn line_height(raw: &str) -> Option<V> {
    let raw = raw.trim();
    if let Ok(value) = raw.parse::<f64>() {
        return (value.is_finite() && value >= 0.).then_some(V::Number { value });
    }
    length(raw).filter(nonnegative_length)
}
