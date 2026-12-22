//! `maxItemsPerLine`: a wrapping flex container ends a line after a number of items, as
//! Compose `FlowRow` and `FlowColumn` do with `maxItemsInEachLine`. A line also ends when the
//! next item has no room, and the count starts again on every line.
//!
//! Flex layout has no forced line break, so the pass adds them: an empty leaf as wide as a
//! whole line (as tall, in a column) after the last item of every line. A break has no
//! record, so it is in no box. Taffy keeps a line's cross size at zero or more, so a break
//! cannot take back the gap before it; instead the container's cross gap becomes zero and
//! every break is one gap thick, which keeps the lines one gap apart. Lines are found from
//! the laid-out items, and one break is added per round until every line ends in one. Free
//! cross space shared by `alignContent: stretch` or a `space-*` value would count the break
//! lines too, so such a container is reported.

use super::{
    output::LayoutError,
    reasons::push_unresolved_once,
    style_values::{keyword, number},
    tree_build::builder::Builder,
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    AvailableSpace, Direction, NodeId,
    prelude::{Dimension, Display, FlexDirection, LengthPercentage, Position, Size, Style},
    style::{AlignContentKeyword, ExpandedLengthPercentage},
};

/// Why the lines of a container may sit apart from where the platform puts them.
pub(in crate::engine) const SHARED_CROSS_SPACE: &str = "maxItemsPerLine: free cross space \
     shared out by alignContent counts the line breaks as lines";

/// The most items in one line of a wrapping flex container.
pub(super) fn of(values: &BTreeMap<sm::StyleProperty, sm::StyleValue>) -> Option<usize> {
    let wraps = matches!(
        keyword(values, sm::StyleProperty::Wrap),
        Some("wrap" | "wrap-reverse")
    );
    let flex = matches!(
        keyword(values, sm::StyleProperty::Display),
        Some("flex" | "inline-flex")
    );
    let limit = number(values, sm::StyleProperty::MaxItemsPerLine)?;
    (wraps && flex && limit >= 1.0).then_some(limit as usize)
}

/// Break the lines of every limited container.
pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let limited: Vec<(usize, usize)> = builder
        .records
        .iter()
        .enumerate()
        .filter_map(|(index, record)| {
            let limit = builder.max_items_per_line.get(&record.model_id)?;
            Some((index, *limit))
        })
        .collect();
    for (index, limit) in limited {
        let node = builder.records[index].taffy;
        if shares_cross_space(builder.tree.style(node)?) {
            push_unresolved_once(&mut builder.records[index].unresolved, SHARED_CROSS_SPACE);
        }
        let thickness = take_cross_gap(builder, node)?;
        builder.compute_layout(root, available)?;
        let mut breaks = Vec::new();
        while let Some(after) = unbroken_line_end(builder, node, &breaks, limit)? {
            let spacer = builder
                .tree
                .new_leaf(line_break(builder.tree.style(node)?, thickness))?;
            let at = builder
                .tree
                .children(node)?
                .iter()
                .position(|child| *child == after)
                .map_or(0, |position| position + 1);
            builder.tree.insert_child_at_index(node, at, spacer)?;
            breaks.push(spacer);
            builder.compute_layout(root, available)?;
        }
    }
    Ok(())
}

fn shares_cross_space(style: &Style) -> bool {
    matches!(
        style.align_content.keyword,
        AlignContentKeyword::Normal
            | AlignContentKeyword::Stretch
            | AlignContentKeyword::SpaceBetween
            | AlignContentKeyword::SpaceAround
            | AlignContentKeyword::SpaceEvenly
    )
}

fn is_row(style: &Style) -> bool {
    matches!(
        style.flex_direction,
        FlexDirection::Row | FlexDirection::RowReverse
    )
}

/// Set the cross gap of `container` to zero and return it in pixels. A percentage gap is of
/// the content box laid out.
fn take_cross_gap(builder: &mut Builder<'_>, container: NodeId) -> Result<f32, LayoutError> {
    let layout = *builder.tree.layout(container)?;
    let mut style = builder.tree.style(container)?.clone();
    let row = is_row(&style);
    let (gap, basis) = if row {
        let content = layout.size.height
            - layout.padding.top
            - layout.padding.bottom
            - layout.border.top
            - layout.border.bottom;
        (&mut style.gap.height, content)
    } else {
        let content = layout.size.width
            - layout.padding.left
            - layout.padding.right
            - layout.border.left
            - layout.border.right;
        (&mut style.gap.width, content)
    };
    let pixels = match gap.expand() {
        ExpandedLengthPercentage::Length(value) => value,
        ExpandedLengthPercentage::Percent(fraction) => fraction * basis,
        ExpandedLengthPercentage::Calc(_) => 0.0,
    };
    *gap = LengthPercentage::length(0.0);
    builder.tree.set_style(container, style)?;
    Ok(pixels)
}

/// The style of an empty item that fills a line of `container`, `thickness` thick.
fn line_break(container: &Style, thickness: f32) -> Style {
    let mut size = Size::auto();
    if is_row(container) {
        size.height = Dimension::length(thickness);
    } else {
        size.width = Dimension::length(thickness);
    }
    Style {
        flex_basis: Dimension::percent(1.0),
        flex_shrink: 0.0,
        flex_grow: 0.0,
        size,
        ..Style::default()
    }
}

/// The item that ends a line not yet followed by a break: the last of a line without room
/// for the next item, or the last a line may hold.
fn unbroken_line_end(
    builder: &Builder<'_>,
    container: NodeId,
    breaks: &[NodeId],
    limit: usize,
) -> Result<Option<NodeId>, LayoutError> {
    let style = builder.tree.style(container)?;
    let row = is_row(style);
    let reversed = matches!(
        style.flex_direction,
        FlexDirection::RowReverse | FlexDirection::ColumnReverse
    ) != (row && style.direction == Direction::Rtl);
    let mut count = 0;
    let mut previous_end: Option<f32> = None;
    let mut last = None;
    for child in builder.tree.children(container)? {
        let item = builder.tree.style(child)?;
        if item.display == Display::None || item.position == Position::Absolute {
            continue;
        }
        if breaks.contains(&child) {
            count = 0;
            previous_end = None;
            continue;
        }
        let layout = builder.tree.layout(child)?;
        let (start, size) = if row {
            (layout.location.x, layout.size.width)
        } else {
            (layout.location.y, layout.size.height)
        };
        let (start, end) = if reversed {
            (-(start + size), -start)
        } else {
            (start, start + size)
        };
        let wrapped = previous_end.is_some_and(|previous| start < previous - 0.5);
        if wrapped || count == limit {
            return Ok(last);
        }
        count += 1;
        previous_end = Some(end);
        last = Some(child);
    }
    Ok(None)
}
