//! Collects the transforms and motion paths of the laid out boxes.

use super::{
    inline::{item_bounds::inline_item_inside_laid_out_subtree, items::TransformStyles},
    percentages::bases::absolute_containing_block_index,
    tree_build::{builder::Builder, record::Record},
};

/// The element that establishes the containing block of a box whose transform depends on it
/// (CSS 2 §10.1). A static or relative box uses its parent; an absolute box its positioned
/// or transformed ancestor; a fixed box its transformed ancestor, or the viewport.
/// `nested` is a layout of only a part of the document: a containing block that is not in
/// it is outside.
fn motion_container(records: &[Record], index: usize, nested: bool) -> crate::motion::ContainerRef {
    let parent_index = |index: usize| {
        let taffy = records[index].parent?;
        records.iter().position(|record| record.taffy == taffy)
    };
    let found = match records[index].position.as_deref() {
        Some("absolute") => absolute_containing_block_index(records, index),
        // A top-layer box uses the viewport (CSS Position 4 §4).
        Some("fixed") if records[index].top_layer => None,
        Some("fixed") => {
            let mut current = parent_index(index);
            while let Some(candidate) = current {
                if records[candidate].contains.fixed {
                    break;
                }
                current = parent_index(candidate);
            }
            current
        }
        _ => parent_index(index),
    };
    match found {
        Some(found) => crate::motion::ContainerRef::Element(records[found].model_id.clone()),
        None if nested => crate::motion::ContainerRef::Unknown,
        None => crate::motion::ContainerRef::Viewport,
    }
}

/// The transform inputs of every box, also of those that nested layouts placed. Transforms
/// need the ancestors of a box, so only the outermost layout applies them.
pub(super) fn transform_styles(builder: &Builder<'_>, nested: bool) -> TransformStyles {
    let mut out = builder.orthogonal.transforms.clone();
    for (index, record) in builder.records.iter().enumerate() {
        if let Some(mut style) = record.paint_transform.clone() {
            if style.needs_container() {
                style.container = Some(motion_container(&builder.records, index, nested));
            }
            out.insert(record.model_id.clone(), style);
        }
        for (item_index, item) in record.inline_items.iter().enumerate() {
            if inline_item_inside_laid_out_subtree(&record.inline_items, item_index) {
                continue;
            }
            if let Some(subtree) = &item.subtree {
                out.extend(subtree.transforms.clone());
            }
            if let Some(positioned) = &item.positioned {
                out.extend(positioned.transforms.clone());
            }
            if let Some(mut style) = item.paint_transform.clone() {
                if style.needs_container() {
                    // The box that holds the line, even an anonymous one. An atomic box
                    // without a layout of its own has no box around its contents.
                    style.container = Some(match item.container {
                        None => crate::motion::ContainerRef::Parent,
                        Some(_) => crate::motion::ContainerRef::Unknown,
                    });
                }
                out.insert(item.id.clone(), style);
            }
        }
    }
    out
}
