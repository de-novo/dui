//! The boxes in the lines of a `vertical-lr` subtree, mirrored within their line.
//!
//! Lines stack left to right there while the glyph tops still face right, so the over side of
//! a line is its block-end side (CSS Writing Modes 4 §6.4). The logical layout puts the over
//! side at the top of each line. What a line holds is therefore mirrored in it before the
//! subtree is turned: the content area of an inline box and the margin box of an atomic one.
//! Edges and margins keep their physical side. ([`super::place`] mirrors the text.)

use super::{transpose::Facts, turn::Flow};
use crate::{BoxNode, InlineBoxFragment, LayoutFacts, engine::tree_shift::translate_tree};
use std::collections::BTreeMap;

/// The top and bottom of each line, in the coordinates of the subtree.
type Lines = BTreeMap<usize, (f64, f64)>;

/// Mirrors the lines of `node`, which is in a box of the writing mode `around`, and of every
/// box in it.
pub(super) fn apply(node: &mut BoxNode, around: Flow, transposed: &Facts, facts: &LayoutFacts) {
    // An anonymous box has the writing mode around it.
    let flow = transposed.flow_inside(&node.id).unwrap_or(around);
    if flow.mirrors_lines() {
        let boxes = Boxes {
            lines: lines(node),
            transposed,
            facts,
        };
        boxes.mirror(&mut node.children);
    }
    for child in &mut node.children {
        apply(child, flow, transposed, facts);
    }
}

fn lines(node: &BoxNode) -> Lines {
    let mut out = Lines::new();
    for part in &node.text_lines {
        let (top, bottom) = (node.y + part.y, node.y + part.y + part.height);
        out.entry(part.line)
            .and_modify(|line| *line = (line.0.min(top), line.1.max(bottom)))
            .or_insert((top, bottom));
    }
    out
}

struct Boxes<'a> {
    lines: Lines,
    transposed: &'a Facts,
    facts: &'a LayoutFacts,
}

impl Boxes<'_> {
    fn mirror(&self, children: &mut [BoxNode]) {
        for child in children {
            if !child.inline_fragments.is_empty() {
                self.mirror_inline(child);
                self.mirror(&mut child.children);
            } else if self.on_line(child) {
                self.mirror_atomic(child);
            }
        }
    }

    fn on_line(&self, child: &BoxNode) -> bool {
        self.facts.get(&child.id).is_some_and(|fact| {
            fact.float.is_none() && !matches!(fact.position.as_deref(), Some("absolute" | "fixed"))
        })
    }

    fn mirror_inline(&self, node: &mut BoxNode) {
        let (above, below) = (
            node.border.top + node.padding.top,
            node.border.bottom + node.padding.bottom,
        );
        for part in &mut node.inline_fragments {
            if let Some(&line) = self.lines.get(&part.line) {
                let content = (
                    node.y + part.y + above,
                    node.y + part.y + part.height - below,
                );
                part.y = mirrored(content, line) - above - node.y;
            }
        }
        enclose(node);
    }

    /// An atomic box is on the line that holds its middle.
    fn mirror_atomic(&self, node: &mut BoxNode) {
        // Text combined into one cell is an inline box around it.
        let combined = self.transposed.combined.contains(&node.id);
        let (above, below) = if combined {
            (
                -node.border.top - node.padding.top,
                -node.border.bottom - node.padding.bottom,
            )
        } else {
            self.facts
                .get(&node.id)
                .map_or((0.0, 0.0), |fact| fact.turning.line_margins)
        };
        let area = (node.y - above, node.y + node.height + below);
        let middle = f64::midpoint(area.0, area.1);
        let line = self
            .lines
            .values()
            .find(|(top, bottom)| *top <= middle && middle <= *bottom);
        if let Some(&line) = line {
            let y = mirrored(area, line) + above;
            translate_tree(node, 0.0, y - node.y);
        }
    }
}

/// The top of the area `top..bottom` once it is mirrored in its line.
fn mirrored((_, bottom): (f64, f64), line: (f64, f64)) -> f64 {
    line.0 + line.1 - bottom
}

/// Makes the box the smallest one around its parts again, which are relative to it.
fn enclose(node: &mut BoxNode) {
    let ends = |end: fn(&InlineBoxFragment) -> f64| node.inline_fragments.iter().map(end);
    let top = ends(|part| part.y).fold(f64::INFINITY, f64::min);
    let bottom = ends(|part| part.y + part.height).fold(f64::NEG_INFINITY, f64::max);
    for part in &mut node.inline_fragments {
        part.y -= top;
    }
    node.y += top;
    node.height = bottom - top;
}
