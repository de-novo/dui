//! The boxes and text lines of a vertical subtree's logical layout, turned into the
//! physical frame ([`super::turn`]).
//!
//! Text that does not stand upright keeps its horizontal shaping and gets the quarter turn
//! it is painted with. An upright character gets a cell of its own along the line, its
//! advance centered on the middle of the line, where the central baseline of a vertical
//! line is (CSS Writing Modes 4 §4.2).

use super::advance::UprightAdvances;
use super::transpose::Facts;
use super::turn::{Flow, Frame, Rect, Side};
use super::upright::{self, Glyphs};
use super::{combine, mirror};
use crate::engine::{atomic_baseline::is_line_mark, tree_shift::translate_box_node};
use crate::measure::{TextMeasurer, UprightForm};
use crate::{BoxNode, InlineBoxFragment, LayoutFacts, NodeLayoutFacts, TextLineFragment};
use std::collections::BTreeMap;

const ELLIPSIS: &str = "writingMode: an overflow ellipsis in a vertical writing mode is not drawn";
const TABLE_BORDERS: &str =
    "writingMode: collapsed table borders in a vertical writing mode are not drawn";
const GAPS: &str = "writingMode: gap decorations in a vertical writing mode are not drawn";
const RTL_UPRIGHT: &str =
    "writingMode: upright characters in a right-to-left run of a vertical line are drawn turned";
const MARKER: &str = "writingMode: a list marker in a vertical writing mode is not drawn";

/// The subtree of the logical layout `root`, in the physical frame of `root` with its border
/// box at 0,0.
pub(super) fn turn(
    mut root: BoxNode,
    flow: Flow,
    (transposed, facts): (&Facts, &LayoutFacts),
    measurer: &mut UprightAdvances<'_>,
) -> BoxNode {
    combine::fit_cells(&mut root, transposed, measurer);
    mirror::apply(&mut root, flow, transposed, facts);
    let around = Place {
        frame: Frame {
            flow,
            width: root.width,
            height: root.height,
        },
        logical: (root.x, root.y),
        physical: (0.0, 0.0),
    };
    Turner { transposed, facts }.turn(&root, around, measurer)
}

/// The box that places the boxes in it: its frame, and where its border box is in the
/// logical and in the turned subtree.
#[derive(Clone, Copy)]
struct Place {
    frame: Frame,
    logical: (f64, f64),
    physical: (f64, f64),
}

struct Turner<'a> {
    transposed: &'a Facts,
    facts: &'a LayoutFacts,
}

impl Turner<'_> {
    fn turn(&self, node: &BoxNode, around: Place, measurer: &mut UprightAdvances<'_>) -> BoxNode {
        let (x, y, width, height) = around.frame.rect((
            node.x - around.logical.0,
            node.y - around.logical.1,
            node.width,
            node.height,
        ));
        let (x, y) = (x + around.physical.0, y + around.physical.1);
        if let Some(upright) = self
            .facts
            .get(&node.id)
            .and_then(|fact| fact.turning.upright.as_ref())
        {
            return self.stand(node, &upright.tree, (x, y));
        }
        let own = Frame {
            // An anonymous box has the writing mode around it.
            flow: self
                .transposed
                .flow_inside(&node.id)
                .unwrap_or(around.frame.flow),
            width: node.width,
            height: node.height,
        };
        // A box with a writing mode of its own places its contents from its own block-start.
        let inside = if own.flow == around.frame.flow {
            around
        } else {
            Place {
                frame: own,
                logical: (node.x, node.y),
                physical: (x, y),
            }
        };
        let mut out = node.clone();
        (out.x, out.y, out.width, out.height) = (x, y, width, height);
        out.border = own.edges(node.border);
        out.padding = own.edges(node.padding);
        out.scrollbar = own.edges(node.scrollbar);
        out.transform = None;
        out.children = node
            .children
            .iter()
            .map(|child| self.turn(child, inside, measurer))
            .collect();
        out.text_lines = if self.transposed.combined.contains(&node.id) {
            combine::cell(node, (own, out.height), measurer)
        } else {
            Lines::new(node, own, self.transposed).turn(&mut out.unresolved, measurer)
        };
        self.report(&mut out);
        for fragment in &mut out.inline_fragments {
            turn_inline_fragment(fragment, own);
        }
        drop_undrawn(&mut out);
        out
    }

    /// The physical boxes of a horizontal box where its shell is.
    fn stand(&self, shell: &BoxNode, tree: &BoxNode, (x, y): (f64, f64)) -> BoxNode {
        let mut out = translate_box_node(tree, x, y);
        for reason in &shell.unresolved {
            push_once(&mut out.unresolved, reason);
        }
        self.report(&mut out);
        out
    }

    fn report(&self, out: &mut BoxNode) {
        for reason in self.transposed.reports.get(&out.id).into_iter().flatten() {
            push_once(&mut out.unresolved, reason);
        }
    }
}

