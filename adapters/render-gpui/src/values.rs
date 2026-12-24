//! Resolved style values (`RValue`), their lengths, and the readers the painters share.

use crate::{RenderIssue, calculation::Calculation, text_shadow, unsupported};
use gpui::{AbsoluteLength, Pixels, px};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RValue {
    Length(LengthValue),
    /// A length that depends on the size of its box.
    Calculation(Calculation),
    Number(f64),
    Color(u32),
    Keyword(String),
    Tracks(Value),
    Transforms(Value),
    FillLayers(Value),
    NineSlice(Value),
    TextShadows(Arc<[text_shadow::Layer]>),
    Position(Value),
    /// An image value that `dui-layout` places, as a list marker image is.
    Image(Value),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LengthValue {
    Px(f32),
    Fraction(f32),
}

impl RValue {
    /// A length in pixels, or what a calculation gives in them, times `factor`. Whether it
    /// was one of them.
    pub(crate) fn scale_pixels(&mut self, factor: f32) -> bool {
        if let Self::Length(LengthValue::Px(length)) = self {
            *length *= factor;
        } else if let Self::Calculation(calculation) = self {
            calculation.scale(factor);
        } else {
            return false;
        }
        true
    }
}

pub(crate) fn as_length(value: &RValue) -> Option<LengthValue> {
    match value {
        RValue::Length(length) => Some(*length),
        RValue::Number(number) if *number == 0.0 => Some(LengthValue::Px(0.0)),
        RValue::Number(_)
        | RValue::Calculation(_)
        | RValue::Color(_)
        | RValue::Keyword(_)
        | RValue::Tracks(_)
        | RValue::Transforms(_)
        | RValue::Position(_)
        | RValue::Image(_)
        | RValue::TextShadows(_)
        | RValue::FillLayers(_)
        | RValue::NineSlice(_) => None,
    }
}

pub(crate) fn gpui_absolute(length: LengthValue) -> Option<AbsoluteLength> {
    match length {
        LengthValue::Px(px) => Some(AbsoluteLength::Pixels(gpui::px(px))),
        LengthValue::Fraction(_) => None,
    }
}

pub(crate) fn px_length_value(value: &RValue) -> Option<f32> {
    match as_length(value) {
        Some(LengthValue::Px(px)) => Some(px),
        _ => None,
    }
}

pub(crate) fn uniform_edge_value<'a>(
    values: &'a BTreeMap<String, RValue>,
    base: &str,
    edges: [&str; 4],
) -> Result<Option<&'a RValue>, RenderIssue> {
    let mut present = Vec::new();
    for property in edges {
        if let Some(value) = values.get(property).or_else(|| values.get(base)) {
            present.push((property, value));
        }
    }
    if present.is_empty() {
        return Ok(None);
    }
    let first = present[0].1;
    if present.iter().all(|(_, value)| *value == first) {
        Ok(Some(first))
    } else {
        Err(unsupported(
            base,
            "heterogeneous per-edge colors or styles have no native GPUI API",
        ))
    }
}

pub(crate) fn pixels_f32(value: Pixels) -> f32 {
    value / px(1.0)
}

pub(crate) fn zero_length(value: Option<&RValue>) -> bool {
    match value {
        None => true,
        Some(RValue::Length(LengthValue::Px(px))) => *px == 0.0,
        Some(RValue::Length(LengthValue::Fraction(fraction))) => *fraction == 0.0,
        Some(RValue::Number(number)) => *number == 0.0,
        _ => false,
    }
}
