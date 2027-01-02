//! Attributes of MathML elements that layout reads itself (MathML Core §2.1).

use crate::{controls::attribute, style::LayoutEnvironment, style::value_length_px};
use dui_core::source_model as sm;

/// A `<length-percentage>` of an attribute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Length {
    Px(f64),
    Percent(f64),
}

impl Length {
    /// The length in px, with percentages of `base`.
    pub(super) fn px(self, base: f64) -> Option<f64> {
        let px = match self {
            Self::Px(px) => px,
            Self::Percent(percent) => percent / 100.0 * base,
        };
        px.is_finite().then_some(px)
    }

    /// The length, when it is not a percentage.
    pub(super) fn absolute(self) -> Option<f64> {
        match self {
            Self::Px(px) => Some(px),
            Self::Percent(_) => None,
        }
    }
}

const UNITS: [(&str, sm::LengthUnit, f64); 20] = [
    ("px", sm::LengthUnit::Px, 1.0),
    ("em", sm::LengthUnit::Em, 1.0),
    ("rem", sm::LengthUnit::Rem, 1.0),
    ("ex", sm::LengthUnit::Ex, 1.0),
    ("ch", sm::LengthUnit::Ch, 1.0),
    ("cap", sm::LengthUnit::Cap, 1.0),
    ("ic", sm::LengthUnit::Ic, 1.0),
    ("lh", sm::LengthUnit::Lh, 1.0),
    ("rlh", sm::LengthUnit::Rlh, 1.0),
    ("vw", sm::LengthUnit::Vw, 1.0),
    ("vh", sm::LengthUnit::Vh, 1.0),
    ("vmin", sm::LengthUnit::Vmin, 1.0),
    ("vmax", sm::LengthUnit::Vmax, 1.0),
    ("in", sm::LengthUnit::Px, 96.0),
    ("cm", sm::LengthUnit::Px, 96.0 / 2.54),
    ("mm", sm::LengthUnit::Px, 96.0 / 25.4),
    ("q", sm::LengthUnit::Px, 96.0 / 101.6),
    ("pt", sm::LengthUnit::Px, 96.0 / 72.0),
    ("pc", sm::LengthUnit::Px, 16.0),
    ("%", sm::LengthUnit::Percent, 1.0),
];

/// The length of a valid attribute. A calculation is not read.
pub(super) fn length(
    element: &sm::Element,
    name: &str,
    (env, font_size): (LayoutEnvironment, f64),
) -> Option<Length> {
    let raw = attribute(element, name)?;
    let raw = raw.trim().to_ascii_lowercase();
    // The `e` of `em` and `ex` is not that of an exponent.
    let end = raw
        .find(|ch: char| !(ch.is_ascii_digit() || matches!(ch, '+' | '-' | '.')))
        .unwrap_or(raw.len());
    let number: f64 = raw[..end].parse().ok()?;
    if end == raw.len() {
        return (number == 0.0).then_some(Length::Px(0.0));
    }
    let (_, unit, factor) = UNITS.iter().find(|(name, _, _)| *name == &raw[end..])?;
    let value = number * factor;
    if *unit == sm::LengthUnit::Percent {
        return Some(Length::Percent(value));
    }
    let length = sm::StyleValue::Length { value, unit: *unit };
    value_length_px(&length, env, font_size, 0.0).map(Length::Px)
}

/// A boolean attribute of MathML: `true` or `false` in any case, or not set.
pub(super) fn boolean(element: &sm::Element, name: &str) -> Option<bool> {
    let raw = attribute(element, name)?;
    if raw.eq_ignore_ascii_case("true") {
        return Some(true);
    }
    raw.eq_ignore_ascii_case("false").then_some(false)
}