/// The part of an inline box on one line. The ends it is cut at are those of the line.
fn turn_inline_fragment(part: &mut InlineBoxFragment, own: Frame) {
    (part.x, part.y, part.width, part.height) = own.rect((part.x, part.y, part.width, part.height));
    let (start, end) = (part.cut_left, part.cut_right);
    (part.cut_left, part.cut_right) = (false, false);
    (part.cut_top, part.cut_bottom) = if own.flow.logical(Side::Top) == Side::Left {
        (start, end)
    } else {
        (end, start)
    };
}

/// What has no turned form yet is reported and left out.
fn drop_undrawn(out: &mut BoxNode) {
    if out.block_ellipsis.is_some() || !out.inline_ellipses.is_empty() {
        out.block_ellipsis = None;
        out.inline_ellipses.clear();
        push_once(&mut out.unresolved, ELLIPSIS);
    }
    if out.collapsed_borders.is_some() || out.decoration_area.is_some() {
        out.collapsed_borders = None;
        out.decoration_area = None;
        push_once(&mut out.unresolved, TABLE_BORDERS);
    }
    if !out.gaps.is_empty() {
        out.gaps.clear();
        push_once(&mut out.unresolved, GAPS);
    }
}

fn push_once(reasons: &mut Vec<String>, reason: &str) {
    if !reasons.iter().any(|known| known == reason) {
        reasons.push(reason.to_owned());
    }
}

/// The text lines of one box and the extent of each line across it.
struct Lines<'a> {
    node: &'a BoxNode,
    frame: Frame,
    facts: &'a Facts,
    extents: BTreeMap<usize, (f64, f64)>,
}

impl<'a> Lines<'a> {
    fn new(node: &'a BoxNode, frame: Frame, facts: &'a Facts) -> Self {
        let mut extents: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        for fragment in &node.text_lines {
            let bottom = fragment.y + fragment.height;
            extents
                .entry(fragment.line)
                .and_modify(|(top, end)| {
                    *top = top.min(fragment.y);
                    *end = end.max(bottom);
                })
                .or_insert((fragment.y, bottom));
        }
        Lines {
            node,
            frame,
            facts,
            extents,
        }
    }

    fn turn(
        &self,
        unresolved: &mut Vec<String>,
        measurer: &mut UprightAdvances<'_>,
    ) -> Vec<TextLineFragment> {
        let mut out = Vec::new();
        for fragment in &self.node.text_lines {
            if is_line_mark(fragment) {
                continue;
            }
            let across = Across {
                frame: self.frame,
                line: self.extents.get(&fragment.line).copied(),
            };
            if fragment.list_marker {
                push_once(unresolved, MARKER);
                continue;
            }
            let glyphs = self.glyphs(fragment);
            let runs = upright::runs(&fragment.text, glyphs);
            if runs.iter().all(|(_, upright)| !upright) {
                out.push(across.turned(fragment, fragment.x, fragment.width));
                continue;
            }
            if fragment.right_to_left {
                push_once(unresolved, RTL_UPRIGHT);
                out.push(across.turned(fragment, fragment.x, fragment.width));
                continue;
            }
            out.extend(across.split(fragment, &runs, measurer));
        }
        out
    }

    fn glyphs(&self, fragment: &TextLineFragment) -> Glyphs {
        let owner = fragment.node_id.as_deref().unwrap_or(&self.node.id);
        self.facts
            .glyphs
            .get(owner)
            .or_else(|| self.facts.glyphs.get(&self.node.id))
            .copied()
            .unwrap_or(if self.frame.flow.sideways() {
                Glyphs::Sideways
            } else {
                Glyphs::Mixed
            })
    }
}

/// Where one line is across the box: its logical top and bottom.
struct Across {
    frame: Frame,
    line: Option<(f64, f64)>,
}

impl Across {
    /// The physical x of a logical block-axis coordinate inside the line. A `vertical-lr`
    /// line keeps its glyph tops to the right, so its content is mirrored within it.
    fn x(&self, v: f64) -> f64 {
        match self.line {
            Some((top, bottom)) if self.frame.flow.mirrors_lines() => {
                self.frame.x_of(top + bottom - v)
            }
            Some(_) | None => self.frame.x_of(v),
        }
    }

