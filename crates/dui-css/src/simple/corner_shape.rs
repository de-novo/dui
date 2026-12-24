//! CSS Borders 4 corner shapes and their logical longhands.

use super::words::{number, words};
use dui_core::source_model::StyleValue as V;

/// The logical corner-shape longhands of CSS Borders 4 and the physical corner each one
/// names in a horizontal-tb, left-to-right box. The cascade lets a logical longhand
/// compete with its physical corner only after it proves that writing mode.
pub const LOGICAL_CORNER_SHAPES: [(&str, &str); 4] = [
    ("corner-start-start-shape", "corner-top-left-shape"),
    ("corner-start-end-shape", "corner-top-right-shape"),
    ("corner-end-start-shape", "corner-bottom-left-shape"),
    ("corner-end-end-shape", "corner-bottom-right-shape"),
];

/// Whether a longhand is the shape of one physical corner.
pub fn physical_corner_shape(css_property: &str) -> bool {
    LOGICAL_CORNER_SHAPES
        .iter()
        .any(|(_, physical)| *physical == css_property)
}

/// The physical corner-shape longhand whose value grammar a logical one shares.
pub fn logical_corner_shape(css_property: &str) -> Option<&'static str> {
    LOGICAL_CORNER_SHAPES
        .iter()
        .find(|(logical, _)| *logical == css_property)
        .map(|(_, physical)| *physical)
}

/// CSS Borders 4 `<corner-shape-value>`, where every name is a superellipse exponent.
pub(super) fn corner_shape(raw: &str) -> Option<V> {
    let lower = raw.to_ascii_lowercase();
    let exponent = lower
        .strip_prefix("superellipse(")
        .and_then(|rest| rest.strip_suffix(')'))
        .map(str::trim);
    let value = match exponent.unwrap_or(lower.as_str()) {
        "round" if exponent.is_none() => 1.0,
        "squircle" if exponent.is_none() => 2.0,
        "bevel" if exponent.is_none() => 0.0,
        "scoop" if exponent.is_none() => -1.0,
        "square" if exponent.is_none() => return words("square".into()),
        "notch" if exponent.is_none() => return words("notch".into()),
        "infinity" if exponent.is_some() => return words("square".into()),
        "-infinity" if exponent.is_some() => return words("notch".into()),
        text => {
            exponent?;
            number(text)?
        }
    };
    Some(V::Number { value })
}
