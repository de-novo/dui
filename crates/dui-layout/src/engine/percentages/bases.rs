//! The proven sizes that percentages of a box refer to.

use crate::engine::{
    content_box::{layout_content_height, layout_content_width},
    fixed,
    output::{LayoutError, Size2},
    root_sizing::RootPercentageBases,
    tree_build::{builder::Builder, record::Record},
};
use dui_core::source_model as sm;
use taffy::prelude::{
    AlignItems, BoxSizing, Display, FlexDirection, FlexWrap, LengthPercentageAuto, Style,
};

pub(in crate::engine) fn absolute_containing_block_index(
    records: &[Record],
    index: usize,
) -> Option<usize> {
    let mut parent = records[index].parent;
    while let Some(taffy) = parent {
        let parent_index = records.iter().position(|record| record.taffy == taffy)?;
        let candidate = &records[parent_index];
        if candidate.contains.absolute {
            return Some(parent_index);
        }
        parent = candidate.parent;
    }
    None
}

fn dimension_resolution_is_proven(record: &Record, horizontal: bool) -> bool {
    let prefixes: &[&str] = if horizontal {
        &["width:", "minWidth:", "maxWidth:"]
    } else {
        &["height:", "minHeight:", "maxHeight:"]
    };
    !record
        .unresolved
        .iter()
        .any(|entry| prefixes.iter().any(|prefix| entry.starts_with(prefix)))
}

// CSS Sizing 3 §3.3. A definite height supplies the content-box basis.
// Use only independent lengths: an earlier layout of an auto-sized ancestor
// may already depend on the child whose percentage we are trying to resolve.
pub(in crate::engine) fn independent_content_height(parent: &Record, style: &Style) -> Option<f64> {
    use taffy::style::{ExpandedLengthPercentage, ExpandedLengthPercentageAuto};
    if !matches!(
        parent.display.as_deref(),
        Some("block" | "inline-block" | "flex" | "inline-flex" | "flow-root")
    ) || parent.height_auto != Some(false)
        || parent.percentage_height_basis
        || parent.column_count.is_some()
        || parent.column_width.is_some()
        || parent.unresolved.iter().any(|entry| {
            crate::unresolved_entry_property(entry).is_none_or(crate::property_affects_geometry)
        })
    {
        return None;
    }
    let limit = |v: LengthPercentageAuto, default| match v.expand() {
        ExpandedLengthPercentageAuto::Auto => Some(default),
        ExpandedLengthPercentageAuto::Length(px) if px.is_finite() => Some(px),
        _ => None,
    };
    let mut height = style.size.height.into_option()?;
    if !height.is_finite() {
        return None;
    }
    height = height
        .min(limit(style.max_size.height, f32::INFINITY)?)
        .max(limit(style.min_size.height, 0.0)?);
    if style.box_sizing == BoxSizing::BorderBox {
        for edge in [
            style.padding.top,
            style.padding.bottom,
            style.border.top,
            style.border.bottom,
        ] {
            let ExpandedLengthPercentage::Length(px) = edge.expand() else {
                return None;
            };
            if !px.is_finite() || px < 0.0 {
                return None;
            }
            height -= px;
        }
    }
    Some(f64::from(height.max(0.0)))
}

#[derive(Clone, Copy)]
pub(super) enum PercentageBasisAxis {
    Width,
    Height,
}

fn flex_or_grid_display(display: Option<&str>) -> bool {
    matches!(
        display,
        Some("flex" | "inline-flex" | "grid" | "inline-grid")
    )
}

pub(in crate::engine) fn record_is_flex_or_grid_item(records: &[Record], index: usize) -> bool {
    let Some(parent) = records[index].parent else {
        return false;
    };
    records
        .iter()
        .find(|record| record.taffy == parent)
        .is_some_and(|parent| flex_or_grid_display(parent.display.as_deref()))
}

/// Whether the width of a flex item is settled without its contents: it is the cross size of
/// a column that does not wrap, either a length of its own or the width of the column it
/// stretches to (CSS Flexbox 1 §9.8). The width along a row is negotiated and is not.
fn is_settled_across_column(
    builder: &Builder<'_>,
    record: &Record,
    style: &Style,
) -> Result<bool, LayoutError> {
    let Some(parent) = record.parent else {
        return Ok(false);
    };
    let parent = builder
        .tree
        .style(parent)
        .map_err(|error| LayoutError(error.to_string()))?;
    let column = parent.display == Display::Flex
        && parent.flex_wrap == FlexWrap::NoWrap
        && matches!(
            parent.flex_direction,
            FlexDirection::Column | FlexDirection::ColumnReverse
        );
    let align = style.align_self.unwrap_or(parent.align_items);
    let stretches = matches!(align, AlignItems::NORMAL | AlignItems::STRETCH)
        && !style.margin.left.is_auto()
        && !style.margin.right.is_auto();
    Ok(column && (style.size.width.into_option().is_some() || stretches))
}

