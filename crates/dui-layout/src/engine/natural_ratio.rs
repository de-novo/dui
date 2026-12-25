//! The natural aspect ratio of a replaced box (CSS Sizing 4 §5.1). The ratio sizes an axis
//! only when that axis is automatic; a box whose width and height are both given lengths
//! ignores it.

use taffy::{prelude::*, style::ExpandedDimension};

/// Gives the leaf `style` the ratio `width / height` of its natural size unless it already
/// has one or both of its sides are given. The layout library would otherwise raise a given
/// height to the width over the ratio, and carry the largest width over to the height.
///
/// A share is given only for a box outside the flow: its containing block always has a size
/// by then (CSS 2.2 §10.1 and §10.5), while a share of an automatic height is automatic.
pub(super) fn apply(style: &mut Style, (width, height): (f64, f64)) {
    let placed = matches!(style.position, Position::Absolute | Position::Fixed);
    let given = |side: Dimension| {
        side.into_option().is_some()
            || placed && matches!(side.expand(), ExpandedDimension::Percent(_))
    };
    if style.aspect_ratio.is_some()
        || width <= 0.0
        || height <= 0.0
        || (given(style.size.width) && given(style.size.height))
    {
        return;
    }
    style.aspect_ratio = Some((width / height) as f32);
}

/// A box that has a ratio and no size takes the width of its room (CSS 2.2 §10.3.2), less its
/// margins, unless one of its sides is given. Says whether it does.
pub(super) fn fill_room(style: &mut Style) -> bool {
    let fills = style.size.width.is_auto() && style.size.height.is_auto();
    if fills {
        style.size.width = Dimension::stretch();
        // It has no size of its own that could be aligned in the area of a grid.
        style.justify_self = Some(AlignSelf::STRETCH);
    }
    fills
}

/// Whether `item`, which would fill its room, gets its width from the height of the row
/// instead: a stretched item of a row with one line and a given height has a given height
/// (CSS Flexbox 1 §9.8).
pub(super) fn follows_row_height(row: &Style, item: &Style) -> bool {
    let across = item.align_self.unwrap_or(row.align_items);
    row.display == Display::Flex
        && matches!(
            row.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        )
        && row.flex_wrap == FlexWrap::NoWrap
        && row.size.height.into_option().is_some()
        && !matches!(item.position, Position::Absolute | Position::Fixed)
        && across.is_stretch_or_normal()
        && !item.margin.top.is_auto()
        && !item.margin.bottom.is_auto()
}
