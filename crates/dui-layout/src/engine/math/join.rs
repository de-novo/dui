//! Turns the laid-out boxes of formulas back into those of their elements.

use super::{
    super::{
        output::{BoxNode, LayoutFacts, TextLineFragment},
        reasons::push_unresolved_once,
        table::BoxArea,
        tree_shift::translate_box_contents,
    },
    enlarge::Sign,
    prepare::{Notes, PlacedBar, Prepared},
    stand_in::is_helper,
};

/// Takes the boxes away that were only there for the layout, puts the text of tokens on its
/// baseline and adds the bars and the signs.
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
        let line = bar_in(node, bar);
        node.formula_lines.push(line);
    }
    if let Some((sign, rtl)) = notes.signs.get(&node.id) {
        let fragment = sign_in(node, sign, *rtl);
        node.text_lines.push(fragment);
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

/// Where something of this width goes that is `start` from the start of the content of a box.
fn from_left(node: &BoxNode, start: f64, width: f64, rtl: bool) -> f64 {
    let left = node.border.left + node.padding.left;
    if rtl {
        node.width - node.border.right - node.padding.right - start - width
    } else {
        left + start
    }
}

fn bar_in(node: &BoxNode, bar: &PlacedBar) -> BoxArea {
    let edges = [&node.border, &node.padding];
    let across: f64 = edges.iter().map(|edge| edge.left + edge.right).sum();
    let (start, width) = bar.span.unwrap_or((0.0, node.width - across));
    BoxArea {
        x: from_left(node, start, width, bar.rtl),
        y: node.border.top + node.padding.top + bar.top,
        width,
        height: bar.thickness,
    }
}

fn sign_in(node: &BoxNode, sign: &Sign, rtl: bool) -> TextLineFragment {
    let y = node.border.top + node.padding.top + sign.top;
    TextLineFragment {
        line: 0,
        text: sign.text.clone(),
        node_id: None,
        list_marker: false,
        right_to_left: rtl,
        marker_symbol: None,
        turn: None,
        squeeze: None,
        glyphs: sign.glyphs.clone(),
        x: from_left(node, sign.start, sign.width, rtl),
        y,
        width: sign.width,
        height: sign.ascent + sign.descent,
        baseline: y + sign.ascent,
        style: sign.style.clone(),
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
