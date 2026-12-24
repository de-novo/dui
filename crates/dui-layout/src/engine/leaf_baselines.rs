//! The baselines of the texts that rows and grids align (CSS Flexbox 1 §8.3, CSS Align 3 §9).
//!
//! The solver knows no baseline of a text: it would stand the texts of a row on their bottom
//! edges. Once the lines are laid out, each text gets the baseline of its first line, and the
//! solver aligns the boxes around them itself: wrapped rows, grids and boxes in boxes.

use super::{
    atomic_baseline::is_line_mark,
    box_tree::absolute_root_box,
    facts::layout_facts,
    output::{BoxNode, LayoutError, LayoutFacts},
    tree_build::builder::Builder,
};
use std::collections::BTreeMap;
use taffy::{
    AvailableSpace, NodeId,
    prelude::{AlignItems, AlignSelf, Display, Size},
};

pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    if !aligns_baselines(builder)? {
        return Ok(());
    }
    let mut baselines = BTreeMap::new();
    collect(
        &absolute_root_box(builder, root)?,
        &layout_facts(builder),
        &mut baselines,
    );
    let mut known = false;
    for record in &builder.records {
        let Some(baseline) = baselines.get(&record.model_id) else {
            continue;
        };
        if let Some(context) = builder.tree.get_node_context_mut(record.taffy) {
            context.first_baseline = Some(*baseline as f32);
            builder.tree.mark_dirty(record.taffy)?;
            known = true;
        }
    }
    if known {
        builder.compute_layout(root, available)?;
    }
    Ok(())
}

/// Whether a row or a grid asks for a baseline, itself or through one of its items.
fn aligns_baselines(builder: &Builder<'_>) -> Result<bool, LayoutError> {
    for record in &builder.records {
        let style = builder.tree.style(record.taffy)?;
        let items = matches!(style.display, Display::Flex | Display::Grid)
            && style.align_items == AlignItems::BASELINE;
        if items || style.align_self == Some(AlignSelf::BASELINE) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The first baseline of each box with lines of its own, from its top.
fn collect(node: &BoxNode, facts: &LayoutFacts, out: &mut BTreeMap<String, f64>) {
    let contained = facts
        .get(&node.id)
        .is_some_and(|fact| fact.layout_contained);
    let first = node
        .text_lines
        .iter()
        .filter(|line| is_line_mark(line))
        .min_by_key(|line| line.line);
    if let (Some(line), false) = (first, contained) {
        out.insert(node.id.clone(), line.baseline);
    }
    for child in &node.children {
        collect(child, facts, out);
    }
}
