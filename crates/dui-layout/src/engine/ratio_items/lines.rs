//! Stretching in one of several lines, whose sizes only the solver has.
//!
//! The solver stretches an item with an automatic cross size, and in that size it counts the
//! content. An item that scrolls, or has a least size of its own, is smaller than its content.
//! So the solver first lays the lines out with empty boxes in the place of such items, and then
//! gets the sizes that these have been stretched to.

use super::item::{Item, set};
use crate::engine::{output::LayoutError, tree_build::builder::Builder};
use taffy::{
    AbsoluteAxis, AvailableSpace, Direction, FlexWrap, NodeId,
    prelude::{Dimension, LengthPercentageAuto, Size, Style},
};

/// The size of an item in its line, and how much of it the line has added.
pub(super) struct Stretched<'a> {
    item: &'a Item,
    cross: f32,
    added: f32,
}

/// Lays the lines out with an empty box for each item, and tells which items they stretch.
pub(super) fn measure<'a>(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
    items: &'a [Item],
) -> Result<Vec<Stretched<'a>>, LayoutError> {
    const EQUAL: f32 = 0.001;
    let mut empty = Vec::new();
    for item in items.iter().filter(|item| item.hides_its_content()) {
        let across = item.main.other_axis();
        let cross = builder.tree.layout(item.node)?.size.get_abs(across);
        let mut style = builder.tree.style(item.node)?.clone();
        set(&mut style.size, across, Dimension::auto());
        let least = LengthPercentageAuto::length(cross);
        set(&mut style.min_size, across, least);
        if item.across_words.most.is_some() {
            // Such a limit is the size that the item has by the ratio.
            set(&mut style.max_size, across, least);
        }
        let children = builder.tree.children(item.line)?;
        let Some(index) = children.iter().position(|child| *child == item.node) else {
            continue;
        };
        let stand_in = builder.tree.new_leaf(style)?;
        (builder.tree).replace_child_at_index(item.line, index, stand_in)?;
        empty.push((item, index, stand_in, cross));
    }
    if empty.is_empty() {
        return Ok(Vec::new());
    }
    builder.compute_layout(root, available)?;
    let mut stretched = Vec::new();
    for (item, index, stand_in, own) in empty {
        let across = item.main.other_axis();
        let cross = builder.tree.layout(stand_in)?.size.get_abs(across);
        (builder.tree).replace_child_at_index(item.line, index, item.node)?;
        builder.tree.remove(stand_in)?;
        let added = cross - own;
        if added > EQUAL {
            stretched.push(Stretched { item, cross, added });
        }
    }
    Ok(stretched)
}

impl Stretched<'_> {
    /// Gives the item its size. Its margin takes back what the line has added, or the line
    /// would be shared out with the larger item.
    pub(super) fn apply(&self, builder: &mut Builder<'_>) -> Result<(), LayoutError> {
        let across = self.item.main.other_axis();
        let mut style = builder.tree.style(self.item.node)?.clone();
        set(&mut style.size, across, Dimension::length(self.cross));
        let used = builder.tree.layout(self.item.node)?.margin;
        let (margin, used) = match end_of_line(builder.tree.style(self.item.line)?, across) {
            Side::Left => (&mut style.margin.left, used.left),
            Side::Right => (&mut style.margin.right, used.right),
            Side::Top => (&mut style.margin.top, used.top),
            Side::Bottom => (&mut style.margin.bottom, used.bottom),
        };
        *margin = LengthPercentageAuto::length(used - self.added);
        builder.tree.set_style(self.item.node, style)?;
        Ok(())
    }
}

enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// The side at which the lines of a container end.
fn end_of_line(container: &Style, across: AbsoluteAxis) -> Side {
    let reversed = matches!(
        container.flex_wrap,
        FlexWrap::WrapReverse | FlexWrap::BalanceReverse
    );
    match across {
        AbsoluteAxis::Vertical if reversed => Side::Top,
        AbsoluteAxis::Vertical => Side::Bottom,
        AbsoluteAxis::Horizontal if reversed == (container.direction == Direction::Rtl) => {
            Side::Right
        }
        AbsoluteAxis::Horizontal => Side::Left,
    }
}
