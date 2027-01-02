//! The static position of an absolutely positioned box met after inline content (CSS 2.1
//! §10.3.7, §10.6.4): where its hypothetical box would have been had it been static. An
//! inline-level box would have sat on its line at that point; a block-level one would have
//! started a block below that line at the start edge.

use super::{
    inline::items::{InlineChar, InlineItem, InlineSegment},
    output::BoxNode,
    style_values::keyword,
    tree_shift::translate_box_node,
};
use crate::{
    measure::TextStyle,
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// The character that holds the box's place in the line. It has no advance and is
/// invisible to white space collapsing, like an inline box edge.
pub(super) const PLACEHOLDER: char = '\u{fdd0}';

/// The reasons an axis keeps the position the block layout gave it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Reasons {
    pub left: &'static str,
    pub top: &'static str,
}

/// What the line holds before the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// Nothing yet: only the place along the line comes from it. Block layout knows the top.
    Empty,
    AfterContent,
}

/// Which axes take the static position: neither of their insets is set.
fn static_axes(style: &ComputedStyle, line: Line) -> (bool, bool) {
    let auto = |property| {
        style.values.get(&property).is_none_or(
            |value| matches!(value, sm::StyleValue::Keyword { value } if value == "auto"),
        )
    };
    (
        auto(sm::StyleProperty::Left) && auto(sm::StyleProperty::Right),
        line == Line::AfterContent
            && auto(sm::StyleProperty::Top)
            && auto(sm::StyleProperty::Bottom),
    )
}

/// The reasons to keep on the box until its place is found.
pub(super) fn unknown(
    style: &ComputedStyle,
    line: Line,
    reasons: Reasons,
) -> [Option<&'static str>; 2] {
    let (horizontal, vertical) = static_axes(style, line);
    [
        horizontal.then_some(reasons.left),
        vertical.then_some(reasons.top),
    ]
}

/// Whether the first line of a block with this style does not start at its left edge.
pub(super) fn starts_away_from_the_edge(style: &ComputedStyle) -> bool {
    let aligned = keyword(&style.values, sm::StyleProperty::TextAlign)
        .is_some_and(|align| !matches!(align, "start" | "left" | "-webkit-left" | "justify"));
    aligned || rtl(style) || style.values.contains_key(&sm::StyleProperty::TextIndent)
}

fn rtl(style: &ComputedStyle) -> bool {
    keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl")
}

/// What the hypothetical box needs: which axes take the static position, whether the box
/// was block-level before it was positioned, and its margins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hypothetical {
    horizontal: bool,
    vertical: bool,
    block_level: bool,
    /// The box starts at its right edge (CSS 2.1 §10.3.7: the direction of the box that
    /// contains the static position decides).
    rtl: bool,
    margin_left: f64,
    margin_right: f64,
    margin_top: f64,
}

/// A horizontal inset: from the left edge or from the right edge.
type Inset = (Option<f64>, Option<f64>);

impl Hypothetical {
    /// `None` when neither axis uses the static position, or when a margin leaves the
    /// position unproven.
    pub fn of(
        style: &ComputedStyle,
        display: &str,
        container: &ComputedStyle,
        env: LayoutEnvironment,
        font_size: f64,
        line: Line,
    ) -> Option<Self> {
        let (horizontal, vertical) = static_axes(style, line);
        if !(horizontal || vertical) {
            return None;
        }
        let margin = |property| match style.values.get(&property) {
            None => Some(0.0),
            Some(sm::StyleValue::Keyword { value }) if value == "auto" => Some(0.0),
            Some(value) => crate::style::value_length_px(value, env, font_size, f64::NAN)
                .filter(|margin| margin.is_finite()),
        };
        let start = margin(sm::StyleProperty::MarginStart)?;
        let end = margin(sm::StyleProperty::MarginEnd)?;
        let (margin_left, margin_right) = if rtl(style) {
            (end, start)
        } else {
            (start, end)
        };
        Some(Self {
            horizontal,
            vertical,
            block_level: !super::inline::display::inline_display(display),
            rtl: rtl(container),
            margin_left,
            margin_right,
            margin_top: margin(sm::StyleProperty::MarginTop)?,
        })
    }

    /// The inset that keeps `node` where it is when it is wider than the room it has in its
    /// containing block `holder`.
    pub fn inset_that_fits(self, node: &BoxNode, holder: &BoxNode) -> Option<Inset> {
        if !self.horizontal || self.block_level {
            return None;
        }
        let holder_left = holder.x + holder.border.left;
        let holder_right = holder.x + holder.width - holder.border.right - holder.scrollbar.right;
        let left = node.x - self.margin_left - holder_left;
        let right = holder_right - (node.x + node.width + self.margin_right);
        if self.rtl {
            (left < -0.01).then_some((None, Some(right)))
        } else {
            (right < -0.01).then_some((Some(left), None))
        }
    }
}

/// A placeholder found in a laid-out line: its page position, the line's height and the
/// edges of the line box's block.
#[derive(Clone, Copy, Debug)]
struct Place {
    x: f64,
    /// The box would run to the left from `x`: its embedding level is odd.
    leftwards: bool,
    top: f64,
    height: f64,
    line_start: f64,
    line_end: f64,
}

/// Whether a segment only keeps the place of an out-of-flow box.
pub(super) fn is_place(segment: &InlineSegment) -> bool {
    segment.text.is_empty() && segment.width == 0.0 && segment.node_id.is_some()
}

/// The node a place is of when it is not an out-of-flow box: see [`hold_strut`].
const STRUT: &str = "";