/// Whether an automatic size of a box outside the flow is the room between its two edges (CSS
/// 2.2 §10.3.7 and §10.6.4). An edge that is not resolved yet leaves no known room.
fn is_between_edges(record: &Record, style: &Style, horizontal: bool) -> bool {
    let inset = &style.inset;
    let (edges, names, along) = if horizontal {
        let edges = [inset.left, inset.right];
        (edges, ["left:", "right:"], style.justify_self)
    } else {
        let edges = [inset.top, inset.bottom];
        (edges, ["top:", "bottom:"], style.align_self)
    };
    let pending = |entry: &String| names.iter().any(|name| entry.starts_with(name));
    edges.iter().all(|edge| !edge.is_auto())
        && !record.unresolved.iter().any(pending)
        && (style.aspect_ratio.is_none() || !horizontal && width_follows_height(style))
        && matches!(along, None | Some(AlignItems::NORMAL | AlignItems::STRETCH))
}

/// Whether an in-flow containing block's used inline size is independent of the
/// descendant being resolved. An explicitly sized box qualifies; an ordinary block
/// chain rooted outside any shrink-to-fit or item-negotiated context also qualifies.
/// This is deliberately narrower than every definite CSS case: uncertain shapes stay
/// unresolved rather than solving a circular percentage against a speculative width.
fn normal_width_basis_is_proven(builder: &Builder<'_>, index: usize) -> Result<bool, LayoutError> {
    let mut current = Some(index);
    while let Some(record_index) = current {
        let record = &builder.records[record_index];
        let style = builder
            .tree
            .style(record.taffy)
            .map_err(|error| LayoutError(error.to_string()))?;
        let leaves_flow = matches!(record.position.as_deref(), Some("absolute" | "fixed"));
        // Nothing negotiates the width of a box that has a length of its own, or of one
        // outside the flow between two edges.
        let own_length = style.size.width.into_option().is_some()
            || (leaves_flow && style.size.width.is_auto() && is_between_edges(record, style, true));
        if (leaves_flow || record.float.is_some())
            && own_length
            && dimension_resolution_is_proven(record, true)
        {
            return Ok(true);
        }
        // A box that is moved from its place in the flow keeps the width it has there.
        if record.float.is_some()
            || leaves_flow
            || !dimension_resolution_is_proven(record, true)
            || (record_is_flex_or_grid_item(&builder.records, record_index)
                && !is_settled_across_column(builder, record, style)?)
        {
            return Ok(false);
        }
        if !style.size.width.is_auto() {
            return Ok(true);
        }
        if !matches!(
            record.display.as_deref(),
            Some("block" | "flow-root" | "list-item" | "flex")
        ) {
            return Ok(false);
        }
        current = record.parent.and_then(|parent| {
            builder
                .records
                .iter()
                .position(|candidate| candidate.taffy == parent)
        });
    }
    Ok(true)
}

fn flex_main_axis_item(builder: &Builder<'_>, index: usize, vertical: bool) -> bool {
    let Some(parent) = builder.records[index].parent else {
        return false;
    };
    let Some(parent_index) = builder
        .records
        .iter()
        .position(|candidate| candidate.taffy == parent)
    else {
        return false;
    };
    let Ok(parent_style) = builder.tree.style(builder.records[parent_index].taffy) else {
        return false;
    };
    parent_style.display == Display::Flex
        && if vertical {
            matches!(
                parent_style.flex_direction,
                FlexDirection::Column | FlexDirection::ColumnReverse
            )
        } else {
            matches!(
                parent_style.flex_direction,
                FlexDirection::Row | FlexDirection::RowReverse
            )
        }
}

/// Whether the ratio of a box outside the flow gives its width, so that its edges give its height.
fn width_follows_height(style: &Style) -> bool {
    style.size.width.is_auto() && (style.inset.left.is_auto() || style.inset.right.is_auto())
}

/// The laid-out content height of a box whose height does not depend on what is inside it: a
/// box outside the flow with a height, or with both edges set (CSS 2.2 §10.6.4), and a box
/// with a percentage of such a height.
pub(in crate::engine) fn settled_content_height(
    builder: &Builder<'_>,
    index: usize,
) -> Result<Option<f64>, LayoutError> {
    let error = |error: taffy::TaffyError| LayoutError(error.to_string());
    let mut current = index;
    loop {
        let record = &builder.records[current];
        let style = builder.tree.style(record.taffy).map_err(error)?;
        let auto = style.size.height.is_auto();
        if style.display == Display::Grid || !dimension_resolution_is_proven(record, false) {
            return Ok(None);
        }
        if matches!(record.position.as_deref(), Some("absolute" | "fixed")) {
            if auto && !is_between_edges(record, style, false) {
                return Ok(None);
            }
            break;
        }
        if auto || flex_main_axis_item(builder, current, true) {
            return Ok(None);
        }
        if !record.percentage_height_basis {
            if independent_content_height(record, style).is_none() {
                return Ok(None);
            }
            break;
        }
        let parent = record.parent.and_then(|parent| {
            let mut records = builder.records.iter();
            records.position(|candidate| candidate.taffy == parent)
        });
        let Some(parent) = parent else {
            return Ok(None);
        };
        current = parent;
    }
    let layout = builder.tree.layout(builder.records[index].taffy);
    Ok(Some(layout_content_height(layout.map_err(error)?)))
}

