//! Passes that lay the tree out again when a used size changes what another box needs.

use super::{
    box_tree::absolute_root_box,
    content_box::layout_content_width,
    output::{BoxNode, LayoutError},
    solver::compute_tree_layout,
    tree_build::{builder::Builder, item_context::ItemContext},
};
use std::collections::{BTreeMap, BTreeSet};
use taffy::{
    AvailableSpace, NodeId,
    prelude::{
        AlignItems, BoxSizing, Dimension, Display, FlexDirection, FlexWrap, LengthPercentageAuto,
        Position, Size, Style,
    },
};

/// CSS 2.1 §10.3.7: an out-of-flow box without `left`, `right` and `width` shrinks to the
/// room between its static position and the far edge of its containing block. The first
/// layout does not know that position, so a box that is too wide is laid out again with it.
pub(super) fn fit_static_position_boxes(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    if builder.inline_static.is_empty() {
        return Ok(());
    }
    fn index<'b>(node: &'b BoxNode, out: &mut BTreeMap<&'b str, &'b BoxNode>) {
        out.insert(&node.id, node);
        for child in &node.children {
            index(child, out);
        }
    }
    let page = absolute_root_box(builder, root)?;
    let mut boxes = BTreeMap::new();
    index(&page, &mut boxes);
    let ids: BTreeMap<u64, &str> = builder
        .records
        .iter()
        .map(|record| (u64::from(record.taffy), record.model_id.as_str()))
        .collect();
    let mut changed = Vec::new();
    for record in &builder.records {
        let Some(place) = builder.inline_static.get(&record.model_id) else {
            continue;
        };
        if record.width_auto != Some(true) {
            continue;
        }
        let mut holder = builder.tree.parent(record.taffy);
        while let Some(node) = holder {
            let style = builder
                .tree
                .style(node)
                .map_err(|error| LayoutError(error.to_string()))?;
            if style.position != Position::Static && record.position.as_deref() != Some("fixed") {
                break;
            }
            holder = builder.tree.parent(node);
        }
        let holder = holder
            .and_then(|node| ids.get(&u64::from(node)))
            .and_then(|id| boxes.get(id))
            .copied()
            .unwrap_or(&page);
        let Some(node) = boxes.get(record.model_id.as_str()) else {
            continue;
        };
        if let Some(inset) = place.inset_that_fits(node, holder) {
            changed.push((record.taffy, inset));
        }
    }
    if changed.is_empty() {
        return Ok(());
    }
    for (node, (left, right)) in changed {
        let mut style = builder
            .tree
            .style(node)
            .map_err(|error| LayoutError(error.to_string()))?
            .clone();
        let length = |value: f64| taffy::style::LengthPercentageAuto::length(value as f32);
        if let Some(left) = left {
            style.inset.left = length(left);
        }
        if let Some(right) = right {
            style.inset.right = length(right);
        }
        builder
            .tree
            .set_style(node, style)
            .map_err(|error| LayoutError(error.to_string()))?;
    }
    builder.compute_layout(root, available)
}

// A growing row item can get its final width only after flex negotiation.
// If its auto height collapsed, let the normal ratio and min/max sizing
// rules run once with that width. Stretch supplies a different cross size.
pub(super) fn reflow_ratio_items(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let mut items = Vec::new();
    for record in &builder.records {
        let Some(parent) = record.parent else {
            continue;
        };
        let style = builder
            .tree
            .style(record.taffy)
            .map_err(|e| LayoutError(e.to_string()))?;
        // A zero basis is independent of the preferred width we supply.
        if style.aspect_ratio.is_none()
            || (style.flex_basis != Dimension::percent(0.0)
                && style.flex_basis != Dimension::length(0.0))
            || record.width_auto != Some(true)
            || record.height_auto != Some(true)
            || !style.size.width.is_auto()
            || !style.size.height.is_auto()
            || style.flex_grow <= 0.0
            || matches!(style.position, Position::Absolute | Position::Fixed)
            || style.item_is_compressible_replaced
        {
            continue;
        }
        let container = builder
            .tree
            .style(parent)
            .map_err(|e| LayoutError(e.to_string()))?;
        if ItemContext::children_of(container) != ItemContext::FlexRow
            || !matches!(
                style.align_self.unwrap_or(container.align_items),
                AlignItems::START | AlignItems::CENTER | AlignItems::END | AlignItems::BASELINE
            )
        {
            continue;
        }
        let layout = builder
            .tree
            .layout(record.taffy)
            .map_err(|e| LayoutError(e.to_string()))?;
        if layout.size.height == 0.0 && layout.size.width.is_finite() && layout.size.width > 0.0 {
            items.push((record.taffy, layout.size.width, style.clone()));
        }
    }
    replay_with_used_widths(builder, root, available, items)
}

