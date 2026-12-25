//! The dot pattern fill: a proven tile of dots, or the reason it cannot be drawn.

use crate::{RValue, RenderIssue, px_length_value, unsupported, zero_length};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DotPatternSpec {
    pub(crate) radius: f32,
    pub(crate) color: u32,
    pub(crate) tile_width: f32,
    pub(crate) tile_height: f32,
}

pub(crate) fn nonzero_box_edge(
    values: &BTreeMap<String, RValue>,
    property: &str,
    base: &str,
) -> bool {
    !zero_length(values.get(property).or_else(|| values.get(base)))
}

/// Whether the box has a dot. The size of a tile alone is a `background-size` without an
/// image, which paints nothing.
pub(crate) fn has_dots(values: &BTreeMap<String, RValue>) -> bool {
    values.contains_key("dotRadius") || values.contains_key("dotColor")
}

pub(crate) fn dot_pattern_spec(
    values: &BTreeMap<String, RValue>,
) -> Result<Option<DotPatternSpec>, RenderIssue> {
    if !has_dots(values) {
        return Ok(None);
    }
    let error = || {
        unsupported(
            "dotRadius",
            "repeating dot-pattern backgrounds require proven px radius, color and positive px tile dimensions",
        )
    };
    let (Some(radius), Some(color), Some(tile_width), Some(tile_height)) = (
        values.get("dotRadius").and_then(px_length_value),
        values.get("dotColor").and_then(|value| match value {
            RValue::Color(color) => Some(*color),
            RValue::Length(_)
            | RValue::Calculation(_)
            | RValue::Number(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => None,
        }),
        values.get("tileWidth").and_then(px_length_value),
        values.get("tileHeight").and_then(px_length_value),
    ) else {
        return Err(error());
    };
    if !radius.is_finite()
        || radius < 0.0
        || !tile_width.is_finite()
        || !tile_height.is_finite()
        || tile_width <= 0.0
        || tile_height <= 0.0
    {
        return Err(error());
    }
    for (property, base) in [
        ("paddingTop", "padding"),
        ("paddingBottom", "padding"),
        ("paddingStart", "padding"),
        ("paddingEnd", "padding"),
        ("borderTopWidth", "borderWidth"),
        ("borderRightWidth", "borderWidth"),
        ("borderBottomWidth", "borderWidth"),
        ("borderLeftWidth", "borderWidth"),
    ] {
        if nonzero_box_edge(values, property, base) {
            return Err(unsupported(
                "dotRadius",
                "repeating dot-pattern backgrounds on padded or bordered boxes have no exact GPUI tiling origin",
            ));
        }
    }
    for property in [
        "borderRadius",
        "borderTopLeftRadius",
        "borderTopRightRadius",
        "borderBottomRightRadius",
        "borderBottomLeftRadius",
    ] {
        if !zero_length(values.get(property)) {
            return Err(unsupported(
                "dotRadius",
                "rounded dot-pattern background clipping has no exact public GPUI API",
            ));
        }
    }
    Ok(Some(DotPatternSpec {
        radius,
        color,
        tile_width,
        tile_height,
    }))
}

#[cfg(test)]
mod tests;
