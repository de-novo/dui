//! Copies of the app's content for a control that shows it in several places.
use crate::source_model::Node;

/// The nodes for one more place, under ids of their own.
pub(super) fn copies(nodes: &[Node], place: &str) -> Vec<Node> {
    let mut nodes = nodes.to_vec();
    nodes.iter_mut().for_each(|node| rename(node, place));
    nodes
}

fn rename(node: &mut Node, place: &str) {
    let own = |id: &str| format!("{place}/{id}");
    *node.id_mut() = own(node.id());
    if let Node::Element(element) = node
        && let Some(control) = &mut element.control
    {
        for id in control.slots.values_mut().flatten() {
            *id = own(id);
        }
    }
    for child in node.children_mut() {
        rename(child, place);
    }
}
