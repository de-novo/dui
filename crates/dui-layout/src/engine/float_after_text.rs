//! A float that follows text on the same line, such as the link at the end of a card title.
//!
//! CSS 2.1 §9.5.1: the top of a float may not be above the line box of the content before it,
//! so it stands beside that line when both fit, and a left float moves the line. The solver
//! places a float under the block that holds the text. For text of one line the place is the
//! same as that of a float before the text, so the solver gets the two in that order.

use super::{
    output::{BoxNode, LayoutError, LayoutFacts, NodeLayoutFacts},
    tree_build::builder::Builder,
};
use std::collections::BTreeMap;
use taffy::NodeId;

/// How much wider than its room a line may be by the noise of sums.
const NOISE: f64 = 0.01;

/// Put each float beside the line before it if it fits there. `true` if one was moved.
pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: &BoxNode,
    facts: &LayoutFacts,
) -> Result<bool, LayoutError> {
    let mut moves = Vec::new();
    collect(root, facts, &mut moves);
    if moves.is_empty() {
        return Ok(false);
    }
    let nodes: BTreeMap<String, NodeId> = builder
        .records
        .iter()
        .map(|record| (record.model_id.clone(), record.taffy))
        .collect();
    let mut moved = false;
    for (text, float) in moves {
        let (Some(&text), Some(&float)) = (nodes.get(text), nodes.get(float)) else {
            continue;
        };
        let Some(parent) = builder.tree.parent(text) else {
            continue;
        };
        let mut children = builder.tree.children(parent)?;
        let place = |node| children.iter().position(|child| *child == node);
        if let (Some(to), Some(from)) = (place(text), place(float))
            && to < from
        {
            children[to..=from].rotate_right(1);
            builder.tree.set_children(parent, &children)?;
            moved = true;
        }
    }
    Ok(moved)
}

fn floats(fact: &NodeLayoutFacts) -> bool {
    fact.float.is_some() && !matches!(fact.position.as_deref(), Some("absolute" | "fixed"))
}

/// The text and the float of each pair, in the order of the floats.
fn collect<'a>(node: &'a BoxNode, facts: &LayoutFacts, moves: &mut Vec<(&'a str, &'a str)>) {
    let display = facts.get(&node.id).and_then(|fact| fact.display.as_deref());
    if !matches!(
        display,
        Some("flex" | "inline-flex" | "grid" | "inline-grid")
    ) {
        // The text and the room that is left on its line.
        let mut line: Option<(&BoxNode, f64)> = None;
        for child in &node.children {
            let fact = facts.get(&child.id);
            if let Some(fact) = fact.filter(|fact| floats(fact)) {
                let width = child.width + fact.margin.left + fact.margin.right;
                match &mut line {
                    Some((text, room)) if width <= *room + NOISE && child.y > text.y => {
                        *room -= width;
                        moves.push((&text.id, &child.id));
                    }
                    // A float after one that found no place stands no higher than it.
                    Some(_) | None => line = None,
                }
            } else {
                line = (child.kind == "anonymous-block")
                    .then(|| Some((child, child.width - only_line(child)?)))
                    .flatten();
            }
        }
    }
    for child in &node.children {
        collect(child, facts, moves);
    }
}

/// The width of the text of a box with one line that nothing else is on.
fn only_line(node: &BoxNode) -> Option<f64> {
    let first = node.text_lines.first()?;
    let end = |line: &super::output::TextLineFragment| line.x + line.width;
    (node.children.is_empty() && node.text_lines.iter().all(|line| line.line == first.line)).then(
        || {
            let start = node.text_lines.iter().map(|line| line.x);
            node.text_lines.iter().map(end).fold(0.0, f64::max)
                - start.fold(f64::INFINITY, f64::min)
        },
    )
}
