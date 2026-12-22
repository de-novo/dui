//! Marks length expressions with a percentage, which only a later pass can resolve.

use crate::{
    engine::style_values::{length_contains_percentage, style_value_length_expression},
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

fn value_has_percentage_length_expression(value: &sm::StyleValue) -> bool {
    match value {
        sm::StyleValue::LengthExpression { expression } => expression.contains_percentage(),
        sm::StyleValue::BorderSpacing {
            horizontal,
            vertical,
        } => horizontal.contains_percentage() || vertical.contains_percentage(),
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .is_some_and(value_has_percentage_length_expression),
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .as_deref()
            .is_some_and(value_has_percentage_length_expression),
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
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::Position { .. } => false,
    }
}

/// Percentage leaves inside a typed length expression use the containing block,
/// whose size is layout-dependent. Keep the expression out of the first solver pass;
/// the post-pass below evaluates it only after the property's CSS 2 basis is proven.
fn percentage_layout_expression_property(property: sm::StyleProperty) -> bool {
    use sm::StyleProperty as P;
    matches!(
        property,
        P::Width
            | P::Height
            | P::MinWidth
            | P::MaxWidth
            | P::MinHeight
            | P::MaxHeight
            | P::Top
            | P::Right
            | P::Bottom
            | P::Left
            | P::PaddingTop
            | P::PaddingBottom
            | P::PaddingStart
            | P::PaddingEnd
            | P::MarginTop
            | P::MarginBottom
            | P::MarginStart
            | P::MarginEnd
            | P::Gap
            | P::RowGap
            | P::ColumnGap
            | P::FlexBasis
            | P::ColumnWidth
            | P::TextIndent
            | P::BorderWidth
            | P::BorderTopWidth
            | P::BorderRightWidth
            | P::BorderBottomWidth
            | P::BorderLeftWidth
    )
}

pub(in crate::engine) fn mark_percentage_length_expressions(style: &mut ComputedStyle) {
    let pending = style
        .values
        .iter()
        .filter(|(property, value)| {
            percentage_layout_expression_property(**property)
                && value_has_percentage_length_expression(value)
        })
        .map(|(property, _)| *property)
        .collect::<Vec<_>>();
    for property in pending {
        let Some(value) = style.values.remove(&property) else {
            continue;
        };
        let name = serde_json::to_string(&property)
            .unwrap_or_else(|_| "style".to_owned())
            .trim_matches('"')
            .to_owned();
        style.unresolved_values.insert(property, value);
        let message = format!("{name}: {}", sm::PENDING_CSS_CALCULATION);
        if !style.unresolved.contains(&message) {
            style.unresolved.push(message);
        }
    }
}

pub(in crate::engine) fn pending_calc_length_evidence(entry: &str) -> bool {
    let Some((property, reason)) = entry.split_once(':') else {
        return false;
    };
    matches!(
        property,
        "width"
            | "height"
            | "minWidth"
            | "maxWidth"
            | "minHeight"
            | "maxHeight"
            | "top"
            | "right"
            | "bottom"
            | "left"
    ) && reason.trim() == sm::PENDING_CSS_CALCULATION
}

pub(in crate::engine) fn pending_percentage_length_expression(
    style: &ComputedStyle,
    property: sm::StyleProperty,
) -> Option<&sm::LengthExpressionNode> {
    style_value_length_expression(style.unresolved_values.get(&property)?)
        .filter(|expression| expression.contains_percentage())
}

// Check the original lengths before lowering. A clamp with percentage
// terms can otherwise look like a fixed length in the layout tree.
pub(in crate::engine) fn height_basis_uses_percentage(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
) -> bool {
    use sm::StyleProperty as P;
    [
        P::Height,
        P::MinHeight,
        P::MaxHeight,
        P::PaddingTop,
        P::PaddingBottom,
        P::BorderTopWidth,
        P::BorderBottomWidth,
    ]
    .iter()
    .any(|property| values.get(property).is_some_and(length_contains_percentage))
}
