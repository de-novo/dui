//! Independent flex container policies. Omission leaves the solver's CSS behavior intact.
use super::{output::LayoutError, style_values::keyword, tree_build::builder::Builder};
use crate::style::ComputedStyle;
use dui_core::source_model::StyleProperty as P;
use taffy::{
    AbsoluteAxis, AvailableSpace, Direction, NodeId,
    prelude::{
        AlignItems, BoxSizing, Dimension, Display, FlexDirection, LengthPercentageAuto, Position,
        Size, Style,
    },
};

impl Builder<'_> {
    pub(super) fn flex_item_rules(
        &mut self,
        parent: &Style,
        style: &ComputedStyle,
        children: &[NodeId],
    ) {
        if parent.display != Display::Flex {
            return;
        }
        let row = matches!(
            parent.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        );
        let reverse = matches!(
            parent.flex_direction,
            FlexDirection::RowReverse | FlexDirection::ColumnReverse
        );
        let ratio = keyword(&style.values, P::FlexRatioPriority) == Some("main-size");
        let clamp = keyword(&style.values, P::FlexBasisClamping) == Some("before-sharing");
        let offsets = keyword(&style.values, P::RelativeOffsetAxis) == Some("flex-flow");
        if !ratio && !clamp && !offsets {
            return;
        }
        for &child in children {
            let original = self.tree.style(child).expect("built flex item");
            if matches!(original.position, Position::Absolute | Position::Fixed) {
                continue;
            }
            if clamp && (original.flex_grow > 0.0 || original.flex_shrink > 0.0) {
                let axis = if row {
                    AbsoluteAxis::Horizontal
                } else {
                    AbsoluteAxis::Vertical
                };
                let min = original.min_size.get_abs(axis);
                let max = original.max_size.get_abs(axis);
                if !max.is_auto() || (!min.is_auto() && min != LengthPercentageAuto::length(0.0)) {
                    self.bounded_bases.push((child, axis));
                }
            }
            let adjust_ratio = ratio && original.aspect_ratio.is_some();
            let adjust_offset = offsets
                && original.position == Position::Relative
                && ![
                    original.inset.left,
                    original.inset.top,
                    original.inset.right,
                    original.inset.bottom,
                ]
                .iter()
                .all(|side| side.is_auto());
            if !adjust_ratio && !adjust_offset {
                continue;
            }
            let mut item = original.clone();
            if adjust_ratio {
                prefer_main_size(parent, &mut item, row);
            }
            if adjust_offset {
                // A logical start wins over its opposite before reversal. Writing
                // direction already selected the physical edge when reading the box.
                let inset = &mut item.inset;
                if !inset.left.is_auto() && !inset.right.is_auto() {
                    if item.direction == Direction::Rtl {
                        inset.left = taffy::LengthPercentageAuto::auto();
                    } else {
                        inset.right = taffy::LengthPercentageAuto::auto();
                    }
                }
                if !inset.top.is_auto() {
                    inset.bottom = taffy::LengthPercentageAuto::auto();
                }
                if reverse && row {
                    std::mem::swap(&mut inset.left, &mut inset.right);
                } else if reverse {
                    std::mem::swap(&mut inset.top, &mut inset.bottom);
                }
            }
            if item != *original {
                self.tree
                    .set_style(child, item)
                    .expect("apply flex item rules");
            }
        }
    }
}

// Keep the ratio until the main size has finished growing or shrinking.
// An item with neither a main size nor a basis can still use the stretched
// cross size to establish its initial main size.
fn prefer_main_size(parent: &Style, item: &mut Style, row: bool) {
    let (main, cross) = if row {
        (item.size.width, &mut item.size.height)
    } else {
        (item.size.height, &mut item.size.width)
    };
    if main.is_auto() && item.flex_basis.is_auto() {
        return;
    }
    *cross = Dimension::auto();
    if matches!(
        item.align_self.unwrap_or(parent.align_items),
        AlignItems::NORMAL | AlignItems::STRETCH
    ) {
        item.align_self = Some(AlignItems::FLEX_START);
    }
}

impl Builder<'_> {
    /// Measure constrained bases without growth or shrinkage. This also gives
    /// the correct floor to an automatic or percentage basis. The normal solve
    /// then divides the room left over and applies the limits to the final sizes.
    pub(super) fn measure_bounded_bases(
        &mut self,
        root: NodeId,
        available: Size<AvailableSpace>,
    ) -> Result<(), LayoutError> {
        if self.bounded_bases.is_empty() {
            return Ok(());
        }
        let mut items = Vec::new();
        for (node, axis) in std::mem::take(&mut self.bounded_bases) {
            let mut probe = self.tree.style(node)?.clone();
            items.push((node, axis, probe.flex_grow, probe.flex_shrink));
            (probe.flex_grow, probe.flex_shrink) = (0.0, 0.0);
            self.tree.set_style(node, probe)?;
        }
        self.compute_layout(root, available)?;
        for (node, axis, grow, shrink) in items {
            let mut item = self.tree.style(node)?.clone();
            let layout = self.tree.layout(node)?;
            let mut size = layout.size.get_abs(axis);
            if item.box_sizing == BoxSizing::ContentBox {
                size -= (layout.border.sum_axes() + layout.padding.sum_axes()).get_abs(axis);
            }
            item.flex_basis = Dimension::length(size.max(0.0));
            (item.flex_grow, item.flex_shrink) = (grow, shrink);
            self.tree.set_style(node, item)?;
        }
        Ok(())
    }
}
