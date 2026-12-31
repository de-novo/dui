//! Proves that the column of a grid item does not depend on the contents of the item.

use super::{
    axis::ContainerAxis,
    sizing_proof::{atomic_parent_context_unproven, container_dimension_proven},
    stretched_items::open_beside_containment,
};
use crate::engine::tree_build::{
    builder::Builder,
    record::{Record, record_geometry_unproven},
};
use std::collections::BTreeMap;
use taffy::{
    prelude::{GridAutoFlow, GridPlacement, Line, Style},
    style::{
        AlignContentKeyword, AlignItemsKeyword, ExpandedLengthPercentage,
        ExpandedLengthPercentageAuto as Auto, GridTemplateComponent, TrackSizingFunction,
    },
};

/// Whether every column of the grid has a minimum of zero or a fixed size (`Some(true)`),
/// or some have an `auto` minimum (`Some(false)`). An item counts in an `auto` minimum only
/// with its minimum contribution, which is its own `min-width` when that is set (CSS Grid
/// §12.5). `None` stands for columns that ask their items for more than that.
///
/// A grid without a template has one implicit `auto` column. It grows with its contents,
/// but `justify-content: normal` stretches it to the width of the grid (§12.8).
pub(super) fn columns_beside_contents(grid: &Style) -> Option<bool> {
    if grid.grid_template_columns.is_empty() {
        let stretched = matches!(
            grid.justify_content.keyword(),
            AlignContentKeyword::Stretch | AlignContentKeyword::Normal
        );
        return (stretched && grid.grid_auto_columns.is_empty()).then_some(false);
    }
    let mut zero_minimum = true;
    for column in &grid.grid_template_columns {
        let GridTemplateComponent::Single(track) = column else {
            return None;
        };
        zero_minimum &= zero_minimum_track(track)?;
    }
    Some(zero_minimum)
}

/// Whether a column that is fixed or takes a share of the free space has no `auto` minimum.
fn zero_minimum_track(track: &TrackSizingFunction) -> Option<bool> {
    let (minimum, maximum) = (track.min_sizing_function(), track.max_sizing_function());
    let fixed = |value: taffy::style::CompactLength| {
        value.is_length_or_percentage() && !value.uses_percentage()
    };
    if !maximum.is_fr() && !fixed(maximum.into_raw()) {
        return None;
    }
    if minimum.is_auto() {
        return maximum.is_fr().then_some(false);
    }
    fixed(minimum.into_raw()).then_some(true)
}

/// Grid §§7.2, 8.5, 12.7: auto placement in row order cannot create implicit columns
/// beside those of the template, as no item asks for more columns than there are, and the item
/// fills its column.
///
/// Containment that is not laid out leaves the contents of an item in the width that it asks for.
/// Columns with a `zero_minimum` ask no item for that, so there it is no doubt about their width.
/// An `auto` minimum counts it, for the item itself and for the items beside it.
pub(super) fn stretched_grid_item(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    (item, style): (&Record, &Style),
    (parent, grid): (&Record, &Style),
    zero_minimum: bool,
) -> bool {
    let open = |record: &Record| {
        if zero_minimum {
            open_beside_containment(record, crate::property_affects_geometry)
        } else {
            record_geometry_unproven(record)
        }
    };
    grid.grid_auto_flow == GridAutoFlow::Row
        && grid.grid_template_areas.is_none()
        && matches!(grid.gap.width.expand(), ExpandedLengthPercentage::Length(_))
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
        && !open(item)
        && !atomic_parent_context_unproven(parent)
        && builder.tree.children(parent.taffy).is_ok_and(|children| {
            children.into_iter().all(|child| {
                indices
                    .get(&u64::from(child))
                    .is_some_and(|&i| !open(&builder.records[i]))
                    && builder.tree.style(child).is_ok_and(|s| {
                        stays_in_columns(&s.grid_column, grid.grid_template_columns.len())
                            && s.grid_row == Default::default()
                    })
            })
        })
}

/// Grid §§8.3, 8.5: whether an item leaves the grid with its `count` columns: it spans no more than
/// them wherever it is placed, or stands between two of their lines.
fn stays_in_columns(placement: &Line<GridPlacement<String>>, count: usize) -> bool {
    let count = i64::try_from(count).unwrap_or_default();
    let is_floating = |side: &GridPlacement<String>| match side {
        GridPlacement::Auto => true,
        GridPlacement::Span(span) => i64::from(*span) <= count,
        GridPlacement::Line(_) | GridPlacement::NamedLine(..) | GridPlacement::NamedSpan(..) => {
            false
        }
    };
    if let (GridPlacement::Line(start), GridPlacement::Line(end)) =
        (&placement.start, &placement.end)
    {
        // A negative line counts from the end of the explicit grid.
        let [start, end] = [start, end].map(|line| match i64::from(line.as_i16()) {
            line if line < 0 => count + 2 + line,
            line => line,
        });
        let lines = 1..=count + 1;
        return start != end && lines.contains(&start) && lines.contains(&end);
    }
    is_floating(&placement.start) && is_floating(&placement.end)
}
