//! `baselineChild` and `baselineGroupPosition`: which baseline a container has, and where
//! children on one baseline stand in a row with more room than they need.
//!
//! The solver takes the first baseline it finds in a child. Here the row places the children
//! itself, from the baselines it reads in the laid-out boxes: each one gets the margin above
//! that puts its baseline on the lowest one, and all of them the share of the free room that
//! `baselineGroupPosition` keeps above them (GTK `GtkBox:baseline-position`: "position is used
//! to allocate the baseline with respect to the extra space available"), in whole pixels. A child
//! without a baseline (`baselineChild: none`) stands in the middle of the row, as in GTK 4.24.

use super::{
    atomic_baseline,
    box_tree::absolute_root_box,
    facts::layout_facts,
    output::{BoxNode, LayoutError, LayoutFacts},
    placed_children,
    tree_build::builder::Builder,
};
use std::collections::BTreeMap;
use taffy::{
    AvailableSpace, NodeId,
    prelude::{
        AlignItems, AlignSelf, Display, FlexDirection, LengthPercentageAuto, Position, Size,
    },
    style::{ExpandedLengthPercentageAuto, FlexWrap},
};

/// A row and its children on one baseline (record indices).
struct Row {
    parent: usize,
    room_above: f64,
    items: Vec<usize>,
    /// Those that ask for the shared baseline and have none.
    without: Vec<usize>,
}

/// Place the children of every row that has a rule of its own.
pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let rows = rows(builder)?;
    if rows.is_empty() {
        return Ok(());
    }
    let root_box = absolute_root_box(builder, root)?;
    let facts = layout_facts(builder);
    let mut boxes = BTreeMap::new();
    collect(&root_box, &mut boxes);
    for row in &rows {
        align(builder, row, &boxes, &facts)?;
    }
    builder.compute_layout(root, available)?;
    let mut moved = false;
    for row in rows.iter().filter(|row| row.room_above > 0.0) {
        moved |= share_room(builder, row)?;
    }
    if moved {
        builder.compute_layout(root, available)?;
    }
    Ok(())
}

fn rows(builder: &Builder<'_>) -> Result<Vec<Row>, LayoutError> {
    let mut rows = Vec::new();
    if builder.box_rules.is_empty() {
        return Ok(rows);
    }
    for (parent, record) in builder.records.iter().enumerate() {
        let style = builder.tree.style(record.taffy)?;
        let across = matches!(
            style.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        );
        if style.display != Display::Flex || !across || style.flex_wrap != FlexWrap::NoWrap {
            continue;
        }
        let shared = style.align_items == AlignItems::BASELINE;
        let children = builder.tree.children(record.taffy)?;
        let rules = |index: usize| builder.box_rules.get(&builder.records[index].model_id);
        let (mut items, mut without) = (Vec::new(), Vec::new());
        for (index, child) in builder.records.iter().enumerate() {
            if !children.contains(&child.taffy) {
                continue;
            }
            let own = builder.tree.style(child.taffy)?;
            let on_baseline = own
                .align_self
                .map_or(shared, |align| align == AlignSelf::BASELINE);
            if on_baseline && own.position != Position::Absolute && own.display != Display::None {
                if rules(index).is_some_and(|own| own.no_baseline) {
                    without.push(index);
                } else {
                    items.push(index);
                }
            }
        }
        let room_above = rules(parent).map_or(0.0, |rules| rules.room_above);
        let chosen = |&index: &usize| rules(index).is_some_and(|own| own.baseline_child.is_some());
        let shares = room_above > 0.0 && !items.is_empty();
        if shares || !without.is_empty() || items.iter().any(chosen) {
            rows.push(Row {
                parent,
                room_above,
                items,
                without,
            });
        }
    }
    Ok(rows)
}

fn collect<'a>(node: &'a BoxNode, boxes: &mut BTreeMap<&'a str, &'a BoxNode>) {
    boxes.insert(&node.id, node);
    node.children.iter().for_each(|child| collect(child, boxes));
}

