//! Turns the laid-out boxes of formulas back into those of their elements.

use super::{
    super::{
        output::{BoxNode, LayoutFacts},
        reasons::push_unresolved_once,
        table::BoxArea,
        tree_shift::translate_box_contents,
    },
    prepare::{Notes, Prepared},
    stand_in::is_helper,
};

/// Takes the boxes away that were only there for the layout, puts the text of tokens on its
/// baseline and adds the bars.
pub(in crate::engine) fn join(root: &mut BoxNode, facts: &mut LayoutFacts, prepared: Prepared) {
    let notes = prepared.notes;
    join_box(root, &notes);
    facts.retain(|id, _| !is_helper(id));
    for (id, (display, position)) in notes.declared {
        if let Some(fact) = facts.get_mut(&id) {
            fact.display = Some(display);
            fact.position = position;
        }
    }
}

fn join_box(node: &mut BoxNode, notes: &Notes) {
    if let Some(baseline) = notes.baselines.get(&node.id) {
        let top = node.border.top + node.padding.top;
        if let Some(drawn) = first_baseline(node) {
            translate_box_contents(node, 0.0, top + baseline - drawn);
        }
    }
    if let Some(bar) = notes.bars.get(&node.id) {
        let left = node.border.left + node.padding.left;
        node.formula_lines.push(BoxArea {
            x: left,
            y: node.border.top + node.padding.top + bar.top,
            width: node.width - left - node.border.right - node.padding.right,
            height: bar.thickness,
        });
    }
    for reason in notes.reasons.get(&node.id).into_iter().flatten() {
        push_unresolved_once(&mut node.unresolved, reason);
    }
    let children = std::mem::take(&mut node.children);
    for mut child in children {
        join_box(&mut child, notes);
        if is_helper(&child.id) {
            node.children.append(&mut child.children);
        } else {
            node.children.push(child);
        }
    }
}

/// The baseline of the first line in a box, from its top.
fn first_baseline(node: &BoxNode) -> Option<f64> {
    let own = node
        .text_lines
        .iter()
        .min_by_key(|line| line.line)
        .map(|line| line.baseline);
    own.or_else(|| {
        node.children
            .iter()
            .find_map(|child| Some(child.y - node.y + first_baseline(child)?))
    })
}