fn normal_height_basis(
    builder: &Builder<'_>,
    parent_index: usize,
) -> Result<Option<f64>, LayoutError> {
    let parent = &builder.records[parent_index];
    let parent_style = builder
        .tree
        .style(parent.taffy)
        .map_err(|error| LayoutError(error.to_string()))?;
    let own = if parent_style.display == Display::Grid
        || flex_main_axis_item(builder, parent_index, true)
    {
        None
    } else {
        independent_content_height(parent, parent_style)
    };
    match own {
        Some(height) => Ok(Some(height)),
        None => settled_content_height(builder, parent_index),
    }
}

#[derive(Clone, Copy, Default)]
pub(in crate::engine) struct PercentageContainingBases {
    pub(in crate::engine) width: Option<f64>,
    pub(in crate::engine) height: Option<f64>,
}

pub(super) fn percentage_containing_bases(
    builder: &Builder<'_>,
    index: usize,
    viewport: Size2,
    root_bases: RootPercentageBases,
) -> Result<PercentageContainingBases, LayoutError> {
    let record = &builder.records[index];
    let rehomed = fixed::rehomed(builder, record);
    if record.position.as_deref() == Some("fixed") && !rehomed {
        return Ok(PercentageContainingBases {
            width: Some(viewport.width),
            height: Some(viewport.height),
        });
    }
    if record.position.as_deref() == Some("absolute") || rehomed {
        let Some(parent_index) = absolute_containing_block_index(&builder.records, index) else {
            // Without a positioned ancestor the containing block is outside this
            // layout pass. That is the initial containing block for the primary
            // root, but an external unproven box for an atomic inline probe.
            return Ok(PercentageContainingBases {
                width: (!root_bases.atomic_probe).then_some(viewport.width),
                height: (!root_bases.atomic_probe).then_some(viewport.height),
            });
        };
        let parent = &builder.records[parent_index];
        let layout = builder
            .tree
            .layout(parent.taffy)
            .map_err(|error| LayoutError(error.to_string()))?;
        // CSS2 §10.1: the absolute containing block is the ancestor's padding box.
        let width = f64::from(layout.size.width)
            - f64::from(layout.border.left)
            - f64::from(layout.border.right);
        let height = f64::from(layout.size.height)
            - f64::from(layout.border.top)
            - f64::from(layout.border.bottom);
        return Ok(PercentageContainingBases {
            width: (width >= 0.0 && dimension_resolution_is_proven(parent, true)).then_some(width),
            height: (height >= 0.0 && dimension_resolution_is_proven(parent, false))
                .then_some(height),
        });
    }
    let Some(parent) = record.parent.and_then(|parent| {
        builder
            .records
            .iter()
            .position(|candidate| candidate.taffy == parent)
    }) else {
        return Ok(PercentageContainingBases {
            width: root_bases.width,
            height: root_bases.height,
        });
    };
    let parent_record = &builder.records[parent];
    let layout = builder
        .tree
        .layout(parent_record.taffy)
        .map_err(|error| LayoutError(error.to_string()))?;
    let width = if normal_width_basis_is_proven(builder, parent)? {
        Some(layout_content_width(layout))
    } else {
        None
    };
    let height = normal_height_basis(builder, parent)?;
    Ok(PercentageContainingBases { width, height })
}

pub(super) fn percentage_basis_axis(
    builder: &Builder<'_>,
    index: usize,
    property: sm::StyleProperty,
) -> Option<PercentageBasisAxis> {
    use sm::StyleProperty as P;
    Some(match property {
        P::Width
        | P::MinWidth
        | P::MaxWidth
        | P::Left
        | P::Right
        | P::PaddingStart
        | P::PaddingEnd
        | P::MarginStart
        | P::MarginEnd
        | P::PaddingTop
        | P::PaddingBottom
        | P::MarginTop
        | P::MarginBottom
        | P::ColumnGap
        | P::ColumnWidth
        | P::BorderLeftWidth
        | P::BorderRightWidth => PercentageBasisAxis::Width,
        P::Height
        | P::MinHeight
        | P::MaxHeight
        | P::Top
        | P::Bottom
        | P::RowGap
        | P::BorderTopWidth
        | P::BorderBottomWidth => PercentageBasisAxis::Height,
        P::FlexBasis => {
            let parent = builder.records[index].parent.and_then(|parent| {
                builder
                    .records
                    .iter()
                    .position(|candidate| candidate.taffy == parent)
            })?;
            let parent_style = builder.tree.style(builder.records[parent].taffy).ok()?;
            if matches!(
                parent_style.flex_direction,
                FlexDirection::Column | FlexDirection::ColumnReverse
            ) {
                PercentageBasisAxis::Height
            } else {
                PercentageBasisAxis::Width
            }
        }
        // A uniform gap writes both axes, and text indentation is consumed by the inline
        // fragmenter rather than the solver. Keep those expressions as evidence until
        // their property-specific bases are implemented.
        P::Gap | P::TextIndent | P::BorderWidth => return None,
        _ => return None,
    })
}