/// Put the baselines of the children of a row on the lowest one.
fn align(
    builder: &mut Builder<'_>,
    row: &Row,
    boxes: &BTreeMap<&str, &BoxNode>,
    facts: &LayoutFacts,
) -> Result<(), LayoutError> {
    for &index in &row.without {
        let node = builder.records[index].taffy;
        let mut style = builder.tree.style(node)?.clone();
        style.align_self = Some(AlignSelf::CENTER);
        builder.tree.set_style(node, style)?;
    }
    let mut places = Vec::new();
    for &index in &row.items {
        let id = &builder.records[index].model_id;
        let Some(node) = boxes.get(id.as_str()) else {
            return Ok(());
        };
        let baseline = baseline_of(builder, node, facts).unwrap_or(node.y + node.height) - node.y;
        places.push((index, margin_above(builder, index)?, baseline));
    }
    let lowest = places
        .iter()
        .map(|(_, margin, baseline)| margin + baseline)
        .fold(0.0, f64::max);
    for (index, margin, baseline) in places {
        // Its own margin stays above it, and the row reaches down to the shared baseline.
        set_margin_above(builder, index, margin.max(lowest - baseline))?;
    }
    Ok(())
}

/// Move the children of a row down by its share of the room they leave free.
fn share_room(builder: &mut Builder<'_>, row: &Row) -> Result<bool, LayoutError> {
    let [_, room] = placed_children::content_box(builder, row.parent)?;
    let mut needed: f64 = 0.0;
    for &index in &row.items {
        let layout = builder.tree.layout(builder.records[index].taffy)?;
        let height = layout.margin.top + layout.size.height + layout.margin.bottom;
        needed = needed.max(f64::from(height));
    }
    let free = ((room - needed) * row.room_above).floor();
    if free <= 0.0 {
        return Ok(false);
    }
    for &index in &row.items {
        let margin = margin_above(builder, index)?;
        set_margin_above(builder, index, margin + free)?;
    }
    Ok(true)
}

/// The page position of the baseline of a box: the one of the child it names, or its own.
fn baseline_of(builder: &Builder<'_>, node: &BoxNode, facts: &LayoutFacts) -> Option<f64> {
    let chosen = builder
        .box_rules
        .get(&node.id)
        .and_then(|rules| rules.baseline_child);
    let Some(chosen) = chosen else {
        return atomic_baseline::of_box(node, facts);
    };
    let children = node
        .children
        .iter()
        .filter(|child| atomic_baseline::in_flow(child, facts).is_some());
    let grid = facts.get(&node.id).is_some_and(|fact| {
        fact.display
            .as_deref()
            .is_some_and(|kind| kind.ends_with("grid"))
    });
    let child = if grid {
        // The rows from the top, each with the children that start in it.
        let mut tops: Vec<f64> = children.clone().map(|child| child.y).collect();
        tops.sort_by(f64::total_cmp);
        tops.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        let top = *tops.get(chosen)?;
        children
            .clone()
            .find(|child| (child.y - top).abs() < 0.01)?
    } else {
        children.clone().nth(chosen)?
    };
    Some(baseline_of(builder, child, facts).unwrap_or(child.y + child.height))
}

fn margin_above(builder: &Builder<'_>, index: usize) -> Result<f64, LayoutError> {
    let style = builder.tree.style(builder.records[index].taffy)?;
    Ok(match style.margin.top.expand() {
        ExpandedLengthPercentageAuto::Length(margin) => f64::from(margin),
        ExpandedLengthPercentageAuto::Percent(_)
        | ExpandedLengthPercentageAuto::Auto
        | ExpandedLengthPercentageAuto::Calc(_) => 0.0,
    })
}

fn set_margin_above(
    builder: &mut Builder<'_>,
    index: usize,
    margin: f64,
) -> Result<(), LayoutError> {
    let node = builder.records[index].taffy;
    let mut style = builder.tree.style(node)?.clone();
    style.align_self = Some(AlignSelf::START);
    style.margin.top = LengthPercentageAuto::length(margin as f32);
    builder.tree.set_style(node, style)?;
    Ok(())
}
