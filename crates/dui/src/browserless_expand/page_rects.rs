//! Owns the rectangles a scrolled page shows, for a comparison with a browser's record.

use super::{model_queries::collect_expanded_elements, visual_rects::collect_visual_rects};
use dui_core::source_model::SourceModel;
use dui_layout::{BoxTree, LayoutFacts, LayoutInput, scrolled};
use std::collections::BTreeMap;

/// Left, top, width and height of every box in the viewport after scrolling and transforms, as
/// `getBoundingClientRect` gives them. `None` is a box whose transform is not resolved.
pub(crate) fn shown_rects(
    model: &SourceModel,
    input: &LayoutInput,
    tree: &BoxTree,
    facts: &LayoutFacts,
) -> BTreeMap<String, Option<[f64; 4]>> {
    let mut elements = BTreeMap::new();
    if let Some(component) = model.components.iter().find(|c| c.id == input.component) {
        collect_expanded_elements(&component.root, &mut elements);
    }
    let mut rects = BTreeMap::new();
    collect_visual_rects(
        &scrolled(&tree.root),
        None,
        false,
        &elements,
        facts,
        &BTreeMap::new(),
        input.width,
        input.height,
        input.root_font_size.unwrap_or(16.0),
        &mut rects,
    );
    rects
        .into_iter()
        .map(|(id, rect)| (id, rect.map(|r| [r.x, r.y, r.width, r.height])))
        .collect()
}
