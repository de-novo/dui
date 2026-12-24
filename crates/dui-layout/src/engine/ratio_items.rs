//! Flex items with an aspect ratio.
//!
//! The solver carries sizes and limits over through the ratio wherever it finds one. In a flex
//! container a definite cross size gives the size to start from and the automatic minimum, and
//! otherwise the main size that the item ends with gives the cross size (Flexbox §4.5, §9.2 and
//! §9.4, CSS Sizing 4 §5.1). So the solver gets each item without its ratio: first with its
//! basis and its least size, and once it has shared out the line, with its cross size as well.

mod item;
mod line;
mod lines;
mod words;

use super::{output::LayoutError, tree_build::builder::Builder};
use item::{Item, set};
use line::Line;
use std::collections::{BTreeMap, btree_map::Entry};
use taffy::{
    AvailableSpace, NodeId,
    prelude::{Dimension, LengthPercentageAuto, Size},
};

fn items(builder: &Builder<'_>) -> Result<Vec<Item>, LayoutError> {
    let has_ratio = |node| Ok::<_, LayoutError>(builder.tree.style(node)?.aspect_ratio.is_some());
    let indices: BTreeMap<u64, usize> = (builder.records.iter().enumerate())
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    let mut lines: BTreeMap<usize, Option<Line>> = BTreeMap::new();
    let mut items = Vec::new();
    for record in &builder.records {
        let Some(&parent) = record
            .parent
            .and_then(|parent| indices.get(&u64::from(parent)))
        else {
            continue;
        };
        if !has_ratio(record.taffy)? {
            continue;
        }
        if let Entry::Vacant(line) = lines.entry(parent) {
            line.insert(Line::of(builder, &indices, parent)?);
        }
        if let Some(Some(line)) = lines.get(&parent)
            && let Some(item) = line.item(builder, record.taffy)?
        {
            items.push(item);
        }
    }
    Ok(items)
}

/// Lays the items out without their ratio, once more for the cross sizes that follow from the
/// main ones, and a last time where the line stretches an item over what its content allows.
pub(super) fn settle(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let mut items = items(builder)?;
    if items.is_empty() {
        return Ok(());
    }
    let mut styles = Vec::new();
    for item in &mut items {
        item.settle_words(builder)?;
        styles.push(item.to_flex(builder)?);
    }
    for (item, style) in items.iter().zip(styles) {
        builder.tree.set_style(item.node, style)?;
    }
    builder.compute_layout(root, available)?;
    items.retain(Item::follows);
    let mut crosses = Vec::new();
    for item in &items {
        let used = builder.tree.layout(item.node)?.size.get_abs(item.main);
        crosses.push(item.cross(builder, used)?);
    }
    resize(builder, root, available, items.iter().zip(crosses))?;
    let mut stretched = Vec::new();
    for item in &items {
        if let Some(cross) = item.stretch(builder)? {
            stretched.push((item, cross));
        }
    }
    resize(builder, root, available, stretched.into_iter())?;
    let stretched = lines::measure(builder, root, available, &items)?;
    if stretched.is_empty() {
        return Ok(());
    }
    for item in &stretched {
        item.apply(builder)?;
    }
    builder.compute_layout(root, available)
}

/// Gives the items their cross sizes.
fn resize<'a>(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
    items: impl ExactSizeIterator<Item = (&'a Item, f32)>,
) -> Result<(), LayoutError> {
    if items.len() == 0 {
        return Ok(());
    }
    for (item, cross) in items {
        let mut style = builder.tree.style(item.node)?.clone();
        let across = item.main.other_axis();
        if item.grows_with_its_line() {
            set(
                &mut style.min_size,
                across,
                LengthPercentageAuto::length(cross),
            );
        } else {
            set(&mut style.size, across, Dimension::length(cross));
        }
        builder.tree.set_style(item.node, style)?;
    }
    builder.compute_layout(root, available)
}
