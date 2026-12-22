//! Floats met inside inline content.

use super::{
    edges::{atomic_inline_border_sizes, inline_box_extras, physical_margin_length_px},
    items::{InlineChar, InlineItem, ReplacedInline},
    white_space::wrapping_space,
};
use crate::{
    engine::style_values::physical_float_side,
    style::{ComputedStyle, LayoutEnvironment},
};

const FLOAT_INSIDE_INLINE_UNKNOWN: &str =
    "float: floated box inside inline content requires block-in-inline layout";

pub(in crate::engine) fn push_float_inside_inline_unknown(unresolved: &mut Vec<String>) {
    if !unresolved
        .iter()
        .any(|reason| reason.as_str() == FLOAT_INSIDE_INLINE_UNKNOWN)
    {
        unresolved.push(FLOAT_INSIDE_INLINE_UNKNOWN.to_owned());
    }
}

pub(super) fn inline_item_within(items: &[InlineItem], mut item: usize, container: usize) -> bool {
    loop {
        if item == container {
            return true;
        }
        let Some(next) = items.get(item).and_then(|item| item.container) else {
            return false;
        };
        item = next;
    }
}

/// Whether this atomic inline item already has significant inline content before the
/// float's static position. Collapsible white space at the start does not count (CSS 2.1
/// §16.6.1); preserved white space does.
fn atomic_item_has_prior_content(
    items: &[InlineItem],
    chars: &[InlineChar],
    container: usize,
) -> bool {
    chars.iter().any(|part| {
        let collapsible_space = wrapping_space(part.ch)
            && !matches!(
                part.style.white_space.as_str(),
                "pre" | "pre-wrap" | "pre-line" | "break-spaces"
            );
        !collapsible_space
            && part
                .item
                .is_some_and(|item| inline_item_within(items, item, container))
    })
}

/// A narrow provable case of a float inside an atomic inline box: a direct replaced child
/// at the first significant static position whose border box stays entirely in the float
/// side's padding/margin area. It cannot shorten any line box horizontally, so removing it
/// from the flattened inline token stream does not change the atomic box's inline content.
pub(in crate::engine) fn can_extract_atomic_replaced_float(
    style: &ComputedStyle,
    replaced: &ReplacedInline,
    env: LayoutEnvironment,
    font_size: f64,
    items: &[InlineItem],
    chars: &[InlineChar],
    direct_container: Option<usize>,
) -> bool {
    let Some(container) = direct_container.filter(|item| items[*item].atomic) else {
        return false;
    };
    if atomic_item_has_prior_content(items, chars, container) {
        return false;
    }
    if replaced.percent_width.is_some() || replaced.percent_max_width.is_some() {
        return false;
    }
    let Some(side) = physical_float_side(style) else {
        return false;
    };
    let left = side == "left";
    let Some(margin) = physical_margin_length_px(style, env, font_size, left) else {
        return false;
    };
    let border_width = replaced.width + replaced.horizontal_extras;
    border_width.is_finite() && margin + border_width <= 1e-6
}

/// The same extraction proof for a non-replaced element with definite dimensions. This
/// intentionally rejects automatic sizing: shrink-to-fit floats depend on their contents
/// and are not part of the narrow case proven here.
pub(super) fn can_extract_atomic_sized_float(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    font_size: f64,
    items: &[InlineItem],
    chars: &[InlineChar],
    containing_item: Option<usize>,
    direct_child_of_item: bool,
) -> bool {
    let Some(container) = containing_item.filter(|item| items[*item].atomic) else {
        return false;
    };
    if !direct_child_of_item || atomic_item_has_prior_content(items, chars, container) {
        return false;
    }
    let Some(side) = physical_float_side(style) else {
        return false;
    };
    let (horizontal_start, horizontal_end, vertical_start, vertical_end) =
        inline_box_extras(style, env, font_size);
    let (width, height, _) = atomic_inline_border_sizes(
        style,
        env,
        font_size,
        horizontal_start + horizontal_end,
        vertical_start + vertical_end,
    );
    let (Some(border_width), Some(_)) = (width, height) else {
        return false;
    };
    let left = side == "left";
    let Some(margin) = physical_margin_length_px(style, env, font_size, left) else {
        return false;
    };
    border_width.is_finite() && margin + border_width <= 1e-6
}
