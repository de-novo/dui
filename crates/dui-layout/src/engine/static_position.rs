//! The static position of an absolutely positioned box met after inline content (CSS 2.1
//! §10.3.7, §10.6.4): where its hypothetical box would have been had it been static. An
//! inline-level box would have sat on its line at that point; a block-level one would have
//! started a block below that line at the start edge.

use super::{BoxNode, ComputedStyle, LayoutEnvironment, keyword, translate_box_node};
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// The character that holds the box's place in the line. It has no advance and is
/// invisible to white space collapsing, like an inline box edge.
pub(super) const PLACEHOLDER: char = '\u{fdd0}';

/// What the hypothetical box needs: which axes take the static position, whether the box
/// was block-level before it was positioned, and its margins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hypothetical {
    horizontal: bool,
    vertical: bool,
    block_level: bool,
    margin_left: f64,
    margin_top: f64,
}

impl Hypothetical {
    /// `None` when neither axis uses the static position, or when a margin, the
    /// direction or the original display leaves the position unproven.
    pub fn of(
        style: &ComputedStyle,
        display: &str,
        container: &ComputedStyle,
        env: LayoutEnvironment,
        font_size: f64,
    ) -> Option<Self> {
        let auto = |property| {
            style.values.get(&property).is_none_or(
                |value| matches!(value, sm::StyleValue::Keyword { value } if value == "auto"),
            )
        };
        let horizontal = auto(sm::StyleProperty::Left) && auto(sm::StyleProperty::Right);
        let vertical = auto(sm::StyleProperty::Top) && auto(sm::StyleProperty::Bottom);
        // The start edge of a right-to-left line is its right edge, which the placeholder
        // does not give.
        let rtl = |style: &ComputedStyle| {
            keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl")
        };
        if !(horizontal || vertical) || rtl(style) || rtl(container) {
            return None;
        }
        let margin = |property| match style.values.get(&property) {
            None => Some(0.0),
            Some(sm::StyleValue::Keyword { value }) if value == "auto" => Some(0.0),
            Some(value) => super::value_length_px(value, env, font_size, f64::NAN)
                .filter(|margin| margin.is_finite()),
        };
        Some(Self {
            horizontal,
            vertical,
            block_level: !super::inline_display(display),
            margin_left: margin(sm::StyleProperty::MarginStart)?,
            margin_top: margin(sm::StyleProperty::MarginTop)?,
        })
    }
}

/// A placeholder found in a laid-out line: its page position, the line's height and the
/// start of the line box's block.
#[derive(Clone, Copy, Debug)]
struct Place {
    x: f64,
    top: f64,
    height: f64,
    line_start: f64,
}

/// Whether a text fragment is a placeholder rather than text.
pub(super) fn is_placeholder(fragment: &super::TextLineFragment) -> bool {
    fragment.text.is_empty() && fragment.node_id.is_some()
}

/// Take every placeholder out of the laid-out lines, then move each box that has one to its
/// static position and drop `reason` from it.
pub(super) fn apply(root: &mut BoxNode, boxes: &BTreeMap<String, Hypothetical>, reason: &str) {
    let mut places = BTreeMap::new();
    take_places(root, &mut places);
    if !places.is_empty() {
        place(root, boxes, &places, reason);
    }
}

fn take_places(node: &mut BoxNode, places: &mut BTreeMap<String, Place>) {
    let line_start = node.x + node.border.left + node.padding.left;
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
                    top: y + fragment.y,
                    height: fragment.height,
                    line_start,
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
    reason: &str,
) {
    for child in &mut node.children {
        if let (Some(hypothetical), Some(at)) = (boxes.get(&child.id), places.get(&child.id)) {
            let (x, y) = if hypothetical.block_level {
                (at.line_start, at.top + at.height)
            } else {
                (at.x, at.top)
            };
            let dx = if hypothetical.horizontal {
                x + hypothetical.margin_left - child.x
            } else {
                0.0
            };
            let dy = if hypothetical.vertical {
                y + hypothetical.margin_top - child.y
            } else {
                0.0
            };
            *child = translate_box_node(child, dx, dy);
            if hypothetical.horizontal {
                child.unresolved.retain(|entry| entry != reason);
            }
        }
        place(child, boxes, places, reason);
    }
}
