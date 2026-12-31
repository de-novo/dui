//! The items that a flex container makes as wide as the room it has for them, whatever is in them.

use super::sizing_proof::atomic_parent_context_unproven;
use crate::engine::{containment::INLINE_SIZE_UNSUPPORTED, tree_build::record::Record};
use dui_core::source_model as sm;
use taffy::prelude::{FlexDirection, FlexWrap, Position, Style};

/// Flexbox §§4.5, 9.4: a single line takes the definite cross size of its
/// container. Stretch fills that line minus fixed margins, clamped by the
/// item's limits. The content-based automatic minimum applies only on the
/// main axis. Never use the measured line itself to prove its input.
pub(super) fn column_item_stretches_inline(
    record: &Record,
    style: &Style,
    parent: &Record,
    flex: &Style,
) -> bool {
    use taffy::style::{AlignItemsKeyword, ExpandedLengthPercentageAuto as Auto};
    matches!(
        flex.flex_direction,
        FlexDirection::Column | FlexDirection::ColumnReverse
    ) && flex.flex_wrap == FlexWrap::NoWrap
        && matches!(
            style.align_self.unwrap_or(flex.align_items).keyword(),
            AlignItemsKeyword::Stretch | AlignItemsKeyword::Normal
        )
        && [style.margin.left, style.margin.right]
            .into_iter()
            .all(|v| matches!(v.expand(), Auto::Length(_)))
        && [style.min_size.width, style.max_size.width]
            .into_iter()
            .all(|v| matches!(v.expand(), Auto::Auto | Auto::Length(_)))
        // With no ratio or inline gutter feedback, the item's block limits
        // cannot change the single line's definite cross size (Flexbox §9.4).
        // The caller has already rejected inline scrollbar risk.
        && !open_beside_containment(record, |property| match property {
            sm::StyleProperty::Height
            | sm::StyleProperty::MinHeight
            | sm::StyleProperty::MaxHeight => style.aspect_ratio.is_some(),
            property => crate::property_affects_geometry(property),
        })
        // The caller proves the width of the parent on its own.
        && !open_beside_containment(parent, crate::property_affects_geometry)
        && !atomic_parent_context_unproven(parent)
        && parent.display.as_deref() == Some("flex")
        && flex.aspect_ratio.is_none()
}

/// The same across a row: a single line is as high as its definite container (Flexbox §9.4), and
/// a stretched item fills it. The caller proves the height of the row and the item's limits.
pub(super) fn row_item_stretches_block(style: &Style, parent: &Record, flex: &Style) -> bool {
    use taffy::style::{AlignItemsKeyword, ExpandedLengthPercentageAuto as Auto};
    parent.display.as_deref() == Some("flex")
        && !atomic_parent_context_unproven(parent)
        && matches!(
            flex.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        )
        && flex.flex_wrap == FlexWrap::NoWrap
        && matches!(
            style.align_self.unwrap_or(flex.align_items).keyword(),
            AlignItemsKeyword::Stretch | AlignItemsKeyword::Normal
        )
        && [style.margin.top, style.margin.bottom]
            .into_iter()
            .all(|margin| matches!(margin.expand(), Auto::Length(_)))
        && style.position != Position::Absolute
        && style.aspect_ratio.is_none()
}

/// Whether something besides containment leaves the geometry of a box open. Containment that is
/// not laid out leaves the contents in the width that the box asks for. A stretched item does
/// not get that width, and neither does its column where the width of the column is proven.
pub(super) fn open_beside_containment(
    record: &Record,
    counts: impl Fn(sm::StyleProperty) -> bool,
) -> bool {
    record
        .unresolved
        .iter()
        .filter(|entry| !INLINE_SIZE_UNSUPPORTED.contains(&entry.as_str()))
        .any(|entry| crate::unresolved_entry_property(entry).is_none_or(&counts))
}
