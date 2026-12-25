//! How a box is seen whose particles leave its plane.
//!
//! A particle in front of its element is shown where the perspective around the element puts
//! it, so the painter needs the map of the box in depth, not only that of its plane.

use crate::engine::BoxNode;
use crate::transform::{IDENTITY, Matrix4, multiply, translation};
use dui_core::source_model as sm;
use std::collections::BTreeSet;

/// The elements whose particles have depth.
fn with_depth(root: &sm::Node) -> BTreeSet<String> {
    fn walk(node: &sm::Node, out: &mut BTreeSet<String>) {
        if let sm::Node::Element(element) = node
            && element
                .particles
                .as_ref()
                .is_some_and(|own| own.has_depth())
        {
            out.insert(element.id.clone());
        }
        for child in node.children() {
            walk(child, out);
        }
    }
    let mut out = BTreeSet::new();
    walk(root, &mut out);
    out
}

/// Gives the boxes of such elements their map, once the transforms are placed.
pub(crate) fn place(root: &mut BoxNode, model: &sm::Node) {
    fn walk(node: &mut BoxNode, page: Matrix4, deep: &BTreeSet<String>) {
        let page = node.transform.as_ref().map_or(page, |own| own.page_depth);
        if deep.contains(&node.id) {
            let view = multiply(&page, &translation(node.x, node.y, 0.0));
            node.particle_view = Some(Box::new(view));
        }
        // A box without a transform lies in the plane of the one around it.
        let mut flat = page;
        for row in &mut flat {
            row[2] = 0.0;
        }
        for child in &mut node.children {
            walk(child, flat, deep);
        }
    }
    let deep = with_depth(model);
    if !deep.is_empty() {
        walk(root, IDENTITY, &deep);
    }
}
