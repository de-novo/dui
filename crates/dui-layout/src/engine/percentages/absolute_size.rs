//! An absolute child's width and height can refer to the content box while
//! its position still refers to the padding box. Only replace the sizes.
use super::bases::absolute_containing_block_index;
use crate::engine::{
    content_box::{layout_content_height, layout_content_width},
    output::LayoutError,
    tree_build::builder::Builder,
};
use taffy::{
    AvailableSpace, NodeId,
    prelude::{Dimension, Size},
    style::ExpandedDimension,
};

pub(in crate::engine) fn resolve(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    if !builder
        .box_rules
        .values()
        .any(|rule| rule.absolute_content_size)
    {
        return Ok(());
    }
    // Records are child-first. Group siblings in one solve, but settle
    // an outer percentage box before using it as a containing block.
    let mut dirty = false;
    let mut previous = None;
    for index in (0..builder.records.len()).rev() {
        let record = &builder.records[index];
        if !builder
            .box_rules
            .get(&record.model_id)
            .is_some_and(|r| r.absolute_content_size)
        {
            continue;
        }
        let node = record.taffy;
        let size = builder.tree.style(node)?.size;
        let percent = |value: Dimension| {
            if let ExpandedDimension::Percent(fraction) = value.expand() {
                Some(fraction)
            } else {
                None
            }
        };
        let (w, h) = (percent(size.width), percent(size.height));
        if w.is_none() && h.is_none() {
            continue;
        }
        let Some(parent) = absolute_containing_block_index(&builder.records, index) else {
            continue;
        };
        let parent = builder.records[parent].taffy;
        if dirty && previous != Some(parent) {
            builder.compute_layout(root, available)?;
        }
        let layout = builder.tree.layout(parent)?;
        let mut style = builder.tree.style(node)?.clone();
        if let Some(w) = w {
            style.size.width = Dimension::length(w * layout_content_width(layout) as f32);
        }
        if let Some(h) = h {
            style.size.height = Dimension::length(h * layout_content_height(layout) as f32);
        }
        builder.tree.set_style(node, style)?;
        dirty = true;
        previous = Some(parent);
    }
    if dirty {
        builder.compute_layout(root, available)?;
    }
    Ok(())
}
