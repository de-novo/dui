//! Copies of `repeatedCopies` with content of their own, which motion sampling writes where the
//! copies of a box differ in one moment (`dui_core::motion`, `repeatedCopyDelay`).
//!
//! Each copy is the content of the box in another state, so it is laid out in its place, in
//! the whole screen. That layout's copy of the same place is taken over, with the step and the
//! tint [`crate::repeated_copies`] gave it.

use super::output::{BoxNode, BoxTree, LayoutFacts};
use dui_core::source_model as sm;
use std::collections::VecDeque;

/// A copy with content of its own.
struct Copy {
    /// The box that shows it.
    owner: String,
    /// 1 for the second copy.
    index: usize,
    content: Vec<sm::Node>,
}

/// Whether a component has such a copy.
pub(super) fn present(model: &sm::SourceModel) -> bool {
    let mut roots = model.components.iter().map(|component| &component.root);
    roots.any(holds_copy)
}

/// Lays out `model` with `layout`, which knows only copies that look like the content.
pub(super) fn layout<E>(
    model: &sm::SourceModel,
    layout_plain: &mut impl FnMut(&sm::SourceModel) -> Result<(BoxTree, LayoutFacts), E>,
) -> Result<(BoxTree, LayoutFacts), E> {
    if !present(model) {
        return layout_plain(model);
    }
    let mut plain = model.clone();
    let mut copies = Vec::new();
    for component in &mut plain.components {
        take(&mut component.root, &mut copies);
    }
    let (mut tree, mut facts) = layout_plain(&plain)?;
    for copy in copies {
        let mut other = plain.clone();
        for component in &mut other.components {
            fill(&mut component.root, &copy);
        }
        let (mut other, other_facts) = layout(&other, layout_plain)?;
        let mut found = VecDeque::new();
        taken(&mut other.root, &copy, &mut found);
        replace(&mut tree.root, &copy, &mut found);
        for (id, node) in other_facts {
            facts.entry(id).or_insert(node);
        }
    }
    Ok((tree, facts))
}

fn is_copy(node: &sm::Node) -> bool {
    matches!(node, sm::Node::Element(element) if element.tag == sm::GENERATED_COPY_TAG)
}

fn holds_copy(node: &sm::Node) -> bool {
    is_copy(node) || node.children().into_iter().any(holds_copy)
}

/// Takes the copies out of the tree. Those within a copy stay in it.
fn take(node: &mut sm::Node, copies: &mut Vec<Copy>) {
    if let sm::Node::Element(element) = node {
        let (own, content): (Vec<_>, Vec<_>) = std::mem::take(&mut element.children)
            .into_iter()
            .partition(is_copy);
        element.children = content;
        for (at, copy) in own.into_iter().enumerate() {
            if let sm::Node::Element(copy) = copy {
                copies.push(Copy {
                    owner: element.id.clone(),
                    index: at + 1,
                    content: copy.children,
                });
            }
        }
    }
    for child in node.children_mut() {
        take(child, copies);
    }
}

/// Puts the content of a copy in the place of the box's own.
fn fill(node: &mut sm::Node, copy: &Copy) {
    if let sm::Node::Element(element) = node
        && element.id == copy.owner
    {
        element.children.clone_from(&copy.content);
        return;
    }
    for child in node.children_mut() {
        fill(child, copy);
    }
}

fn is_copy_at(child: &BoxNode, index: usize) -> bool {
    (child.copy_tint).is_some_and(|tint| tint.root && tint.copy == index)
}

/// Takes copy `index` of every box with the id out of a layout, in tree order. A box in a
/// copy of a box around it is there several times.
fn taken(node: &mut BoxNode, copy: &Copy, found: &mut VecDeque<Vec<BoxNode>>) {
    if node.id == copy.owner {
        let children = std::mem::take(&mut node.children).into_iter();
        found.push_back(
            children
                .filter(|child| is_copy_at(child, copy.index))
                .collect(),
        );
        return;
    }
    for child in &mut node.children {
        taken(child, copy, found);
    }
}

/// Puts those copies in the place of the ones that look like the content.
fn replace(node: &mut BoxNode, copy: &Copy, found: &mut VecDeque<Vec<BoxNode>>) {
    if node.id == copy.owner {
        let boxes = found.pop_front().unwrap_or_default();
        let old = |child: &BoxNode| is_copy_at(child, copy.index);
        let at = node.children.iter().position(old);
        let at = at.unwrap_or(node.children.len());
        node.children.retain(|child| !old(child));
        node.children.splice(at..at, boxes);
        return;
    }
    for child in &mut node.children {
        replace(child, copy, found);
    }
}
