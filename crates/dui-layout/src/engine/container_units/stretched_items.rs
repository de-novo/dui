//! The items that a flex container or a grid makes as wide as the room it has for them, whatever is
//! in them.

use super::{
    axis::ContainerAxis,
    sizing_proof::{atomic_parent_context_unproven, container_dimension_proven},
};
use crate::engine::tree_build::{
    builder::Builder,
    record::{Record, record_geometry_unproven},
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::prelude::{FlexDirection, FlexWrap, GridAutoFlow, Style};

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
        && !record.unresolved.iter().any(|entry| {
            use sm::StyleProperty as P;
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

/// Grid §§7.2, 8.5, 12.7: auto placement in row order cannot create
/// implicit columns here. With a definite grid width, fixed gaps and zero
/// track minima, no item's intrinsic contribution can change its area.
pub(super) fn stretched_fractional_grid_item(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    item: &Record,
    style: &Style,
    parent: &Record,
    grid: &Style,
) -> bool {
    use taffy::style::{AlignItemsKeyword, ExpandedLengthPercentageAuto as Auto};
    grid.grid_auto_flow == GridAutoFlow::Row
        && grid.grid_template_areas.is_none()
        && !grid.grid_template_columns.is_empty()
        && grid
            .grid_template_columns
            .iter()
            .all(|track| *track == taffy::style_helpers::flex(1.))
        && matches!(
            grid.gap.width.expand(),
            taffy::style::ExpandedLengthPercentage::Length(_)
        )
        && matches!(
            style.justify_self.unwrap_or(grid.justify_items).keyword(),
            AlignItemsKeyword::Stretch | AlignItemsKeyword::Normal
        )
        && [style.margin.left, style.margin.right]
            .into_iter()
            .all(|v| matches!(v.expand(), Auto::Length(_)))
        && container_dimension_proven(item, ContainerAxis::Inline)
        && container_dimension_proven(parent, ContainerAxis::Inline)
        && !record_geometry_unproven(parent)
        && !record_geometry_unproven(item)
        && !atomic_parent_context_unproven(parent)
        && builder.tree.children(parent.taffy).is_ok_and(|children| {
            children.into_iter().all(|child| {
                indices
                    .get(&u64::from(child))
                    .is_some_and(|&i| !record_geometry_unproven(&builder.records[i]))
                    && builder.tree.style(child).is_ok_and(|s| {
                        s.grid_column == Default::default() && s.grid_row == Default::default()
                    })
            })
        })
}
