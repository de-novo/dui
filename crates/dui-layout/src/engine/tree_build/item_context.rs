//! The rules a flex or grid container puts on the sizes of its items.

use crate::engine::{element_style::replaced_element_tag, leaf_context::LeafContext};
use taffy::{
    NodeId, Overflow,
    prelude::{
        Dimension, Display, FlexDirection, FlexWrap, LengthPercentage, LengthPercentageAuto,
        Position, Style, TaffyTree,
    },
    style::ExpandedDimension,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::engine) enum ItemContext {
    Flow,
    FlexRow,
    FlexColumn,
    GridItem,
}

impl ItemContext {
    pub(in crate::engine) fn children_of(parent: &Style) -> Self {
        match (parent.display, parent.flex_direction) {
            (Display::Flex, FlexDirection::Row | FlexDirection::RowReverse) => Self::FlexRow,
            (Display::Flex, FlexDirection::Column | FlexDirection::ColumnReverse) => {
                Self::FlexColumn
            }
            (Display::Grid, _) => Self::GridItem,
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

    pub(in crate::engine) fn resolve_basis(self, item: &mut Style) {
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
        self.count_clipped_width(item);
        self.count_clipped_limits(item);
    }

    /// A row asked for the width of its contents counts the width of an item, whatever its
    /// basis (Flexbox §9.9.1), but the solver counts only the basis of an item whose overflow is
    /// hidden. Such an item becomes a clipped one, with what hiding adds to that: no automatic
    /// minimum, and a formatting context of its own.
    fn count_clipped_width(self, item: &mut Style) {
        let axes = [item.overflow.x, item.overflow.y];
        if self != Self::FlexRow
            || item.flex_basis.is_auto()
            || length(item.size.width).is_none()
            || !axes.contains(&Overflow::Hidden)
            || axes.contains(&Overflow::Scroll)
            || matches!(item.position, Position::Absolute | Position::Fixed)
        {
            return;
        }
        clip(item);
        if item.min_size.width.is_auto() {
            item.min_size.width = LengthPercentageAuto::length(0.0);
        }
    }

    /// A column asked for the height of its contents counts an item within its least and largest
    /// height (Flexbox §9.9.1), but the solver counts only the basis of an item whose overflow is
    /// hidden. A basis that is a length stays: the solver would count the contents of a clipped
    /// item where they are higher than it.
    fn count_clipped_limits(self, item: &mut Style) {
        let axes = [item.overflow.x, item.overflow.y];
        let least = Dimension::from(item.min_size.height);
        let unlimited =
            (least.is_auto() || length(least) == Some(0.0)) && item.max_size.height.is_auto();
        // The solver holds a clipped item to its largest height with the margins.
        let cut_with_margins = !item.max_size.height.is_auto()
            && [item.margin.top, item.margin.bottom]
                .iter()
                .any(|margin| *margin != LengthPercentageAuto::length(0.0));
        if self != Self::FlexColumn
            || unlimited
            || cut_with_margins
            || length(item.flex_basis).is_some()
            || !axes.contains(&Overflow::Hidden)
            || axes.contains(&Overflow::Scroll)
            || item.aspect_ratio.is_some()
            || matches!(item.position, Position::Absolute | Position::Fixed)
        {
            return;
        }
        clip(item);
        if item.min_size.height.is_auto() {
            item.min_size.height = LengthPercentageAuto::length(0.0);
        }
    }
}

/// Clips a box that hides its overflow, with the formatting context of its own that hiding adds.
/// Hiding also takes the automatic minimum away, which is left to the caller.
fn clip(item: &mut Style) {
    for axis in [&mut item.overflow.x, &mut item.overflow.y] {
        if *axis == Overflow::Hidden {
            *axis = Overflow::Clip;
        }
    }
    if item.display == Display::Block {
        item.display = Display::FlowRoot;
    }
}

/// CSS Sizing 4 §5.1.2: the ratio carries a limit over to the other axis only where that axis
/// has no size of its own. The solver always does, so a box with a width of its own and a
/// largest height would get narrower. A limit that nothing reaches stops that.
pub(in crate::engine) fn resolve_ratio_maximum(item: &mut Style, tag: &str) {
    if item.aspect_ratio.is_none() || replaced_element_tag(tag) {
        return;
    }
    let (size, most) = (&item.size, &mut item.max_size);
    if most.width.is_auto() && !most.height.is_auto() && !size.width.is_auto() {
        most.width = unlimited(size.width);
    } else if most.height.is_auto() && !most.width.is_auto() && !size.height.is_auto() {
        most.height = unlimited(size.height);
    }
}

/// The same for the least size: the solver would grow a small box of its own width to the
/// least height through the ratio. A larger automatic minimum ends at the width in any case
/// (Flexbox §4.5), so the width itself is that minimum.
pub(in crate::engine) fn resolve_ratio_minimum(item: &mut Style, tag: &str) {
    let Some(ratio) = item.aspect_ratio else {
        return;
    };
    if replaced_element_tag(tag) {
        return;
    }
    let scrolls = item.overflow.x.is_scroll_container() || item.overflow.y.is_scroll_container();
    let minimum = |size: Dimension, most: LengthPercentageAuto, least: Option<f32>| {
        let most = match (most.is_auto(), length(most.into())) {
            (true, _) => f32::INFINITY,
            (false, most) => most?,
        };
        let size = length(size)?.min(most);
        (least? >= size).then(|| LengthPercentageAuto::length(if scrolls { 0.0 } else { size }))
    };
    let least = item.min_size.map(|least| length(least.into()));
    if item.min_size.width.is_auto()
        && let Some(width) = minimum(
            item.size.width,
            item.max_size.width,
            least.height.map(|least| least * ratio),
        )
    {
        item.min_size.width = width;
    } else if item.min_size.height.is_auto()
        && let Some(height) = minimum(
            item.size.height,
            item.max_size.height,
            least.width.map(|least| least / ratio),
        )
    {
        item.min_size.height = height;
    }
}

pub(in crate::engine) fn length(size: Dimension) -> Option<f32> {
    match size.expand() {
        ExpandedDimension::Length(length) => Some(length),
        ExpandedDimension::Percent(_)
        | ExpandedDimension::Calc(_)
        | ExpandedDimension::Auto
        | ExpandedDimension::MinContent
        | ExpandedDimension::MaxContent
        | ExpandedDimension::FitContentPx(_)
        | ExpandedDimension::FitContentPercent(_)
        | ExpandedDimension::FitContentCalc(_)
        | ExpandedDimension::FitContent
        | ExpandedDimension::Stretch
        | ExpandedDimension::Content => None,
    }
}

/// A limit that a box of this size never reaches. As long as nothing says what a percentage is
/// of, the size counts as automatic, and then the ratio does carry the other limit over.
fn unlimited(size: Dimension) -> LengthPercentageAuto {
    const TIMES: f32 = 1.0e6;
    if matches!(size.expand(), ExpandedDimension::Percent(_)) {
        LengthPercentageAuto::percent(TIMES)
    } else {
        LengthPercentageAuto::length(f32::INFINITY)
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
            (ItemContext::FlexColumn, "flex", "div"),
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
