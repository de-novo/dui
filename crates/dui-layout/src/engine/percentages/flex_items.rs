//! Percentages inside the items of a flex box that does not wrap: which size of an item they
//! refer to, and what keeps that size once they are lengths.

use crate::engine::{output::LayoutError, tree_build::builder::Builder};
use taffy::{
    BoxSizing, NodeId,
    prelude::{Display, FlexDirection, FlexWrap},
    style::{LengthPercentageAuto, Style},
};

fn failed(error: taffy::TaffyError) -> LayoutError {
    LayoutError(error.to_string())
}

/// Whether the main axis of a flex box is the one asked for.
pub(super) fn runs_along(style: &Style, vertical: bool) -> bool {
    let column = matches!(
        style.flex_direction,
        FlexDirection::Column | FlexDirection::ColumnReverse
    );
    style.display == Display::Flex && column == vertical
}

/// Whether a box is an item of a flex box along the axis asked for.
pub(super) fn flex_main_axis_item(builder: &Builder<'_>, index: usize, vertical: bool) -> bool {
    builder.records[index].parent.is_some_and(|parent| {
        let style = builder.tree.style(parent);
        style.is_ok_and(|style| runs_along(style, vertical))
    })
}

/// Whether the width of a flex item is one that the row gives out from a length: such an item
/// has a definite width when the row has one (CSS Flexbox 1 §9.8), whatever it grew or shrank by.
pub(super) fn is_settled_along_row(
    builder: &Builder<'_>,
    index: usize,
    style: &Style,
) -> Result<bool, LayoutError> {
    let Some(parent) = builder.records[index].parent else {
        return Ok(false);
    };
    let row = builder.tree.style(parent).map_err(failed)?;
    Ok(runs_along(row, false)
        && row.flex_wrap == FlexWrap::NoWrap
        && starts_from_a_length(style, false))
}

/// Whether an item starts from a length and not from what is inside it.
fn starts_from_a_length(style: &Style, vertical: bool) -> bool {
    let size = if vertical {
        style.size.height
    } else {
        style.size.width
    };
    let basis = style.flex_basis;
    basis.into_option().is_some() || basis.is_auto() && size.into_option().is_some()
}

/// A share of the size of a flex item does not count towards the automatic minimum of that item
/// (CSS Flexbox 1 §4.5): there it acts as `auto`, as it did in the layout so far. So the items
/// around a box keep the size of that layout as their least one before the share becomes a length.
pub(super) fn hold_items_around(
    builder: &mut Builder<'_>,
    taffy: NodeId,
    vertical: bool,
) -> Result<(), LayoutError> {
    let parent = |node| {
        let record = builder.records.iter().find(|record| record.taffy == node)?;
        record.parent
    };
    let around: Vec<_> = std::iter::successors(parent(taffy), |&node| parent(node)).collect();
    for pair in around.windows(2) {
        let (item, flex) = (pair[0], builder.tree.style(pair[1]).map_err(failed)?);
        if !runs_along(flex, vertical) || flex.flex_wrap != FlexWrap::NoWrap {
            continue;
        }
        let mut style = builder.tree.style(item).cloned().map_err(failed)?;
        let least = if vertical {
            style.min_size.height
        } else {
            style.min_size.width
        };
        if !starts_from_a_length(&style, vertical) || !least.is_auto() {
            continue;
        }
        let layout = builder.tree.layout(item).map_err(failed)?;
        let (padding, border) = (layout.padding, layout.border);
        let (mut size, edges) = if vertical {
            (
                layout.size.height,
                padding.top + padding.bottom + border.top + border.bottom,
            )
        } else {
            (
                layout.size.width,
                padding.left + padding.right + border.left + border.right,
            )
        };
        if style.box_sizing == BoxSizing::ContentBox {
            size -= edges;
        }
        let least = LengthPercentageAuto::length(size.max(0.0));
        if vertical {
            style.min_size.height = least;
        } else {
            style.min_size.width = least;
        }
        builder.tree.set_style(item, style).map_err(failed)?;
    }
    Ok(())
}
