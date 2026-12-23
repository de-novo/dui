//! Finds nodes by their place in the source.

use dui_core::source_model as sm;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct LocationKey {
    file: String,
    line: u32,
    column: u32,
    start: u32,
    end: u32,
}

impl LocationKey {
    pub(super) fn from_location(location: &sm::Location) -> Self {
        Self {
            file: location.file.clone(),
            line: location.line,
            column: location.column,
            start: location.start,
            end: location.end,
        }
    }
}

/// The first node at each place, parents before children and children before the shadow tree.
pub(super) fn collect_node_locations(node: &sm::Node, out: &mut BTreeMap<LocationKey, String>) {
    out.entry(LocationKey::from_location(node.location()))
        .or_insert_with(|| node.id().to_owned());
    for child in node.children() {
        collect_node_locations(child, out);
    }
    if let sm::Node::Element(element) = node
        && let Some(shadow) = &element.shadow_root
    {
        for child in shadow.children.iter().flatten() {
            collect_node_locations(child, out);
        }
    }
}
