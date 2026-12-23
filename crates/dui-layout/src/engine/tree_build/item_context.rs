//! The rules a flex or grid container puts on the sizes of its items.

use crate::engine::{element_style::replaced_element_tag, leaf_context::LeafContext};
use taffy::{
    NodeId, Overflow,
    prelude::{
        Dimension, Display, FlexDirection, FlexWrap, LengthPercentage, LengthPercentageAuto,
        Position, Style, TaffyTree,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::engine) enum ItemContext {
    Flow,
    FlexRow,
    OtherItem,
}

impl ItemContext {
    pub(in crate::engine) fn children_of(parent: &Style) -> Self {
        match (parent.display, parent.flex_direction) {
            (Display::Flex, FlexDirection::Row | FlexDirection::RowReverse) => Self::FlexRow,
            (Display::Flex | Display::Grid, _) => Self::OtherItem,
            (Display::Block | Display::FlowRoot | Display::None, _) => Self::Flow,
        }
    }

    // In normal block flow the automatic minimum inline size is zero.
    // Otherwise a solver can transfer min-height through the preferred ratio
    // and widen an explicitly sized block. Keep the ratio for auto heights.
    pub(in crate::engine) fn resolve_block_minimum(
        self,
        item: &mut Style,
        display: &str,
        tag: &str,
    ) {
        if self == Self::Flow
            && matches!(display, "block" | "flow-root" | "flex" | "grid")
            && item.aspect_ratio.is_some()
            && !item.size.width.is_auto()
            && item.min_size.width.is_auto()
            && !item.min_size.height.is_auto()
            && !matches!(item.position, Position::Absolute | Position::Fixed)
            && !item.item_is_compressible_replaced
            && !item.item_is_table
            && !replaced_element_tag(tag)
        {
            item.min_size.width = LengthPercentageAuto::length(0.0);
        }
    }

    pub(in crate::engine) fn resolve_row_basis(self, item: &mut Style) {
        // During intrinsic sizing, an indefinite row makes a percentage basis
        // fall back to content. For an explicit zero width the preferred
        // contribution is already zero, as is the basis once the row is sized.
        // Keep percentage widths indefinite and let min/max and padding apply.
        if self == Self::FlexRow
            && item.size.width == Dimension::length(0.0)
            && item.flex_basis == Dimension::percent(0.0)
            && !matches!(item.position, Position::Absolute | Position::Fixed)
            && !item.item_is_compressible_replaced
            && item.aspect_ratio.is_none()
        {
            item.flex_basis = Dimension::length(0.0);
        }
    }
}

/// CSS Sizing 4 §5.1.2: the ratio carries a limit over to the other axis only where that axis
/// has no size of its own. The solver always does, so a placed box with a width of its own and
/// a largest height would get narrower. Its own size as the limit changes nothing else. In the
/// flow the solver gives a box without children the height of its ratio in any case.
pub(in crate::engine) fn resolve_ratio_maximum(item: &mut Style, tag: &str) {
    if !matches!(item.position, Position::Absolute | Position::Fixed)
        || item.aspect_ratio.is_none()
        || replaced_element_tag(tag)
    {
        return;
    }
    let (size, most) = (&item.size, &mut item.max_size);
    if most.width.is_auto() && !most.height.is_auto() {
        most.width = own_limit(size.width);
    } else if most.height.is_auto() && !most.width.is_auto() {
        most.height = own_limit(size.height);
    }
}

/// A length, percentage or calculation as a limit. The other sizes follow from the content or
/// the ratio, and a limit that is carried over acts on them.
fn own_limit(size: Dimension) -> LengthPercentageAuto {
    use taffy::style::ExpandedDimension as D;
    match size.expand() {
        D::Length(length) => LengthPercentageAuto::length(length),
        D::Percent(fraction) => LengthPercentageAuto::percent(fraction),
        D::Calc(handle) => LengthPercentageAuto::calc(handle),
        D::Auto
        | D::MinContent
        | D::MaxContent
        | D::FitContentPx(_)
        | D::FitContentPercent(_)
        | D::FitContentCalc(_)
        | D::FitContent
        | D::Stretch
        | D::Content => LengthPercentageAuto::auto(),
    }
}

// Flexbox §4.5. A non-scrolling block with a definite preferred height
// cannot shrink below that height when an in-flow child alone fills it.
// Only resolve the case where the content minimum reaches the specified
// cap, so no intrinsic measurement or estimate of sibling text is needed.
pub(in crate::engine) fn capped_column_minimum(
    tree: &TaffyTree<LeafContext>,
    parent: &Style,
    id: NodeId,
) -> Option<f32> {
    use taffy::style::ExpandedDimension;
    if parent.display != Display::Flex
        || parent.flex_direction != FlexDirection::Column
        || parent.flex_wrap != FlexWrap::NoWrap
        || !parent.min_size.height.is_auto()
        || !parent.max_size.height.is_auto()
        || parent.overflow.x.is_scroll_container()
        || parent.overflow.y.is_scroll_container()
        || parent.aspect_ratio.is_some()
    {
        return None;
    }
    let ExpandedDimension::Length(height) = parent.size.height.expand() else {
        return None;
    };
    let item = tree.style(id).ok()?;
    if !height.is_finite()
        || height <= 0.
        || !matches!(item.display, Display::Block | Display::FlowRoot)
        || matches!(item.position, Position::Absolute | Position::Fixed)
        || item.size.height != Dimension::percent(1.)
        || !item.min_size.height.is_auto()
        || !item.max_size.height.is_auto()
        || item.aspect_ratio.is_some()
        || item.item_is_compressible_replaced
        || item.item_is_table
        || item.overflow.x != Overflow::Visible
        || item.overflow.y != Overflow::Visible
        || !item.flex_basis.is_auto()
        || item.flex_grow != 0.
    {
        return None;
    }
    for style in [parent, item] {
        if [
            style.padding.top,
            style.padding.bottom,
            style.border.top,
            style.border.bottom,
        ]
        .iter()
        .any(|v| *v != LengthPercentage::length(0.))
        {
            return None;
        }
    }
    let mut fills = false;
    for child in tree.children(id).ok()? {
        let block = tree.style(child).ok()?;
        if block.display == Display::None
            || matches!(block.position, Position::Absolute | Position::Fixed)
        {
            continue;
        }
        if !matches!(block.display, Display::Block | Display::FlowRoot)
            || block.margin.top != LengthPercentageAuto::length(0.)
            || block.margin.bottom != LengthPercentageAuto::length(0.)
        {
            return None;
        }
        if matches!(block.size.height.expand(),ExpandedDimension::Length(h) if h.is_finite() && h>=height)
            && block.max_size.height.is_auto()
        {
            fills = true;
        }
    }
    fills.then_some(height)
}

#[cfg(test)]
mod tests {
    use super::ItemContext;
    use taffy::prelude::{Dimension, LengthPercentageAuto, Position, Style};

    #[test]
    fn block_ratio_minimum_keeps_other_sizing_contexts_intact() {
        let mut item = Style {
            aspect_ratio: Some(2.0),
            ..Style::default()
        };
        item.size.width = Dimension::percent(1.0);
        item.min_size.height = LengthPercentageAuto::length(90.0);
        for (context, display, tag) in [
            (ItemContext::FlexRow, "block", "div"),
            (ItemContext::OtherItem, "flex", "div"),
            (ItemContext::Flow, "block", "svg"),
            (ItemContext::Flow, "grid", "img"),
            (ItemContext::Flow, "inline-block", "div"),
        ] {
            let mut test = item.clone();
            context.resolve_block_minimum(&mut test, display, tag);
            assert!(test.min_size.width.is_auto());
        }
        for position in [Position::Absolute, Position::Fixed] {
            let mut test = item.clone();
            test.position = position;
            ItemContext::Flow.resolve_block_minimum(&mut test, "block", "div");
            assert!(test.min_size.width.is_auto());
        }
        item.size.width = Dimension::auto();
        ItemContext::Flow.resolve_block_minimum(&mut item, "block", "div");
        assert!(item.min_size.width.is_auto());
    }
}