    /// The physical rectangle of a logical one on this line.
    fn rect(&self, (x, y, width, height): Rect) -> Rect {
        let left = self.x(y).min(self.x(y + height));
        let top = self.frame.y_of(x).min(self.frame.y_of(x + width));
        (left, top, height, width)
    }

    /// The part `x .. x + width` of the fragment, turned with the line.
    fn turned(&self, fragment: &TextLineFragment, x: f64, width: f64) -> TextLineFragment {
        let mut out = fragment.clone();
        (out.x, out.y, out.width, out.height) = self.rect((x, fragment.y, width, fragment.height));
        out.baseline = self.x(fragment.baseline);
        out.turn = Some(self.frame.flow.glyph_turn());
        out
    }

    /// One upright character in the cell `x .. x + length` of the line, with its horizontal
    /// advance `advance` centred on the middle of the text across the line.
    fn upright(
        &self,
        fragment: &TextLineFragment,
        (x, length): (f64, f64),
        advance: f64,
        (ascent, descent): (f64, f64),
    ) -> TextLineFragment {
        let mut out = fragment.clone();
        let center = self.x(central(fragment, (ascent, descent)));
        let (_, top, _, _) = self.rect((x, fragment.y, length, fragment.height));
        (out.x, out.y, out.width, out.height) = (center - advance / 2.0, top, advance, length);
        out.baseline = top + ascent;
        out.turn = None;
        out
    }

    /// The runs of a fragment as turned pieces and upright cells. Each run keeps its share
    /// of the fragment's advance by its measured width.
    fn split(
        &self,
        fragment: &TextLineFragment,
        runs: &[(std::ops::Range<usize>, bool)],
        measurer: &mut UprightAdvances<'_>,
    ) -> Vec<TextLineFragment> {
        // The spaces of a line are already collapsed; a prefix keeps the one it ends with.
        let mut kept = fragment.style.clone();
        kept.white_space = "pre".to_owned();
        let mut prefix = |end: usize| {
            fragment
                .text
                .get(..end)
                .map_or(0.0, |text| measurer.measure(text, &kept, None).width)
        };
        let whole = prefix(fragment.text.len());
        let scale = if whole > 0.0 {
            fragment.width / whole
        } else {
            0.0
        };
        let mut edges = Vec::with_capacity(runs.len());
        for (range, _) in runs {
            edges.push((prefix(range.start) * scale, prefix(range.end) * scale));
        }
        // The glyph stands on the font's ascent below the top of its cell.
        let metrics = measurer.rounded_metrics(&fragment.style);
        runs.iter()
            .zip(edges)
            .map(|((range, upright), (start, end))| {
                let mut piece = fragment.clone();
                piece.text = fragment
                    .text
                    .get(range.clone())
                    .unwrap_or_default()
                    .to_owned();
                let (x, width) = (fragment.x + start, end - start);
                if *upright {
                    let known = piece.text.chars().next();
                    let known = known.and_then(|ch| measurer.upright_form(ch, &piece.style));
                    piece.style = upright::in_vertical_form(&piece.style);
                    let form = known.unwrap_or_else(|| UprightForm {
                        across: measurer.sideways(&piece.text, &piece.style),
                        rise: 0.0,
                    });
                    let mut standing = self.upright(&piece, (x, width), form.across, metrics);
                    standing.baseline -= form.rise;
                    standing
                } else {
                    self.turned(&piece, x, width)
                }
            })
            .collect()
    }
}

/// The logical y of the middle of a fragment's text across its line: the middle of the
/// font's ascent and descent about the baseline the line gave it. Chrome centres upright
/// glyphs there, which is off the middle of the line when the leading is odd.
pub(super) fn central(fragment: &TextLineFragment, (ascent, descent): (f64, f64)) -> f64 {
    fragment.baseline - (ascent - descent) / 2.0
}

/// The facts of a box in the vertical subtree, with physical margins and overflow axes.
pub(super) fn turn_fact(mut fact: NodeLayoutFacts, flow: Flow) -> NodeLayoutFacts {
    let frame = Frame {
        flow,
        width: 0.0,
        height: 0.0,
    };
    fact.margin = frame.edges(fact.margin);
    std::mem::swap(&mut fact.overflow_x, &mut fact.overflow_y);
    fact
}
