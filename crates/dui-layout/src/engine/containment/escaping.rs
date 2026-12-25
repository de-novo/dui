//! Positioned boxes in a box that is laid out apart, whose containing block is outside it.

use super::fixed_length;
use crate::engine::{leaf_context::LeafContext, output::LayoutError, tree_build::builder::Builder};
use taffy::{
    NodeId,
    prelude::{Dimension, Position, Rect, Style, TaffyTree},
};

/// Whether a box out of the flow has the same size and place in any containing block:
/// no inset ties it to one (CSS 2.1 §10.3.7 and §10.6.4 leave it at its static position), and
/// no size or edge is a share of one.
fn placed_without_containing_block(style: &Style) -> bool {
    use taffy::style::{ExpandedDimension, ExpandedLengthPercentageAuto, LengthPercentageAuto};

    let fixed = |value: Dimension| matches!(value.expand(), ExpandedDimension::Length(_));
    let edge_fixed = |edge: LengthPercentageAuto| {
        matches!(
            edge.expand(),
            ExpandedLengthPercentageAuto::Length(_) | ExpandedLengthPercentageAuto::Auto
        )
    };
    let edges = |rect: Rect<LengthPercentageAuto>| [rect.left, rect.right, rect.top, rect.bottom];
    let padding = style.padding;
    matches!(style.position, Position::Absolute | Position::Fixed)
        && edges(style.inset).into_iter().all(|inset| inset.is_auto())
        && fixed(style.size.width)
        && fixed(style.size.height)
        && [
            style.min_size.width,
            style.min_size.height,
            style.max_size.width,
            style.max_size.height,
        ]
        .into_iter()
        .all(edge_fixed)
        && edges(style.margin).into_iter().all(edge_fixed)
        && [padding.left, padding.right, padding.top, padding.bottom]
            .into_iter()
            .all(|edge| fixed_length(edge).is_some())
}

/// Whether a fixed box counts from the edges of the viewport on both axes, so that its place in
/// the tree says nothing about it.
fn placed_in_viewport(style: &Style) -> bool {
    let Rect {
        left,
        right,
        top,
        bottom,
    } = style.inset;
    style.position == Position::Fixed
        && !(left.is_auto() && right.is_auto())
        && !(top.is_auto() && bottom.is_auto())
}

/// Whether a layout of its own can hold the contents of a box. A box whose containing block is
/// outside keeps it only when it does not depend on it or can be laid out in the viewport.
pub(super) fn independent(
    tree: &TaffyTree<LeafContext>,
    node: NodeId,
    positioned: bool,
) -> Result<bool, LayoutError> {
    for child in tree.children(node)? {
        let style = tree.style(child)?;
        let position = style.position;
        let outside =
            position == Position::Fixed || (position == Position::Absolute && !positioned);
        if placed_in_viewport(style) {
            continue;
        }
        if (outside && !placed_without_containing_block(style))
            || !independent(tree, child, positioned || position.is_positioned())?
        {
            return Ok(false);
        }
    }
    Ok(true)
}

impl Builder<'_> {
    /// Lays the fixed boxes in `outer` that count from the viewport out in the root, which stands
    /// for it. Their boxes stay children of the boxes they are written in.
    pub(super) fn lift_viewport_boxes(
        &mut self,
        outer: NodeId,
        root: NodeId,
    ) -> Result<(), LayoutError> {
        let mut open = vec![outer];
        while let Some(parent) = open.pop() {
            for child in self.tree.children(parent)? {
                if placed_in_viewport(self.tree.style(child)?) {
                    self.tree.remove_child(parent, child)?;
                    self.tree.add_child(root, child)?;
                } else {
                    open.push(child);
                }
            }
        }
        Ok(())
    }

    /// Notes that places in the contents of `outer` count from it.
    pub(super) fn mark_apart(&mut self, outer: NodeId) {
        if let Some(record) = self.records.iter_mut().find(|one| one.taffy == outer) {
            record.contents_apart = true;
        }
    }
}
