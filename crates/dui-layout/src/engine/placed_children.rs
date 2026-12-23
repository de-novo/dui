//! Children that a parent places itself rather than through its flow: edge constraints
//! ([`super::constraint_layout`]), bar slots ([`super::slot_placement`]) and lanes
//! ([`super::lane_grid`]). They leave the
//! flow as absolutely positioned boxes of automatic size, which measures them with their
//! content, and later get the frames their parent decides in its content box.

use super::{
    box_style::hold_positioned_descendants, output::LayoutError, tree_build::builder::Builder,
};
use taffy::{
    prelude::{BoxSizing, Dimension, LengthPercentageAuto, Position, Rect, Size, Style},
    style::ExpandedLengthPercentage,
};

/// A frame in the content box of the parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
}

/// Take `children` (record indices) of the record `parent` out of the flow.
pub(super) fn take_out_of_flow(
    builder: &mut Builder<'_>,
    parent: usize,
    children: &[usize],
) -> Result<(), LayoutError> {
    let node = builder.records[parent].taffy;
    let mut style = builder.tree.style(node)?.clone();
    hold_positioned_descendants(&mut style);
    builder.tree.set_style(node, style)?;
    for &index in children {
        let node = builder.records[index].taffy;
        let mut style = builder.tree.style(node)?.clone();
        style.position = Position::Absolute;
        style.inset = Rect::auto();
        style.margin = Rect::zero();
        builder.tree.set_style(node, style)?;
    }
    Ok(())
}

/// The width and height of the content box of the record `parent`.
pub(super) fn content_box(builder: &Builder<'_>, parent: usize) -> Result<[f64; 2], LayoutError> {
    let layout = builder.tree.layout(builder.records[parent].taffy)?;
    let (padding, border) = (layout.padding, layout.border);
    Ok([
        f64::from(layout.size.width - padding.left - padding.right - border.left - border.right),
        f64::from(layout.size.height - padding.top - padding.bottom - border.top - border.bottom),
    ])
}

/// The gap of `style` between boxes side by side, or else one above another.
pub(super) fn gap_length(style: &Style, across: bool, content: [f64; 2]) -> f64 {
    let (gap, room) = if across {
        (style.gap.width, content[0])
    } else {
        (style.gap.height, content[1])
    };
    match gap.expand() {
        ExpandedLengthPercentage::Length(value) => f64::from(value),
        ExpandedLengthPercentage::Percent(fraction) => f64::from(fraction) * room,
        ExpandedLengthPercentage::Calc(_) => 0.0,
    }
}

/// The measured border-box size of the record `child`.
pub(super) fn measured(builder: &Builder<'_>, child: usize) -> Result<[f64; 2], LayoutError> {
    let size = builder.tree.layout(builder.records[child].taffy)?.size;
    Ok([f64::from(size.width), f64::from(size.height)])
}

/// Give the record `child` of the record `parent` its frame.
pub(super) fn set_frame(
    builder: &mut Builder<'_>,
    parent: usize,
    child: usize,
    frame: Frame,
) -> Result<(), LayoutError> {
    let padding = builder.tree.layout(builder.records[parent].taffy)?.padding;
    let node = builder.records[child].taffy;
    let mut style = builder.tree.style(node)?.clone();
    style.inset.left = LengthPercentageAuto::length((f64::from(padding.left) + frame.x) as f32);
    style.inset.top = LengthPercentageAuto::length((f64::from(padding.top) + frame.y) as f32);
    builder.tree.set_style(node, style)?;
    set_size(builder, child, [Some(frame.width), Some(frame.height)])
}

/// Give the record `child` a border-box width or height, or both.
pub(super) fn set_size(
    builder: &mut Builder<'_>,
    child: usize,
    [width, height]: [Option<f64>; 2],
) -> Result<(), LayoutError> {
    let node = builder.records[child].taffy;
    let mut style = builder.tree.style(node)?.clone();
    let own = builder.tree.layout(node)?;
    let edges = match style.box_sizing {
        BoxSizing::BorderBox => Size::ZERO,
        BoxSizing::ContentBox => Size {
            width: own.padding.left + own.padding.right + own.border.left + own.border.right,
            height: own.padding.top + own.padding.bottom + own.border.top + own.border.bottom,
        },
    };
    if let Some(width) = width {
        style.size.width = Dimension::length((width as f32 - edges.width).max(0.0));
    }
    if let Some(height) = height {
        style.size.height = Dimension::length((height as f32 - edges.height).max(0.0));
    }
    builder.tree.set_style(node, style)?;
    Ok(())
}
