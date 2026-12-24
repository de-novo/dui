//! The offset of a relatively positioned box from its place in the flow (CSS 2 §9.4.3).
//!
//! The box is drawn moved, but the boxes around it are laid out as if it were not: a
//! relatively positioned float shortens the lines beside its unmoved place.

use super::{
    inline::items::{InlineItem, InlineToken},
    output::BoxNode,
    reasons::push_unresolved_once,
    style_values::keyword,
    tree_shift::translate_tree,
};
use crate::style::{ComputedStyle, LayoutEnvironment, value_length_px};
use dui_core::source_model::{LengthUnit, StyleProperty as P, StyleValue};
use std::collections::BTreeMap;

/// The relative offset `(x, y)` taffy applied to a box, in CSS px. `top` wins over
/// `bottom` and `left` over `right`; a percentage or an unresolved length counts as zero.
pub(super) fn of(style: &taffy::Style) -> (f64, f64) {
    if style.position != taffy::Position::Relative {
        return (0.0, 0.0);
    }
    let length = |value: taffy::LengthPercentageAuto| {
        value
            .resolve_to_option(f32::NAN, |_, _| f32::NAN)
            .filter(|value| value.is_finite())
            .map(f64::from)
    };
    let inset = style.inset;
    let x = length(inset.left)
        .or_else(|| length(inset.right).map(|right| -right))
        .unwrap_or(0.0);
    let y = length(inset.top)
        .or_else(|| length(inset.bottom).map(|bottom| -bottom))
        .unwrap_or(0.0);
    (x, y)
}

/// The relative offset `(x, y)` of an inline box, which the solver does not place, in CSS px.
pub(super) fn of_inline(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
    unresolved: &mut Vec<String>,
) -> (f64, f64) {
    if keyword(&style.values, P::Position) != Some("relative") {
        return (0.0, 0.0);
    }
    let mut length = |property: P, name: &str| {
        let value = style.values.get(&property)?;
        if matches!(
            value,
            StyleValue::Length {
                unit: LengthUnit::Percent,
                ..
            }
        ) {
            push_unresolved_once(
                unresolved,
                &format!("{name}: a percentage offset of an inline box is not laid out"),
            );
            return None;
        }
        value_length_px(value, env, font_size, 0.0)
    };
    let mut axis = |start: (P, &str), end: (P, &str)| {
        length(start.0, start.1)
            .or_else(|| length(end.0, end.1).map(|end| -end))
            .unwrap_or(0.0)
    };
    let x = axis((P::Left, "left"), (P::Right, "right"));
    let y = axis((P::Top, "top"), (P::Bottom, "bottom"));
    (x, y)
}

/// Moves the inline boxes and the text of a block by their offsets. A box moves with every
/// inline box around it.
pub(super) fn move_inline(out: &mut BoxNode, items: &[InlineItem], tokens: &[InlineToken]) {
    if items.iter().all(|item| item.relative == (0.0, 0.0)) {
        return;
    }
    let whole = |index: usize| {
        std::iter::successors(items.get(index), |item| items.get(item.parent?))
            .fold((0.0, 0.0), |(x, y), item| {
                (x + item.relative.0, y + item.relative.1)
            })
    };
    let boxes: BTreeMap<&str, (f64, f64)> = items
        .iter()
        .enumerate()
        .map(|(index, item)| (item.id.as_str(), whole(index)))
        .collect();
    for child in &mut out.children {
        if let Some((x, y)) = boxes.get(child.id.as_str()) {
            translate_tree(child, *x, *y);
        }
    }
    let texts: BTreeMap<&str, (f64, f64)> = tokens
        .iter()
        .flat_map(|token| &token.segments)
        .filter_map(|segment| Some((segment.node_id.as_deref()?, whole(segment.item?))))
        .collect();
    for line in &mut out.text_lines {
        let moved = line.node_id.as_deref().and_then(|id| texts.get(id));
        if let Some((x, y)) = moved {
            line.x += x;
            line.y += y;
            line.baseline += if line.turn.is_some() { x } else { y };
        }
    }
}
