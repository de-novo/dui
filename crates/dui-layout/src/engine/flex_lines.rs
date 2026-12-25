//! Which items share a line of a wrapping row, when their widths are parts of the row.
//!
//! Chrome takes a used width down to 1/64 px, so six columns of 16.66666667% stand on one
//! line. The solver adds them up in single precision, where they are a hair wider than the
//! row, and moves the last one to the next line. Measured in Chrome 161 in a row of 1094px:
//! three items of 33.3334% share a line, and three of 33.334% do not.

use super::{
    output::LayoutError,
    placed_children::{content_box, gap_length, set_size},
    tree_build::builder::Builder,
};
use taffy::{
    AvailableSpace, NodeId,
    prelude::{BoxSizing, Dimension, Display, FlexDirection, FlexWrap, Position, Size, Style},
    style::ExpandedDimension,
};

/// Give the parts of a row their widths in layout units where that changes its lines.
pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    for row in 0..builder.records.len() {
        // A row inside another one has its width only when the lines of that one are right.
        if let Some(widths) = other_lines(builder, row)? {
            for (item, width) in widths {
                set_size(builder, item, [Some(width), None])?;
                let node = builder.records[item].taffy;
                let mut style = builder.tree.style(node)?.clone();
                style.flex_basis = Dimension::auto();
                builder.tree.set_style(node, style)?;
            }
            builder.compute_layout(root, available)?;
        }
    }
    Ok(())
}

/// `width` in whole layout units. The solver may keep a whole one a hair under it.
fn whole_units(width: f64) -> f64 {
    ((width + 1.0 / 4096.0) * 64.0).floor() / 64.0
}

/// The part of the row that an item asks for as its width.
fn part(style: &Style) -> Option<f64> {
    let asked = if style.flex_basis.is_auto() {
        style.size.width
    } else {
        style.flex_basis
    };
    let ExpandedDimension::Percent(part) = asked.expand() else {
        return None;
    };
    Some(f64::from(part))
}

/// The widths of the items of `row` that are parts of it, if its lines are others with them.
fn other_lines(
    builder: &Builder<'_>,
    row: usize,
) -> Result<Option<Vec<(usize, f64)>>, LayoutError> {
    let node = builder.records[row].taffy;
    let style = builder.tree.style(node)?;
    if style.display != Display::Flex
        || style.flex_wrap == FlexWrap::NoWrap
        || !matches!(
            style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        )
    {
        return Ok(None);
    }
    let content = content_box(builder, row)?;
    let gap = gap_length(style, true, content);
    let (mut raw, mut whole, mut parts) = (Vec::new(), Vec::new(), Vec::new());
    for child in builder.tree.children(node)? {
        let style = builder.tree.style(child)?;
        if style.position == Position::Absolute || style.display == Display::None {
            continue;
        }
        let layout = builder.tree.layout(child)?;
        let margins = f64::from(layout.margin.left + layout.margin.right);
        let Some(part) = part(style) else {
            // What another item asks for is its width only while it neither grows nor shrinks.
            if style.flex_grow > 0.0 {
                return Ok(None);
            }
            raw.push(f64::from(layout.size.width) + margins);
            whole.push(whole_units(f64::from(layout.size.width)) + margins);
            continue;
        };
        let edges = match style.box_sizing {
            BoxSizing::BorderBox => 0.0,
            BoxSizing::ContentBox => f64::from(
                layout.padding.left
                    + layout.padding.right
                    + layout.border.left
                    + layout.border.right,
            ),
        };
        let width = part * content[0];
        raw.push(width + edges + margins);
        whole.push(whole_units(width) + edges + margins);
        if let Some(index) = builder.records.iter().position(|at| at.taffy == child) {
            parts.push((index, whole_units(width) + edges));
        }
    }
    if parts.is_empty() {
        return Ok(None);
    }
    let changed = breaks(&raw, gap, content[0]) != breaks(&whole, gap, content[0]);
    Ok(changed.then_some(parts))
}

/// The items that start a line after the first, added up as the solver does.
fn breaks(widths: &[f64], gap: f64, room: f64) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut length = 0.0_f32;
    for (index, width) in widths.iter().enumerate() {
        length += *width as f32 + if length > 0.0 { gap as f32 } else { 0.0 };
        if length > room as f32 && index > starts.last().copied().unwrap_or(0) {
            starts.push(index);
            length = *width as f32;
        }
    }
    starts
}
