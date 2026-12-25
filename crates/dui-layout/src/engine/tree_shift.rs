//! Moves a box together with everything it contains.

use super::output::BoxNode;
use std::collections::BTreeMap;

pub(super) fn translate_box_node(node: &BoxNode, dx: f64, dy: f64) -> BoxNode {
    let mut out = node.clone();
    translate_tree(&mut out, dx, dy);
    out
}

/// Move a box and everything in it. Lines, ellipses and shared borders count from their
/// box, so they move with it.
pub(super) fn translate_tree(node: &mut BoxNode, dx: f64, dy: f64) {
    node.x += dx;
    node.y += dy;
    translate_gaps(node, dx, dy);
    for child in &mut node.children {
        translate_tree(child, dx, dy);
    }
}

/// Gaps are in absolute coordinates, unlike the other parts of a box.
fn translate_gaps(node: &mut BoxNode, dx: f64, dy: f64) {
    for gap in &mut node.gaps {
        gap.x += dx;
        gap.y += dy;
    }
}

/// Move only the contents of `node`. `stable both-edges` is represented to the solver
/// as one doubled inline-end gutter because the solver exposes a single scrollbar
/// thickness; shifting the content frame by the other edge's thickness converts that
/// representation into the symmetric pair required by CSS Overflow 3 §5.2.
pub(super) fn translate_box_contents(node: &mut BoxNode, dx: f64, dy: f64) {
    for line in &mut node.text_lines {
        line.x += dx;
        line.y += dy;
        line.baseline += if line.turn.is_some() { dx } else { dy };
    }
    for ellipsis in node
        .block_ellipsis
        .as_deref_mut()
        .into_iter()
        .chain(&mut node.inline_ellipses)
    {
        ellipsis.x += dx;
        ellipsis.y += dy;
    }
    translate_gaps(node, dx, dy);
    for child in &mut node.children {
        translate_tree(child, dx, dy);
    }
}

pub(super) fn apply_scrollbar_content_shifts(
    node: &mut BoxNode,
    shifts: &BTreeMap<String, (f64, f64)>,
) {
    if let Some((dx, dy)) = shifts.get(&node.id).copied() {
        translate_box_contents(node, dx, dy);
    }
    for child in &mut node.children {
        apply_scrollbar_content_shifts(child, shifts);
    }
}