// A non-stretched block in a flex column has a fit-content cross size.
// Nested formatting contexts can report a max-content contribution even
// when the column has less space. Only remeasure overflowing auto widths.
pub(super) fn reflow_column_blocks(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let mut candidates = Vec::new();
    for record in &builder.records {
        let Some(parent) = record.parent else {
            continue;
        };
        let style = builder.tree.style(record.taffy)?;
        if !matches!(style.display, Display::Block | Display::FlowRoot)
            || !style.size.width.is_auto()
            || matches!(style.position, Position::Absolute | Position::Fixed)
            || style.aspect_ratio.is_some()
            || style.item_is_compressible_replaced
            || style.max_size.width.is_auto()
        {
            continue;
        }
        let column = builder.tree.style(parent)?;
        if column.display != Display::Flex
            || column.flex_wrap != FlexWrap::NoWrap
            || !matches!(
                column.flex_direction,
                FlexDirection::Column | FlexDirection::ColumnReverse
            )
            || !matches!(
                style.align_self.unwrap_or(column.align_items),
                AlignItems::CENTER
                    | AlignItems::START
                    | AlignItems::END
                    | AlignItems::FLEX_START
                    | AlignItems::FLEX_END
            )
        {
            continue;
        }
        let child = builder.tree.layout(record.taffy)?;
        let room = (layout_content_width(builder.tree.layout(parent)?) as f32
            - child.margin.left
            - child.margin.right)
            .max(0.);
        if child.size.width > room + 0.001 {
            let inset = if style.box_sizing == BoxSizing::ContentBox {
                child.size.width - layout_content_width(child) as f32
            } else {
                0.
            };
            candidates.push((record.taffy, room, child.size.width, inset, style.clone()));
        }
    }
    if candidates.is_empty() {
        return Ok(());
    }
    for (id, room, original, inset, mut style) in candidates {
        compute_tree_layout(
            &mut builder.tree,
            id,
            Size {
                width: AvailableSpace::MinContent,
                height: AvailableSpace::MaxContent,
            },
            builder.measurer,
        )?;
        let minimum = builder.tree.layout(id)?.size.width;
        if minimum.max(room) < original {
            style.max_size.width =
                LengthPercentageAuto::length((minimum.max(room) - inset).max(0.));
        }
        builder.tree.set_style(id, style)?;
    }
    builder.compute_layout(root, available)
}

// A flex column may negotiate its auto height before its final inline size is
// known. A percentage cap on a fit-content item can then wrap the child without
// updating the height of its ancestors. Replay with the resolved column width
// once, and discard the replay if it changes the basis itself.
pub(super) fn reflow_percentage_caps(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let mut caps = Vec::new();
    let mut seen = BTreeSet::new();
    for record in &builder.records {
        let Some(parent) = record.parent else {
            continue;
        };
        let style = builder
            .tree
            .style(record.taffy)
            .map_err(|e| LayoutError(e.to_string()))?;
        let max = style.max_size.width;
        if style.size.width != Dimension::fit_content()
            || max.into_raw().tag() != LengthPercentageAuto::percent(1.0).into_raw().tag()
            || style.position == Position::Absolute
        {
            continue;
        }
        let container = builder
            .tree
            .style(parent)
            .map_err(|e| LayoutError(e.to_string()))?;
        if !container.size.width.is_auto()
            || container.box_sizing != BoxSizing::BorderBox
            || container.display != Display::Flex
            || !matches!(
                container.flex_direction,
                FlexDirection::Column | FlexDirection::ColumnReverse
            )
        {
            continue;
        }
        let outer = builder
            .tree
            .layout(parent)
            .map_err(|e| LayoutError(e.to_string()))?;
        let inner = builder
            .tree
            .layout(record.taffy)
            .map_err(|e| LayoutError(e.to_string()))?;
        if !container.size.height.is_auto()
            || !container.max_size.height.is_auto()
            || inner.size.height <= outer.size.height + 0.001
        {
            continue;
        }
        let basis = outer.size.width;
        if basis > 0.0 && basis.is_finite() && seen.insert(u64::from(parent)) {
            caps.push((parent, basis, container.clone()));
        }
    }
    replay_with_used_widths(builder, root, available, caps)
}

fn replay_with_used_widths(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
    items: Vec<(NodeId, f32, Style)>,
) -> Result<(), LayoutError> {
    if items.is_empty() {
        return Ok(());
    }
    for (id, basis, original) in &items {
        let mut style = original.clone();
        let width = if original.box_sizing == BoxSizing::ContentBox {
            layout_content_width(
                builder
                    .tree
                    .layout(*id)
                    .map_err(|e| LayoutError(e.to_string()))?,
            ) as f32
        } else {
            *basis
        };
        style.size.width = Dimension::length(width);
        builder
            .tree
            .set_style(*id, style)
            .map_err(|e| LayoutError(e.to_string()))?;
    }
    builder.compute_layout(root, available)?;
    for (id, basis, _) in &items {
        let actual = builder
            .tree
            .layout(*id)
            .map_err(|e| LayoutError(e.to_string()))?
            .size
            .width;
        if !actual.is_finite() || (actual - basis).abs() > 0.001 {
            for (id, _, original) in items {
                builder
                    .tree
                    .set_style(id, original)
                    .map_err(|e| LayoutError(e.to_string()))?;
            }
            builder.compute_layout(root, available)?;
            break;
        }
    }
    Ok(())
}
