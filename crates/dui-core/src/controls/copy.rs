//! Copies of the app's content for what shows it in several places.
use crate::source_model::Node;

/// The nodes for one more place, under ids of their own.
pub(crate) fn copies(nodes: &[Node], place: &str) -> Vec<Node> {
    let mut nodes = nodes.to_vec();
    nodes.iter_mut().for_each(|node| rename(node, place));
    nodes
}

fn rename(node: &mut Node, place: &str) {
    let own = |id: &str| format!("{place}/{id}");
    *node.id_mut() = own(node.id());
    if let Node::Element(element) = node {
        if let Some(control) = &mut element.control {
            for id in control.slots.values_mut().flatten() {
                *id = own(id);
            }
        }
        if let Some(boxes) = &mut element.generated_boxes {
            let sides = [&mut boxes.before, &mut boxes.after];
            let parts = [&mut boxes.first_letter, &mut boxes.first_line];
            for node in sides.into_iter().chain(parts).flatten() {
                rename(node, place);
            }
        }
        if let Some(shadow) = &mut element.shadow_root {
            for node in shadow.children.iter_mut().flatten() {
                rename(node, place);
            }
        }
    }
    for child in node.children_mut() {
        rename(child, place);
    }
}
