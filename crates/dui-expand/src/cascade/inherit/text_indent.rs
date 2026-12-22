//! The computed `text-indent` a child inherits.

use super::length::LengthReference;
use dui_core::source_model as sm;

/// Text-indent percentages keep their layout basis, and underline-offset percentages stay
/// relative to the inheriting element's font size. Font-relative length components become
/// absolute on the element that declares them while the percentage itself stays symbolic.
pub(super) fn compute_text_indent_inherited(
    value: &sm::StyleValue,
    lengths: &LengthReference,
    depth: usize,
) -> Result<sm::StyleValue, String> {
    if depth > 8 {
        return Err("Token recursion while computing inherited text-indent".into());
    }
    let component = |length: &sm::Length| {
        if length.unit == sm::LengthUnit::Percent {
            return Ok(length.clone());
        }
        let inherited = lengths.inherited(length)?;
        Ok::<_, String>(inherited.unwrap_or_else(|| length.clone()))
    };
    match value {
        sm::StyleValue::Token {
            resolved: Some(inner),
            ..
        } => compute_text_indent_inherited(inner, lengths, depth + 1),
        sm::StyleValue::Token { resolved: None, .. } => Ok(value.clone()),
        sm::StyleValue::Length {
            value: amount,
            unit,
        } => {
            let length = component(&sm::Length {
                value: *amount,
                unit: *unit,
            })?;
            Ok(sm::StyleValue::Length {
                value: length.value,
                unit: length.unit,
            })
        }
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => Ok(sm::StyleValue::Clamp {
            min: component(min)?,
            preferred: component(preferred)?,
            max: component(max)?,
        }),
        sm::StyleValue::Number { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Color { .. }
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
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Unresolved { .. } => Ok(value.clone()),
    }
}
