//! Outline widths, styles, colours and offsets.

use super::text_indent::length_or_calc;
use crate::css_text::css_wide_keyword;
use crate::value::color;
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

fn outline_unresolved(raw: &str, reason: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: reason.into(),
        refinement: None,
    }
}

fn length_has_percent(value: &V) -> bool {
    match value {
        V::Length { unit, .. } => *unit == m::LengthUnit::Percent,
        V::Clamp {
            min,
            preferred,
            max,
        } => {
            min.unit == m::LengthUnit::Percent
                || preferred.unit == m::LengthUnit::Percent
                || max.unit == m::LengthUnit::Percent
        }
        _ => false,
    }
}

fn length_nonnegative(value: &V) -> bool {
    match value {
        V::Length { value, .. } => value.is_finite() && *value >= 0.0,
        V::Clamp {
            min,
            preferred,
            max,
        } => min.value >= 0.0 && preferred.value >= 0.0 && max.value >= 0.0,
        _ => false,
    }
}

/// CSS Basic User Interface 4 §4.2. The `thin`/`medium`/`thick` keyword thicknesses are
/// implementation-defined (CSS Backgrounds 3 §3.3 `<line-width>`), so the keyword stays
/// as written and expansion converts it with the reference engine's mapping, exactly as
/// border widths do. Lengths are non-negative and never percentages.
pub(super) fn outline_width_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let lower = raw.trim().to_ascii_lowercase();
    if matches!(lower.as_str(), "thin" | "medium" | "thick") {
        return V::Keyword { value: lower };
    }
    match length_or_calc(raw) {
        Some(value) if length_nonnegative(&value) && !length_has_percent(&value) => value,
        Some(_) => outline_unresolved(
            raw,
            "outline-width must be a non-negative length and never uses percentages",
        ),
        None => outline_unresolved(raw, "Unsupported outline-width value"),
    }
}

/// CSS Basic User Interface 4 §4.3. `auto` is the focus ring of the browser; `hidden` is not a
/// legal outline style at all.
pub(crate) fn outline_style_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let lower = raw.trim().to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "auto"
            | "none"
            | "dotted"
            | "dashed"
            | "solid"
            | "double"
            | "groove"
            | "ridge"
            | "inset"
            | "outset"
    ) {
        return V::Keyword { value: lower };
    }
    outline_unresolved(raw, "Unsupported outline-style value")
}

/// CSS Basic User Interface 4 §4.4. When outline-style is not `auto`, `auto` computes to
/// currentColor; expansion resolves that proven case. Otherwise `auto` represents the
/// platform accent color, which the environment does not prove. `invert` was retired
/// from the specification and current engines reject it.
pub(crate) fn outline_color_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower == "auto" {
        return outline_unresolved(
            raw,
            "outline-color auto computes to currentColor unless outline-style is auto; the platform accent color is not proven",
        );
    }
    if lower == "invert" {
        return outline_unresolved(
            raw,
            "outline-color invert was retired from CSS Basic User Interface 4 and is unsupported",
        );
    }
    if lower == "currentcolor" {
        return V::Keyword {
            value: "currentcolor".into(),
        };
    }
    if let Some(value) = color(raw) {
        return value;
    }
    if !trimmed.is_empty()
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        // System color keywords resolve through the measured user-agent profile during
        // expansion, exactly as on the border color properties.
        return V::Keyword {
            value: trimmed.into(),
        };
    }
    outline_unresolved(raw, "Unsupported outline-color value")
}

/// CSS Basic User Interface 4 §4.5. The signed length may be negative, shrinking the
/// outline into the border box. The `inset` keyword (csswg-drafts issue 13765) uses the
/// negated used outline width yet computes to the keyword itself, so the used offset
/// behind it — platform-dependent for the automatic width it exists for — is not a
/// length the signed-length model can prove.
pub(super) fn outline_offset_value(raw: &str) -> V {
    if let Some(keyword) = css_wide_keyword(raw) {
        return V::Keyword {
            value: keyword.to_owned(),
        };
    }
    let lower = raw.trim().to_ascii_lowercase();
    if lower == "inset" {
        return outline_unresolved(
            raw,
            "outline-offset inset computes to the keyword itself and uses the negated used outline width, a value the reference engine does not implement",
        );
    }
    match length_or_calc(raw) {
        Some(value) if !length_has_percent(&value) => value,
        Some(_) => outline_unresolved(raw, "outline-offset never uses percentages"),
        None => outline_unresolved(raw, "Unsupported outline-offset value"),
    }
}

pub(super) fn declaration(name: &str, raw: &str) -> Option<(P, Option<V>)> {
    Some(match name {
        "outline-width" => (P::OutlineWidth, Some(outline_width_value(raw))),
        "outline-style" => (P::OutlineStyle, Some(outline_style_value(raw))),
        "outline-color" => (P::OutlineColor, Some(outline_color_value(raw))),
        "outline-offset" => (P::OutlineOffset, Some(outline_offset_value(raw))),
        _ => return None,
    })
}
