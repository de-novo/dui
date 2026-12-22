//! The computed `text-indent` a child inherits.

use super::font_state::FontSizeState;
use super::length::resolve_inherited_length_px;
use crate::options::Viewport;
use dui_core::source_model as sm;

/// Text-indent percentages keep their layout basis, and underline-offset percentages stay
/// relative to the inheriting element's font size. Font-relative length components become
/// absolute on the element that declares them while the percentage itself stays symbolic.
pub(super) fn compute_text_indent_inherited(
    property: sm::StyleProperty,
    value: &sm::StyleValue,
    from: &sm::StyleSource,
    reference_font_size: Option<FontSizeState>,
    root_font_size: Option<FontSizeState>,
    viewport: Option<Viewport>,
    depth: usize,
) -> (sm::StyleValue, Option<f64>) {
    if depth > 8 {
        return (
            sm::StyleValue::Unresolved {
                text: from.text.clone(),
                reason: "Token recursion while computing inherited text-indent".into(),
                refinement: None,
            },
            None,
        );
    }
    let component = |length: &sm::Length| -> Result<(sm::Length, Option<f64>), String> {
        if length.unit == sm::LengthUnit::Percent {
            return Ok((length.clone(), None));
        }
        match resolve_inherited_length_px(
            length,
            property,
            reference_font_size,
            root_font_size,
            viewport,
        )? {
            Some(px) if px.is_finite() => {
                if matches!(
                    length.unit,
                    sm::LengthUnit::Em
                        | sm::LengthUnit::Ch
                        | sm::LengthUnit::Ex
                        | sm::LengthUnit::Cap
                        | sm::LengthUnit::Ic
                        | sm::LengthUnit::Lh
                ) {
                    Ok((
                        sm::Length {
                            value: px,
                            unit: sm::LengthUnit::Px,
                        },
                        Some(px),
                    ))
                } else {
                    Ok((length.clone(), Some(px)))
                }
            }
            _ => Ok((length.clone(), None)),
        }
    };
    match value {
        sm::StyleValue::Token { resolved, .. } => match resolved.as_deref() {
            Some(inner) => compute_text_indent_inherited(
                property,
                inner,
                from,
                reference_font_size,
                root_font_size,
                viewport,
                depth + 1,
            ),
            None => (value.clone(), None),
        },
        sm::StyleValue::Length {
            value: amount,
            unit,
        } => {
            let length = sm::Length {
                value: *amount,
                unit: *unit,
            };
            match component(&length) {
                Ok((length, px)) => (
                    sm::StyleValue::Length {
                        value: length.value,
                        unit: length.unit,
                    },
                    px,
                ),
                Err(reason) => (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason,
                        refinement: None,
                    },
                    None,
                ),
            }
        }
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            let resolved = [min, preferred, max].map(component);
            let [min, preferred, max] = resolved;
            match (min, preferred, max) {
                (Ok((min, _)), Ok((preferred, px)), Ok((max, _))) => (
                    sm::StyleValue::Clamp {
                        min,
                        preferred,
                        max,
                    },
                    px,
                ),
                (Err(reason), _, _) | (_, Err(reason), _) | (_, _, Err(reason)) => (
                    sm::StyleValue::Unresolved {
                        text: from.text.clone(),
                        reason,
                        refinement: None,
                    },
                    None,
                ),
            }
        }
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
        | sm::StyleValue::Unresolved { .. } => (value.clone(), None),
    }
}
