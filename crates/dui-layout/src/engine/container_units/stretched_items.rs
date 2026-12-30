//! The items that a flex container makes as wide as the room it has for them, whatever is in them.

use super::sizing_proof::atomic_parent_context_unproven;
use crate::engine::{
    containment::INLINE_SIZE_UNSUPPORTED,
    tree_build::record::{Record, record_geometry_unproven},
};
use dui_core::source_model as sm;
use taffy::prelude::{FlexDirection, FlexWrap, Style};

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
        // Containment that is not laid out leaves the contents in the width that the item asks
        // for. A stretched item does not get that width.
        && !record.unresolved.iter().any(|entry| {
            use sm::StyleProperty as P;
            if INLINE_SIZE_UNSUPPORTED.contains(&entry.as_str()) {
                return false;
            }
            match crate::unresolved_entry_property(entry) {
                Some(P::Height | P::MinHeight | P::MaxHeight) if style.aspect_ratio.is_none() => false,
                property => property.is_none_or(crate::property_affects_geometry),
            }
        })
        && !record_geometry_unproven(parent)
        && !atomic_parent_context_unproven(parent)
        && parent.display.as_deref() == Some("flex")
        && flex.aspect_ratio.is_none()
}
