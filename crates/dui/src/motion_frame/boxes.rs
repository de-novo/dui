//! What motion needs from layout: the sizes behind words such as `auto`, and where the nodes
//! stand that move from one place to another.

use crate::archive_text::{ArchiveText, FontSession};
use dui_core::motion::layout_sizes::{LayoutSize, layout_sizes, settle, with_size};
use dui_core::motion::{BoxChange, LaidOutBox};
use dui_core::source_model::{Node, SourceModel, StyleProperty, StyleValue};
use dui_expand::ExpandOptions;
use dui_layout::{BoxNode, LayoutInput, layout_model};
use std::collections::BTreeMap;

type Boxes = BTreeMap<String, BoxNode>;

/// Puts lengths in place of the sizes that layout gives. A size that cannot be laid out
/// stays, and the sampler names it.
pub fn settle_sizes(fonts: &mut FontSession<'_>, model: &mut SourceModel, options: &ExpandOptions) {
    for size in layout_sizes(model) {
        let screen = with_size(model, &size);
        let boxes = laid_out(fonts, &screen, options);
        let length = boxes
            .get(&size.node)
            .map(|node| used_size(&screen, &size, node));
        if let Some(length) = length {
            settle(model, &size, length);
        }
    }
}

/// The boxes of the nodes that change place or size, before and after the change. Without a
/// state before, a node comes from its own place.
pub fn changes(
    fonts: &mut FontSession<'_>,
    before: Option<&SourceModel>,
    after: &SourceModel,
    options: &ExpandOptions,
) -> BTreeMap<String, BoxChange> {
    let moving: Vec<(&str, &str)> = (after.animations.iter())
        .filter_map(|animation| {
            let matched = animation.geometry.as_ref()?.matched.as_deref();
            let target = animation.target.as_str();
            Some((target, matched.unwrap_or(target)))
        })
        .collect();
    if moving.is_empty() {
        return BTreeMap::new();
    }
    let new = laid_out(fonts, after, options);
    let old = before.map(|model| laid_out(fonts, model, options));
    let old = old.as_ref().unwrap_or(&new);
    let change = |(target, source): (&str, &str)| {
        let (from, to) = (outline(old.get(source)?), outline(new.get(target)?));
        Some((target.to_owned(), BoxChange { from, to }))
    };
    moving.into_iter().filter_map(change).collect()
}

fn outline(node: &BoxNode) -> LaidOutBox {
    LaidOutBox {
        x: node.x,
        y: node.y,
        width: node.width,
        height: node.height,
    }
}

fn laid_out(fonts: &mut FontSession<'_>, model: &SourceModel, options: &ExpandOptions) -> Boxes {
    let mut boxes = Boxes::new();
    let Some((width, height)) = options
        .viewport
        .and_then(|viewport| Some((viewport.width, viewport.height?)))
    else {
        return boxes;
    };
    let input = LayoutInput {
        component: options.component.clone(),
        width,
        height,
        root_font_size: options.root_font_size,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    if let Ok(tree) = layout_model(model, &input, &mut ArchiveText::new(model, fonts)) {
        collect(tree.root, &mut boxes);
    }
    boxes
}

fn collect(mut node: BoxNode, boxes: &mut Boxes) {
    for child in std::mem::take(&mut node.children) {
        collect(child, boxes);
    }
    boxes.insert(node.id.clone(), node);
}

/// The length that gives the node its laid-out size.
fn used_size(model: &SourceModel, size: &LayoutSize, node: &BoxNode) -> f64 {
    let (whole, edges) = match size.property {
        StyleProperty::Width | StyleProperty::MinWidth | StyleProperty::MaxWidth => (
            node.width,
            node.border.left + node.border.right + node.padding.left + node.padding.right,
        ),
        _ => (
            node.height,
            node.border.top + node.border.bottom + node.padding.top + node.padding.bottom,
        ),
    };
    let border_box = (model.components.iter())
        .find_map(|component| find(&component.root, &size.node))
        .is_some_and(sizes_border_box);
    if border_box { whole } else { whole - edges }
}

fn find<'a>(node: &'a Node, id: &str) -> Option<&'a Node> {
    if node.id() == id {
        return Some(node);
    }
    node.children()
        .into_iter()
        .find_map(|child| find(child, id))
}

fn sizes_border_box(node: &Node) -> bool {
    let Node::Element(element) = node else {
        return false;
    };
    let mut declared = element.style.iter().rev();
    declared
        .find(|declaration| declaration.property == StyleProperty::BoxSizing)
        .is_some_and(
            |entry| matches!(&entry.value, StyleValue::Keyword { value } if value == "border-box"),
        )
}
