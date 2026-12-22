//! `boxDecorationBreak: clone` on non-atomic inline boxes (CSS Fragmentation 3 §5.4).
//!
//! A cloned inline box draws its inline-start margin, border and padding at the start of
//! every line it is on and its inline-end border and padding at the end of every line, as
//! a whole box. Measured in Chrome 159: the start edges of a continued line count when
//! that line is broken, the end edges do not (a line may overflow by them), and alignment
//! takes both.
//!
//! The inline layout breaks lines with the sliced edges. This pass inserts the cloned
//! edges afterwards, which gives Chrome's lines exactly when every continued line still
//! fits with its start edges in the line box: the breaker would then have chosen the
//! same break. A line that would no longer fit, a line box narrowed by a float, and
//! lines that are not aligned to the left in left-to-right text stay sliced, with the
//! reason on the box.

use super::{inline::items::InlineItem, output::BoxNode, reasons::push_unresolved_once};
use std::collections::BTreeMap;

pub(super) const REFLOW: &str = "boxDecorationBreak: the cloned start edges would move a line break, which the inline layout does not lay out yet";
pub(super) const ALIGNED: &str = "boxDecorationBreak: cloned edges on lines that are not aligned to the left edge in left-to-right text are not laid out yet";
pub(super) const FLOATS: &str =
    "boxDecorationBreak: cloned edges beside floats are not laid out yet";

const EPS: f64 = 0.0001;

/// The cloned edges of one inline box: its start margin, start border and padding, and
/// end padding and border.
#[derive(Clone, Copy)]
struct Edges {
    margin_start: f64,
    start: f64,
    end: f64,
}

/// Insert the cloned edges of the cloned inline boxes of `out`, a line container whose
/// content box starts `content_x` from its own left edge and is `width` wide.
pub(super) fn apply(
    out: &mut BoxNode,
    items: &[InlineItem],
    content_x: f64,
    width: f64,
    left_aligned: bool,
    beside_floats: bool,
) {
    let cloned: Vec<(String, Edges)> = items
        .iter()
        .filter(|item| item.clone_edges && !item.atomic)
        .map(|item| {
            (
                item.id.clone(),
                Edges {
                    margin_start: item.margin_left,
                    start: item.edges.border.left + item.edges.padding.left,
                    end: item.edges.padding.right + item.edges.border.right,
                },
            )
        })
        .filter(|(id, _)| {
            out.children
                .iter()
                .any(|child| &child.id == id && child.inline_fragments.len() > 1)
        })
        .collect();
    if cloned.is_empty() {
        return;
    }
    let reason = if !left_aligned {
        Some(ALIGNED)
    } else if beside_floats {
        Some(FLOATS)
    } else {
        None
    };
    if let Some(reason) = reason {
        for child in &mut out.children {
            if cloned.iter().any(|(id, _)| id == &child.id) {
                push_unresolved_once(&mut child.unresolved, reason);
            }
        }
        return;
    }
    let mut next = out.clone();
    for (id, edges) in &cloned {
        insert(&mut next, id, *edges);
    }
    let right = content_x + width;
    let overflows = line_ends(&next).into_iter().any(|(line, end)| {
        end > right + EPS
            && line_ends(out)
                .get(&line)
                .is_none_or(|old| *old <= right + EPS)
    });
    if overflows {
        for child in &mut out.children {
            if cloned.iter().any(|(id, _)| id == &child.id) {
                push_unresolved_once(&mut child.unresolved, REFLOW);
            }
        }
        return;
    }
    // The end edges are appended last: they do not count when lines are broken.
    for (id, edges) in &cloned {
        append_end(&mut next, id, *edges);
    }
    *out = next;
}