/// Whether the place of a segment is one a box is looked up by.
pub(super) fn holds_box(segment: &InlineSegment) -> bool {
    is_place(segment) && segment.node_id.as_deref() != Some(STRUT)
}

/// An inline box without content still gives its line its own font and line height (CSS 2.1
/// §10.8.1). It has no character to carry them, so it takes a place on the line where they
/// or its alignment can change the line. A line that has only such boxes has no height.
/// `around` gives the ascent and descent of the box around it.
pub(super) fn hold_strut(
    item: &InlineItem,
    index: usize,
    around: impl FnOnce() -> (f64, f64),
) -> Option<InlineChar> {
    let (over, under) = around();
    let strut = item.leading.strut(1.0);
    let changes =
        strut.0 > over || strut.1 > under || item.align != super::inline_align::Align::default();
    changes.then(|| strut_mark(item, index))
}

/// The mark that keeps the place of the element `id` in the line.
pub(super) fn place_mark(id: &str, item: Option<usize>, style: TextStyle) -> InlineChar {
    InlineChar {
        edge: Some(0.0),
        node_id: Some(id.into()),
        ..InlineChar::mark(PLACEHOLDER, item, style)
    }
}

fn strut_mark(item: &InlineItem, index: usize) -> InlineChar {
    InlineChar {
        edge: Some(0.0),
        node_id: Some(STRUT.into()),
        ..InlineChar::mark(PLACEHOLDER, Some(index), item.style.clone())
    }
}

/// Gives each inline box of a run without any content a place on a line without height. Such
/// a line does not exist for anything else (CSS 2.1 §9.4.2), but its boxes have a rectangle
/// there: a script can observe an empty `span` between two blocks.
pub(super) fn hold_boxes_without_content(items: &[InlineItem], chars: &mut Vec<InlineChar>) {
    let keeps_place = |part: &InlineChar| part.ch == PLACEHOLDER && part.node_id.is_some();
    if items.is_empty()
        || items.iter().any(|item| item.atomic)
        || !chars
            .iter()
            .all(|part| keeps_place(part) || is_empty(std::slice::from_ref(part)))
    {
        return;
    }
    chars.retain(keeps_place);
    for (index, item) in items.iter().enumerate() {
        let held = chars.iter().any(|part| part.item == Some(index))
            || items.iter().any(|inner| inner.parent == Some(index));
        if !held {
            chars.push(strut_mark(item, index));
        }
    }
}

/// Whether an inline box with these characters has no content of its own: they are white
/// space that may collapse.
pub(super) fn is_empty(chars: &[InlineChar]) -> bool {
    chars.iter().all(|part| {
        part.edge.is_none()
            && part.node_id.is_some()
            && super::inline::white_space::wrapping_space(part.ch)
            && matches!(
                part.style.white_space.as_str(),
                "normal" | "nowrap" | "pre-line"
            )
    })
}

/// Whether a text fragment is a placeholder rather than text.
pub(super) fn is_placeholder(fragment: &super::output::TextLineFragment) -> bool {
    fragment.text.is_empty() && fragment.node_id.is_some()
}

/// Take every placeholder out of the laid-out lines, then move each box that has one to its
/// static position and drop the reason of each axis from it.
pub(super) fn apply(root: &mut BoxNode, boxes: &BTreeMap<String, Hypothetical>, reasons: Reasons) {
    let mut places = BTreeMap::new();
    take_places(root, &mut places);
    if !places.is_empty() {
        place(root, boxes, &places, reasons);
    }
}

fn take_places(node: &mut BoxNode, places: &mut BTreeMap<String, Place>) {
    let line_start = node.x + node.border.left + node.padding.left;
    let line_end = node.x + node.width - node.border.right - node.padding.right;
    let (x, y) = (node.x, node.y);
    node.text_lines.retain(|fragment| {
        if !is_placeholder(fragment) {
            return true;
        }
        if let Some(id) = &fragment.node_id {
            places.insert(
                id.clone(),
                Place {
                    x: x + fragment.x,
                    leftwards: fragment.right_to_left,
                    top: y + fragment.y,
                    height: fragment.height,
                    line_start,
                    line_end,
                },
            );
        }
        false
    });
    for child in &mut node.children {
        take_places(child, places);
    }
}

fn place(
    node: &mut BoxNode,
    boxes: &BTreeMap<String, Hypothetical>,
    places: &BTreeMap<String, Place>,
    reasons: Reasons,
) {
    for child in &mut node.children {
        if let (Some(hypothetical), Some(at)) = (boxes.get(&child.id), places.get(&child.id)) {
            let block = hypothetical.block_level;
            let (start, leftwards) = match (block, hypothetical.rtl) {
                (false, _) => (at.x, at.leftwards),
                (true, false) => (at.line_start, false),
                (true, true) => (at.line_end, true),
            };
            let x = if leftwards {
                start - hypothetical.margin_right - child.width
            } else {
                start + hypothetical.margin_left
            };
            let y = at.top + if block { at.height } else { 0.0 } + hypothetical.margin_top;
            let dx = if hypothetical.horizontal {
                x - child.x
            } else {
                0.0
            };
            let dy = if hypothetical.vertical {
                y - child.y
            } else {
                0.0
            };
            *child = translate_box_node(child, dx, dy);
            child.unresolved.retain(|entry| {
                !(hypothetical.horizontal && entry == reasons.left
                    || hypothetical.vertical && entry == reasons.top)
            });
        }
        place(child, boxes, places, reasons);
    }
}
