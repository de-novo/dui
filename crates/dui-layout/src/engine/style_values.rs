//! Reads single style values: keywords, numbers, lengths, sizes and alignments.

use crate::style::{ComputedStyle, LayoutEnvironment, length_expression_px, value_length_px};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::prelude::{
    AlignContent, AlignItems, AlignSelf, Dimension, JustifyContent, LengthPercentage,
    LengthPercentageAuto,
};

pub(super) fn keyword(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
) -> Option<&str> {
    match values.get(&property) {
        Some(sm::StyleValue::Keyword { value }) => Some(value.as_str()),
        _ => None,
    }
}

pub(super) fn number(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
) -> Option<f64> {
    match values.get(&property) {
        Some(sm::StyleValue::Number { value }) => Some(*value),
        _ => None,
    }
}

pub(super) fn percentless_length_expression_px(
    value: &sm::StyleValue,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<f64> {
    let sm::StyleValue::LengthExpression { expression } = value else {
        return None;
    };
    if expression.contains_percentage() {
        return None;
    }
    length_expression_px(expression, env, font_size, Some(0.0), None)
}

pub(super) fn length(
    env: LayoutEnvironment,
    font_size: f64,
    value: Option<&sm::StyleValue>,
) -> Option<LengthPercentage> {
    match value {
        Some(sm::StyleValue::Length { value, unit }) => {
            if *unit == sm::LengthUnit::Percent {
                Some(LengthPercentage::percent((*value / 100.0) as f32))
            } else {
                let px = value_length_px(
                    &sm::StyleValue::Length {
                        value: *value,
                        unit: *unit,
                    },
                    env,
                    font_size,
                    0.0,
                )?;
                Some(LengthPercentage::length(px as f32))
            }
        }
        Some(sm::StyleValue::Clamp { .. }) => value_length_px(value?, env, font_size, 0.0)
            .map(|px| LengthPercentage::length(px as f32)),
        Some(sm::StyleValue::LengthExpression { .. }) => {
            percentless_length_expression_px(value?, env, font_size)
                .map(|px| LengthPercentage::length(px as f32))
        }
        Some(sm::StyleValue::Token { resolved, .. }) => resolved
            .as_deref()
            .and_then(|v| length(env, font_size, Some(v))),
        _ => None,
    }
}

pub(super) fn length_auto(
    env: LayoutEnvironment,
    font_size: f64,
    value: Option<&sm::StyleValue>,
) -> Option<LengthPercentageAuto> {
    match value {
        Some(sm::StyleValue::Keyword { value }) if value == "auto" => {
            return Some(LengthPercentageAuto::auto());
        }
        // The available size, as `dimension` reads it for `width` and `height`.
        Some(sm::StyleValue::Keyword { value }) if value == "fill" => {
            return Some(LengthPercentageAuto::percent(1.0));
        }
        _ => {}
    }
    match value {
        Some(sm::StyleValue::Length { value, unit }) => {
            if *unit == sm::LengthUnit::Percent {
                Some(LengthPercentageAuto::percent((*value / 100.0) as f32))
            } else {
                let px = value_length_px(
                    &sm::StyleValue::Length {
                        value: *value,
                        unit: *unit,
                    },
                    env,
                    font_size,
                    0.0,
                )?;
                Some(LengthPercentageAuto::length(px as f32))
            }
        }
        Some(sm::StyleValue::Clamp { .. }) => value_length_px(value?, env, font_size, 0.0)
            .map(|px| LengthPercentageAuto::length(px as f32)),
        Some(sm::StyleValue::LengthExpression { .. }) => {
            percentless_length_expression_px(value?, env, font_size)
                .map(|px| LengthPercentageAuto::length(px as f32))
        }
        Some(sm::StyleValue::Token { resolved, .. }) => resolved
            .as_deref()
            .and_then(|v| length_auto(env, font_size, Some(v))),
        _ => None,
    }
}

pub(super) fn dimension(
    env: LayoutEnvironment,
    font_size: f64,
    value: Option<&sm::StyleValue>,
) -> Option<Dimension> {
    match value {
        Some(sm::StyleValue::Keyword { value }) if value == "auto" => Some(Dimension::auto()),
        Some(sm::StyleValue::Keyword { value }) if value == "fill" => Some(Dimension::percent(1.0)),
        Some(sm::StyleValue::Keyword { value }) if value == "fit" => Some(Dimension::fit_content()),
        // CSS Sizing 3 §4.1: intrinsic size constraints map onto the layout
        // engine's min/max-content dimensions (taffy measures content natively).
        Some(sm::StyleValue::Keyword { value }) if value == "max-content" => {
            Some(Dimension::max_content())
        }
        Some(sm::StyleValue::Keyword { value }) if value == "min-content" => {
            Some(Dimension::min_content())
        }
        Some(sm::StyleValue::Length { value, unit }) => {
            if *unit == sm::LengthUnit::Percent {
                Some(Dimension::percent((*value / 100.0) as f32))
            } else {
                let px = value_length_px(
                    &sm::StyleValue::Length {
                        value: *value,
                        unit: *unit,
                    },
                    env,
                    font_size,
                    0.0,
                )?;
                Some(Dimension::length(px as f32))
            }
        }
        Some(sm::StyleValue::Clamp { .. }) => {
            value_length_px(value?, env, font_size, 0.0).map(|px| Dimension::length(px as f32))
        }
        Some(sm::StyleValue::LengthExpression { .. }) => {
            percentless_length_expression_px(value?, env, font_size)
                .map(|px| Dimension::length(px as f32))
        }
        Some(sm::StyleValue::Token { resolved, .. }) => resolved
            .as_deref()
            .and_then(|v| dimension(env, font_size, Some(v))),
        _ => None,
    }
}

pub(super) fn align_items(value: Option<&str>) -> Option<AlignItems> {
    Some(match value? {
        "start" => AlignItems::START,
        "center" => AlignItems::CENTER,
        "end" => AlignItems::END,
        "stretch" => AlignItems::STRETCH,
        "baseline" => AlignItems::BASELINE,
        _ => return None,
    })
}
pub(super) fn align_self_value(value: Option<&str>) -> Option<AlignSelf> {
    // CSS Anchor Positioning 1 §3.3.1: without a default anchor box, `anchor-center` is
    // `center`. The anchor pass centers an anchored box on its anchor.
    align_items(value.map(|value| {
        if value == "anchorCenter" {
            "center"
        } else {
            value
        }
    }))
}
pub(super) fn align_content_value(value: Option<&str>) -> Option<AlignContent> {
    Some(match value? {
        "start" => AlignContent::START,
        "center" => AlignContent::CENTER,
        "end" => AlignContent::END,
        "stretch" => AlignContent::STRETCH,
        "baseline" => AlignContent::START,
        "spaceBetween" => AlignContent::SPACE_BETWEEN,
        "spaceAround" => AlignContent::SPACE_AROUND,
        "spaceEvenly" => AlignContent::SPACE_EVENLY,
        _ => return None,
    })
}
pub(super) fn justify_content_value(value: Option<&str>) -> Option<JustifyContent> {
    align_content_value(value)
}

pub(super) fn simple_unmodeled_keyword(text: &str) -> Option<String> {
    let value = text
        .split_once(':')
        .map(|(_, value)| value)
        .unwrap_or(text)
        .trim()
        .trim_end_matches(';')
        .trim();
    let mut value = value.to_ascii_lowercase();
    if value.ends_with("!important") {
        value.truncate(value.len() - "!important".len());
        value = value.trim_end().to_owned();
    }
    (!value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
    .then_some(value)
}

pub(super) fn physical_float_side(style: &ComputedStyle) -> Option<String> {
    let value = keyword(&style.values, sm::StyleProperty::Float)?;
    let rtl = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
    match value {
        "left" => Some("left".to_owned()),
        "right" => Some("right".to_owned()),
        "inline-start" => Some(if rtl { "right" } else { "left" }.to_owned()),
        "inline-end" => Some(if rtl { "left" } else { "right" }.to_owned()),
        _ => None,
    }
}

pub(super) fn length_contains_percentage(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::Length { unit, .. } => *unit == sm::LengthUnit::Percent,
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => [min, preferred, max]
            .iter()
            .any(|length| length.unit == sm::LengthUnit::Percent),
        sm::StyleValue::Token { resolved, .. } => {
            resolved.as_deref().is_some_and(length_contains_percentage)
        }
        sm::StyleValue::LengthExpression { expression } => expression.contains_percentage(),
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .as_deref()
            .is_some_and(length_contains_percentage),
        _ => false,
    }
}

/// CSS 2.1 §10.8: a vertical-align length raises the box when positive and lowers it
/// when negative; percentages resolve against the element's own line-height. The returned
/// distance uses the positive-is-upward sign convention.
pub(super) fn vertical_align_length_offset(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
) -> Result<f64, String> {
    let Some(value) = style.values.get(&sm::StyleProperty::VerticalAlign) else {
        return Ok(0.0);
    };
    if matches!(value, sm::StyleValue::Keyword { .. }) {
        return Ok(0.0);
    }
    if length_contains_percentage(value) && env.font.lh.is_none() {
        return Err("percentage vertical-align requires a proven line-height".to_owned());
    }
    value_length_px(value, env, font_size, env.font.lh.unwrap_or(0.0))
        .filter(|offset| offset.is_finite())
        .ok_or_else(|| "vertical-align is not a proven length".to_owned())
}

pub(super) fn signed_non_percent_style_length_px(
    value: Option<&sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<f64> {
    let px = match value? {
        sm::StyleValue::Length {
            unit: sm::LengthUnit::Percent,
            ..
        } => return None,
        sm::StyleValue::Length { .. } => value_length_px(value?, env, font_size, 0.0)?,
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            if [min, preferred, max]
                .iter()
                .any(|length| length.unit == sm::LengthUnit::Percent)
            {
                return None;
            }
            value_length_px(value?, env, font_size, 0.0)?
        }
        sm::StyleValue::LengthExpression { expression } => {
            if expression.contains_percentage() {
                return None;
            }
            length_expression_px(expression, env, font_size, Some(0.0), None)?
        }
        sm::StyleValue::Token { resolved, .. } => {
            signed_non_percent_style_length_px(resolved.as_deref(), env, font_size)?
        }
        sm::StyleValue::Number { value } if *value == 0.0 => 0.0,
        _ => return None,
    };
    px.is_finite().then_some(px)
}

pub(super) fn non_percent_style_length_px(
    value: Option<&sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<f64> {
    signed_non_percent_style_length_px(value, env, font_size).filter(|px| *px >= 0.0)
}

pub(super) fn proven_non_auto_inset(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
) -> bool {
    match values.get(&property) {
        Some(sm::StyleValue::Length { .. }) | Some(sm::StyleValue::Clamp { .. }) => true,
        Some(sm::StyleValue::LengthExpression { expression }) => !expression.contains_percentage(),
        Some(sm::StyleValue::Number { value }) => *value == 0.0,
        Some(sm::StyleValue::Token {
            resolved: Some(resolved),
            ..
        }) => match resolved.as_ref() {
            sm::StyleValue::Length { .. } | sm::StyleValue::Clamp { .. } => true,
            sm::StyleValue::LengthExpression { expression } => !expression.contains_percentage(),
            sm::StyleValue::Number { value } => *value == 0.0,
            _ => false,
        },
        _ => false,
    }
}

pub(super) fn css_size_auto(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
) -> Option<bool> {
    match values.get(&property) {
        None => Some(true),
        Some(sm::StyleValue::Keyword { value }) if value == "auto" => Some(true),
        Some(sm::StyleValue::Keyword { .. }) => Some(false),
        Some(
            sm::StyleValue::Length { .. }
            | sm::StyleValue::Clamp { .. }
            | sm::StyleValue::LengthExpression { .. }
            | sm::StyleValue::Number { .. },
        ) => Some(false),
        Some(sm::StyleValue::Token { resolved, .. }) => {
            if let Some(resolved) = resolved.as_deref() {
                let mut values = BTreeMap::new();
                values.insert(property, resolved.clone());
                css_size_auto(&values, property)
            } else {
                None
            }
        }
        Some(_) => None,
    }
}

pub(super) fn computed_lengths_px(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
    env: LayoutEnvironment,
    font_size: f64,
) -> Option<f64> {
    value_length_px(values.get(&property)?, env, font_size, 0.0)
        .filter(|v| v.is_finite() && *v >= 0.0)
}

pub(super) fn style_value_length_expression(
    value: &sm::StyleValue,
) -> Option<&sm::LengthExpressionNode> {
    match value {
        sm::StyleValue::LengthExpression { expression } => Some(expression),
        sm::StyleValue::Token { resolved, .. } => {
            resolved.as_deref().and_then(style_value_length_expression)
        }
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .as_deref()
            .and_then(style_value_length_expression),
        sm::StyleValue::Color { .. }
        | sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::Position { .. } => None,
    }
}
