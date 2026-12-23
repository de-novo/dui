//! Minimum and maximum sizes given as `min-content`, `max-content` or `fit-content`
//! (CSS Sizing 3 §4.1). The solver takes only lengths, percentages and `auto` for a limit,
//! so the size is measured and set as a length.
use super::{
    content_box::{layout_content_height, layout_content_width},
    output::LayoutError,
    solver::compute_tree_layout,
    style_values::keyword,
    tree_build::builder::Builder,
};
use crate::style::ComputedStyle;
use dui_core::source_model as sm;
use sm::StyleProperty as P;
use taffy::{
    AbsoluteAxis, AvailableSpace, NodeId,
    prelude::{BoxSizing, Dimension, LengthPercentageAuto, Size},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Intrinsic {
    MinContent,
    MaxContent,
    Fit,
}

/// The limits of one box that depend on its content.
#[derive(Clone, Copy, Debug)]
pub(super) struct IntrinsicLimits {
    node: NodeId,
    min_width: Option<Intrinsic>,
    max_width: Option<Intrinsic>,
    min_height: Option<Intrinsic>,
    max_height: Option<Intrinsic>,
}

impl IntrinsicLimits {
    pub(super) fn of(node: NodeId, style: &ComputedStyle) -> Option<Self> {
        let limit = |property| match keyword(&style.values, property)? {
            "min-content" => Some(Intrinsic::MinContent),
            "max-content" => Some(Intrinsic::MaxContent),
            "fit" => Some(Intrinsic::Fit),
            _ => None,
        };
        let limits = Self {
            node,
            min_width: limit(P::MinWidth),
            max_width: limit(P::MaxWidth),
            min_height: limit(P::MinHeight),
            max_height: limit(P::MaxHeight),
        };
        (limits.inline() || limits.block()).then_some(limits)
    }

    pub(super) fn node(&self) -> NodeId {
        self.node
    }

    /// The least and the most size of an axis, where the content gives it.
    pub(super) fn along(&self, axis: AbsoluteAxis) -> [Option<Intrinsic>; 2] {
        match axis {
            AbsoluteAxis::Horizontal => [self.min_width, self.max_width],
            AbsoluteAxis::Vertical => [self.min_height, self.max_height],
        }
    }

    fn inline(&self) -> bool {
        self.min_width.is_some() || self.max_width.is_some()
    }

    fn block(&self) -> bool {
        self.min_height.is_some() || self.max_height.is_some()
    }
}

/// Measures the limits of each box, inner boxes first, and lays the tree out with them.
pub(super) fn resolve(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let limits = builder.intrinsic_limits.clone();
    if limits.is_empty() {
        return Ok(());
    }
    // Room first: measuring a box replaces the layout of everything inside it.
    let mut inline = Vec::new();
    for limit in limits.iter().filter(|limit| limit.inline()) {
        let layout = builder.tree.layout(limit.node)?;
        let margins = layout.margin.left + layout.margin.right;
        let room = match builder.tree.parent(limit.node) {
            Some(parent) => layout_content_width(builder.tree.layout(parent)?) as f32 - margins,
            None => f32::INFINITY,
        };
        inline.push((*limit, room.max(0.0)));
    }
    for (limit, room) in inline {
        limit_width(builder, limit, room)?;
    }
    builder.compute_layout(root, available)?;
    // In the block axis all three are the automatic height at the used width.
    let mut block = Vec::new();
    for limit in limits.iter().filter(|limit| limit.block()) {
        block.push((*limit, builder.tree.layout(limit.node)?.size.width));
    }
    if block.is_empty() {
        return Ok(());
    }
    for (limit, width) in block {
        limit_height(builder, limit, width)?;
    }
    builder.compute_layout(root, available)
}

/// Sets the width limits of a box that depend on its content, with `room` for the box.
fn limit_width(
    builder: &mut Builder<'_>,
    limit: IntrinsicLimits,
    room: f32,
) -> Result<(), LayoutError> {
    let style = builder.tree.style(limit.node)?.clone();
    let mut probe = style.clone();
    probe.size.width = Dimension::auto();
    // The size of the content itself: the other limit does not hold it back.
    probe.min_size.width = LengthPercentageAuto::auto();
    probe.max_size.width = LengthPercentageAuto::auto();
    builder.tree.set_style(limit.node, probe)?;
    let mut width = |space| -> Result<f32, LayoutError> {
        compute_tree_layout(
            &mut builder.tree,
            limit.node,
            Size {
                width: space,
                height: AvailableSpace::MaxContent,
            },
            builder.measurer,
        )?;
        let layout = builder.tree.layout(limit.node)?;
        Ok(match style.box_sizing {
            BoxSizing::BorderBox => layout.size.width,
            BoxSizing::ContentBox => layout_content_width(layout) as f32,
        })
    };
    let smallest = width(AvailableSpace::MinContent)?;
    let largest = width(AvailableSpace::MaxContent)?.max(smallest);
    let layout = builder.tree.layout(limit.node)?;
    let insets = match style.box_sizing {
        BoxSizing::BorderBox => 0.0,
        BoxSizing::ContentBox => layout.size.width - layout_content_width(layout) as f32,
    };
    let size = |kind| {
        LengthPercentageAuto::length(match kind {
            Intrinsic::MinContent => smallest,
            Intrinsic::MaxContent => largest,
            Intrinsic::Fit => largest.min((room - insets).max(smallest)),
        })
    };
    let mut used = style;
    if let Some(kind) = limit.min_width {
        used.min_size.width = size(kind);
    }
    if let Some(kind) = limit.max_width {
        used.max_size.width = size(kind);
    }
    builder.tree.set_style(limit.node, used)?;
    if let Some(record) = builder
        .records
        .iter_mut()
        .find(|record| record.taffy == limit.node)
    {
        record
            .unresolved
            .retain(|entry| entry != crate::style::FIT_MINIMUM);
    }
    Ok(())
}

/// Sets the height limits of a box that depend on its content at the used `width`.
fn limit_height(
    builder: &mut Builder<'_>,
    limit: IntrinsicLimits,
    width: f32,
) -> Result<(), LayoutError> {
    let style = builder.tree.style(limit.node)?.clone();
    let mut probe = style.clone();
    probe.box_sizing = BoxSizing::BorderBox;
    probe.size = Size {
        width: Dimension::length(width),
        height: Dimension::auto(),
    };
    probe.min_size = Size::auto();
    probe.max_size = Size::auto();
    builder.tree.set_style(limit.node, probe)?;
    compute_tree_layout(
        &mut builder.tree,
        limit.node,
        Size {
            width: AvailableSpace::Definite(width),
            height: AvailableSpace::MaxContent,
        },
        builder.measurer,
    )?;
    let layout = builder.tree.layout(limit.node)?;
    let height = LengthPercentageAuto::length(match style.box_sizing {
        BoxSizing::BorderBox => layout.size.height,
        BoxSizing::ContentBox => layout_content_height(layout) as f32,
    });
    let mut used = style;
    if limit.min_height.is_some() {
        used.min_size.height = height;
    }
    if limit.max_height.is_some() {
        used.max_size.height = height;
    }
    builder.tree.set_style(limit.node, used)?;
    Ok(())
}
