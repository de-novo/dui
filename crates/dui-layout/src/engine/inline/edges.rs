//! The margins, borders and padding of inline boxes.

use super::items::InlineEdges;
use crate::{
    engine::{
        output::EdgeSizes,
        reasons::push_unresolved_once,
        style_values::{
            keyword, length_contains_percentage, non_percent_style_length_px,
            signed_non_percent_style_length_px,
        },
        text_style::specified_font_size_of,
    },
    style::{ComputedStyle, LayoutEnvironment, value_length_px},
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

pub(in crate::engine) fn inline_padding_contains_percentage(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
) -> bool {
    [
        sm::StyleProperty::PaddingStart,
        sm::StyleProperty::PaddingEnd,
        sm::StyleProperty::PaddingTop,
        sm::StyleProperty::PaddingBottom,
    ]
    .iter()
    .any(|property| values.get(property).is_some_and(length_contains_percentage))
}

pub(in crate::engine) fn push_inline_percentage_padding_unknown(unresolved: &mut Vec<String>) {
    push_unresolved_once(
        unresolved,
        "padding: percentage padding in inline content is not proven",
    );
}

pub(in crate::engine) fn inline_box_extras_with_percent_basis(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
    percent_base: f64,
) -> (f64, f64, f64, f64) {
    let border = |property: sm::StyleProperty| -> f64 {
        if style.values.contains_key(&property) {
            horizontal_style_px_with_base(&style.values, property, env, font_size, percent_base)
        } else {
            horizontal_style_px_with_base(
                &style.values,
                sm::StyleProperty::BorderWidth,
                env,
                font_size,
                percent_base,
            )
        }
    };
    let padding = |property: sm::StyleProperty| -> f64 {
        horizontal_style_px_with_base(&style.values, property, env, font_size, percent_base)
    };
    (
        padding(sm::StyleProperty::PaddingStart) + border(sm::StyleProperty::BorderLeftWidth),
        padding(sm::StyleProperty::PaddingEnd) + border(sm::StyleProperty::BorderRightWidth),
        padding(sm::StyleProperty::PaddingTop) + border(sm::StyleProperty::BorderTopWidth),
        padding(sm::StyleProperty::PaddingBottom) + border(sm::StyleProperty::BorderBottomWidth),
    )
}

/// Whether an inline box has a horizontal margin, border or padding. Such a box makes a
/// line even without content (CSS 2.1 §9.4.2).
pub(super) fn inline_edges_take_space(style: &ComputedStyle, env: LayoutEnvironment) -> bool {
    let font_size = specified_font_size_of(style, env, env.root_font_size);
    let (start, end, _, _) = inline_box_extras(style, env, font_size);
    let (left, right, _, _) =
        inline_item_physical_margins(style, env, font_size).unwrap_or((0.0, 0.0, 0.0, 0.0));
    [start, end, left, right].iter().any(|edge| *edge != 0.0)
}

pub(in crate::engine) fn inline_box_extras(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
) -> (f64, f64, f64, f64) {
    inline_box_extras_with_percent_basis(style, env, font_size, 0.0)
}

pub(in crate::engine) fn inline_edges(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
) -> InlineEdges {
    let (left, right, top, bottom) = inline_box_extras(style, env, font_size);
    let padding = |property| horizontal_style_px(&style.values, property, env, font_size);
    let padding = EdgeSizes {
        left: padding(sm::StyleProperty::PaddingStart),
        top: padding(sm::StyleProperty::PaddingTop),
        right: padding(sm::StyleProperty::PaddingEnd),
        bottom: padding(sm::StyleProperty::PaddingBottom),
    };
    InlineEdges {
        border: EdgeSizes {
            left: left - padding.left,
            top: top - padding.top,
            right: right - padding.right,
            bottom: bottom - padding.bottom,
        },
        padding,
        rtl: keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl"),
    }
}

pub(super) fn atomic_inline_border_sizes(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
    horizontal_extras: f64,
    vertical_extras: f64,
) -> (Option<f64>, Option<f64>, bool) {
    let content_box = keyword(&style.values, sm::StyleProperty::BoxSizing) != Some("border-box");
    let width =
        non_percent_style_length_px(style.values.get(&sm::StyleProperty::Width), env, font_size)
            .map(|width| {
                if content_box {
                    width + horizontal_extras
                } else {
                    width
                }
            });
    let height =
        non_percent_style_length_px(style.values.get(&sm::StyleProperty::Height), env, font_size)
            .map(|height| {
                if content_box {
                    height + vertical_extras
                } else {
                    height
                }
            });
    (width, height, content_box)
}

pub(super) fn physical_margin_length_px(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
    left: bool,
) -> Option<f64> {
    let rtl = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
    let property = match (left, rtl) {
        (true, false) | (false, true) => sm::StyleProperty::MarginStart,
        _ => sm::StyleProperty::MarginEnd,
    };
    match style.values.get(&property) {
        None => Some(0.0),
        value => signed_non_percent_style_length_px(value, env, font_size),
    }
}

fn inline_margin_length_px(
    style: &ComputedStyle,
    property: sm::StyleProperty,
    env: LayoutEnvironment,
    font_size: f64,
) -> Result<f64, String> {
    match style.values.get(&property) {
        None => Ok(0.0),
        Some(sm::StyleValue::Keyword { value }) if value == "auto" => Ok(0.0),
        value => signed_non_percent_style_length_px(value, env, font_size).ok_or_else(|| {
            "margin in inline content is not a definite non-percentage length".to_owned()
        }),
    }
}

/// Physical margins of an atomic inline box. Percentage margins depend on the containing
/// block width and are deliberately unproven here rather than silently treated as zero.
pub(in crate::engine) fn inline_item_physical_margins(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
) -> Result<(f64, f64, f64, f64), String> {
    let rtl = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
    let left_property = if rtl {
        sm::StyleProperty::MarginEnd
    } else {
        sm::StyleProperty::MarginStart
    };
    let right_property = if rtl {
        sm::StyleProperty::MarginStart
    } else {
        sm::StyleProperty::MarginEnd
    };
    Ok((
        inline_margin_length_px(style, left_property, env, font_size)?,
        inline_margin_length_px(style, right_property, env, font_size)?,
        inline_margin_length_px(style, sm::StyleProperty::MarginTop, env, font_size)?,
        inline_margin_length_px(style, sm::StyleProperty::MarginBottom, env, font_size)?,
    ))
}

fn horizontal_style_px_with_base(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
    env: LayoutEnvironment,
    font_size: f64,
    percent_base: f64,
) -> f64 {
    match values.get(&property) {
        Some(value @ sm::StyleValue::Length { .. }) => {
            value_length_px(value, env, font_size, percent_base).unwrap_or(0.0)
        }
        Some(value @ sm::StyleValue::Clamp { .. }) => {
            value_length_px(value, env, font_size, percent_base).unwrap_or(0.0)
        }
        Some(sm::StyleValue::Token { resolved, .. }) => resolved
            .as_deref()
            .map(|resolved| {
                horizontal_style_px_with_base(
                    &BTreeMap::from([(property, resolved.clone())]),
                    property,
                    env,
                    font_size,
                    percent_base,
                )
            })
            .unwrap_or(0.0),
        _ => 0.0,
    }
}

pub(in crate::engine) fn horizontal_style_px(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    property: sm::StyleProperty,
    env: LayoutEnvironment,
    font_size: f64,
) -> f64 {
    horizontal_style_px_with_base(values, property, env, font_size, 0.0)
}
