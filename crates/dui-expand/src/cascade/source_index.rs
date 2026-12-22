//! Source nodes indexed by the location their elements came from.

use dui_core::source_model as sm;
use std::collections::BTreeMap;

fn location_key(location: &sm::Location) -> (String, u32, u32, u32, u32) {
    (
        location.file.clone(),
        location.line,
        location.column,
        location.start,
        location.end,
    )
}

pub(super) type SourceElementKey = ((String, u32, u32, u32, u32), String);

pub(super) fn source_element_key(element: &sm::Element) -> SourceElementKey {
    (
        location_key(&element.location),
        element.tag.to_ascii_lowercase(),
    )
}

// A source node owns its entire subtree. Borrow it so indexing a nested
// document does not duplicate its descendants once per ancestor.
pub(super) fn index_source_nodes(model: &sm::SourceModel) -> BTreeMap<SourceElementKey, &sm::Node> {
    fn count_locations(node: &sm::Node, counts: &mut BTreeMap<SourceElementKey, usize>) {
        if let sm::Node::Element(element) = node {
            *counts.entry(source_element_key(element)).or_insert(0) += 1;
        }
        for child in node.children() {
            count_locations(child, counts);
        }
    }
    fn visit<'a>(
        node: &'a sm::Node,
        counts: &BTreeMap<SourceElementKey, usize>,
        out: &mut BTreeMap<SourceElementKey, &'a sm::Node>,
    ) {
        if let sm::Node::Element(element) = node {
            let key = source_element_key(element);
            if counts.get(&key).copied() == Some(1) {
                out.insert(key, node);
            }
        }
        for child in node.children() {
            visit(child, counts, out);
        }
    }
    let mut counts = BTreeMap::new();
    for component in &model.components {
        count_locations(&component.root, &mut counts);
    }
    let mut out = BTreeMap::new();
    for component in &model.components {
        visit(&component.root, &counts, &mut out);
    }
    out
}