/// Where the content of each line ends, relative to `out`, without cloned end edges.
fn line_ends(out: &BoxNode) -> BTreeMap<usize, f64> {
    let mut ends: BTreeMap<usize, f64> = BTreeMap::new();
    let mut extend = |line: usize, end: f64| {
        ends.entry(line)
            .and_modify(|old| *old = old.max(end))
            .or_insert(end);
    };
    for fragment in &out.text_lines {
        extend(fragment.line, fragment.x + fragment.width);
    }
    for child in &out.children {
        for fragment in &child.inline_fragments {
            extend(fragment.line, child.x - out.x + fragment.x + fragment.width);
        }
    }
    ends
}

/// The vertical extent of each line, relative to `out`, from its text.
fn line_bands(out: &BoxNode) -> BTreeMap<usize, (f64, f64)> {
    let mut bands: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
    for fragment in &out.text_lines {
        bands
            .entry(fragment.line)
            .and_modify(|(top, bottom)| {
                *top = top.min(fragment.y);
                *bottom = bottom.max(fragment.y + fragment.height);
            })
            .or_insert((fragment.y, fragment.y + fragment.height));
    }
    bands
}

/// Move everything on `line` that starts at or after `from` (relative to `out`) right by
/// `shift`.
fn shift_line(out: &mut BoxNode, line: usize, from: f64, shift: f64) {
    let band = line_bands(out).get(&line).copied();
    let origin_x = out.x;
    for fragment in &mut out.text_lines {
        if fragment.line == line && fragment.x >= from - EPS {
            fragment.x += shift;
            if let Some(marker) = &mut fragment.marker_symbol {
                marker.x += shift;
            }
        }
    }
    for child in &mut out.children {
        if child.inline_fragments.is_empty() {
            // An atomic inline on the line.
            let middle = child.y - out.y + child.height / 2.0;
            let on_line = band.is_some_and(|(top, bottom)| top <= middle && middle <= bottom);
            if on_line && child.x - origin_x >= from - EPS {
                translate_box_node_in_place(child, shift);
            }
            continue;
        }
        let child_x = child.x - origin_x;
        for fragment in &mut child.inline_fragments {
            if fragment.line == line && child_x + fragment.x >= from - EPS {
                fragment.x += shift;
            }
        }
    }
}

fn translate_box_node_in_place(node: &mut BoxNode, dx: f64) {
    node.x += dx;
    for child in &mut node.children {
        translate_box_node_in_place(child, dx);
    }
}

/// Give every continued line of box `id` the box's start edges.
fn insert(out: &mut BoxNode, id: &str, edges: Edges) {
    let Some(index) = out.children.iter().position(|child| child.id == id) else {
        return;
    };
    let fragments = out.children[index].inline_fragments.clone();
    for fragment in fragments.iter().skip(1) {
        let from = out.children[index].x - out.x + fragment.x;
        shift_line(out, fragment.line, from, edges.margin_start + edges.start);
        if let Some(own) = out.children[index]
            .inline_fragments
            .iter_mut()
            .find(|own| own.line == fragment.line)
        {
            own.x -= edges.start;
            own.width += edges.start;
        }
    }
    normalize(&mut out.children[index]);
}

/// Give every line but the last of box `id` the box's end edges.
fn append_end(out: &mut BoxNode, id: &str, edges: Edges) {
    let Some(child) = out.children.iter_mut().find(|child| child.id == id) else {
        return;
    };
    let last = child.inline_fragments.len().saturating_sub(1);
    for fragment in child.inline_fragments.iter_mut().take(last) {
        fragment.width += edges.end;
    }
    normalize(child);
}

/// Make the box the union of its fragments again, with fragments relative to it.
fn normalize(node: &mut BoxNode) {
    let left = node
        .inline_fragments
        .iter()
        .map(|f| f.x)
        .fold(f64::INFINITY, f64::min);
    let right = node
        .inline_fragments
        .iter()
        .map(|f| f.x + f.width)
        .fold(f64::NEG_INFINITY, f64::max);
    if !left.is_finite() || !right.is_finite() {
        return;
    }
    for fragment in &mut node.inline_fragments {
        fragment.x -= left;
    }
    node.x += left;
    node.width = right - left;
}
