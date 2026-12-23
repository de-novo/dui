//! The second size of flex items with an aspect ratio.
//!
//! The solver takes the cross size from the main size that the item asks for. It should come
//! from the one that the item gets once it has grown or shrunk (Flexbox §9.4, CSS Sizing 4
//! §5.1), so such items are laid out again with it.

use super::{output::LayoutError, solver::compute_tree_layout, tree_build::builder::Builder};
use taffy::{
    AbsoluteAxis, AvailableSpace, NodeId,
    prelude::{AlignItems, BoxSizing, Dimension, Display, FlexDirection, Position, Size, Style},
};

struct Item {
    node: NodeId,
    main: AbsoluteAxis,
    used: f32,
    style: Style,
    cross: f32,
}

impl Item {
    /// The item with its cross size in place of the automatic one.
    fn resolved(&self) -> Style {
        let mut style = self.style.clone();
        let cross = Dimension::length(self.cross);
        match self.main {
            AbsoluteAxis::Horizontal => style.size.height = cross,
            AbsoluteAxis::Vertical => style.size.width = cross,
        }
        style
    }
}

pub(super) fn settle(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let mut items = Vec::new();
    for index in 0..builder.records.len() {
        let record = &builder.records[index];
        let (node, parent) = (record.taffy, record.parent);
        if let Some(parent) = parent
            && let Some(item) = uneven(builder, parent, node)?
        {
            items.push(item);
        }
    }
    if items.is_empty() {
        return Ok(());
    }
    for item in &items {
        builder.tree.set_style(item.node, item.resolved())?;
    }
    builder.compute_layout(root, available)?;
    for item in &items {
        let used = builder.tree.layout(item.node)?.size.get_abs(item.main);
        // Another main size means that the line was shared out anew: this cross size no
        // longer belongs to it, and the first layout stays.
        if !used.is_finite() || (used - item.used).abs() > 0.001 {
            for item in items {
                builder.tree.set_style(item.node, item.style)?;
            }
            return builder.compute_layout(root, available);
        }
    }
    Ok(())
}

/// An item whose cross size is not that of its used main size.
fn uneven(
    builder: &mut Builder<'_>,
    parent: NodeId,
    node: NodeId,
) -> Result<Option<Item>, LayoutError> {
    let style = builder.tree.style(node)?;
    let container = builder.tree.style(parent)?;
    let Some(ratio) = style.aspect_ratio else {
        return Ok(None);
    };
    let main = match container.flex_direction {
        FlexDirection::Row | FlexDirection::RowReverse => AbsoluteAxis::Horizontal,
        FlexDirection::Column | FlexDirection::ColumnReverse => AbsoluteAxis::Vertical,
    };
    if container.display != Display::Flex
        || matches!(style.position, Position::Absolute | Position::Fixed)
        || style.item_is_compressible_replaced
        || !follows_its_main_size(style, container, main)
    {
        return Ok(None);
    }
    let layout = *builder.tree.layout(node)?;
    let outside = |axis| match style.box_sizing {
        BoxSizing::BorderBox => 0.0,
        BoxSizing::ContentBox => {
            layout.padding.grid_axis_sum(axis) + layout.border.grid_axis_sum(axis)
        }
    };
    let used = layout.size.get_abs(main);
    let laid_out = layout.size.get_abs(main.other_axis()) - outside(main.other_axis());
    let inner = (used - outside(main)).max(0.0);
    let cross = match main {
        AbsoluteAxis::Horizontal => inner / ratio,
        AbsoluteAxis::Vertical => inner * ratio,
    };
    if !cross.is_finite() || (laid_out - cross).abs() <= 0.001 {
        return Ok(None);
    }
    let beside = outside(main.other_axis());
    let style = style.clone();
    let cross = cross.max(content_across(builder, node, &style, main, used)? - beside);
    Ok(((laid_out - cross).abs() > 0.001).then_some(Item {
        node,
        main,
        used,
        style,
        cross,
    }))
}

/// Whether the main size is given and the cross size is left to the ratio.
fn follows_its_main_size(style: &Style, container: &Style, main: AbsoluteAxis) -> bool {
    let margins = match main {
        AbsoluteAxis::Horizontal => [style.margin.top, style.margin.bottom],
        AbsoluteAxis::Vertical => [style.margin.left, style.margin.right],
    };
    let align = style.align_self.unwrap_or(container.align_items);
    let stretched = matches!(align, AlignItems::NORMAL | AlignItems::STRETCH)
        && margins.iter().all(|margin| !margin.is_auto());
    let given = !style.size.get_abs(main).is_auto() || !style.flex_basis.is_auto();
    given && !stretched && style.size.get_abs(main.other_axis()).is_auto()
}

/// The cross size that the content needs. A box that scrolls needs none (CSS Sizing 4 §5.1.1).
fn content_across(
    builder: &mut Builder<'_>,
    node: NodeId,
    style: &Style,
    main: AbsoluteAxis,
    used: f32,
) -> Result<f32, LayoutError> {
    if style.overflow.x.is_scroll_container() || style.overflow.y.is_scroll_container() {
        return Ok(0.0);
    }
    let mut probe = style.clone();
    probe.aspect_ratio = None;
    probe.box_sizing = BoxSizing::BorderBox;
    probe.min_size = Size::auto();
    probe.max_size = Size::auto();
    probe.size = Size::auto();
    let mut width = AvailableSpace::MinContent;
    if main == AbsoluteAxis::Horizontal {
        probe.size.width = Dimension::length(used);
        width = AvailableSpace::Definite(used);
    }
    builder.tree.set_style(node, probe)?;
    let available = Size {
        width,
        height: AvailableSpace::MaxContent,
    };
    compute_tree_layout(&mut builder.tree, node, available, builder.measurer)?;
    let size = builder.tree.layout(node)?.size;
    builder.tree.set_style(node, style.clone())?;
    Ok(size.get_abs(main.other_axis()))
}
