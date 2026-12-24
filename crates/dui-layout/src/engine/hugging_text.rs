//! A text as wide as its longest line (`textWidthBasis: longest-line`) that got less room than
//! it wants in a row.
//!
//! Flex layout gives such an item the room that is left, and its lines, which break or end in
//! an ellipsis, may need less. A stack of SwiftUI or a `Row` of Flutter asks the text for its
//! size in that room and puts the next item right after it. So the text takes the width of its
//! longest line, and the row is laid out again.

use super::{
    native_sizes::{append, own},
    output::BoxNode,
    text_width_rounding,
};
use dui_core::source_model as sm;
use sm::StyleProperty as P;

/// A width that differs less is the same.
const EQUAL: f64 = 1e-3;

/// The words that descendants take from the elements around them.
#[derive(Clone, Copy, Default)]
struct Inherited {
    hugs: bool,
    /// What a width is rounded up to.
    unit: Option<f64>,
}

fn keyword(element: &sm::Element, property: P) -> Option<&str> {
    match own(element, property)? {
        sm::StyleValue::Keyword { value } => Some(value),
        _ => None,
    }
}

impl Inherited {
    fn within(self, element: &sm::Element, pixel: f64) -> Self {
        let set = |property| keyword(element, property).filter(|word| *word != "inherit");
        Self {
            hugs: set(P::TextWidthBasis).map_or(self.hugs, |basis| basis == "longest-line"),
            unit: match set(P::TextWidthRounding) {
                Some("device-pixel") => Some(pixel),
                Some("whole") => Some(1.0),
                Some(_) => None,
                None => self.unit,
            },
        }
    }
}

/// Whether the children stand in a row. A direction alone makes a box a stack, as the ones of
/// the native toolkits are.
fn is_row(element: &sm::Element) -> bool {
    let along = |direction: &str| direction.starts_with("row");
    let direction = keyword(element, P::Direction).map(along);
    match keyword(element, P::Display) {
        Some("flex" | "inline-flex") => direction.unwrap_or(true),
        Some(_) => false,
        None => direction.unwrap_or(false),
    }
}

/// The width of the longest line, with the edges of the box.
fn hugged(laid: &BoxNode, unit: Option<f64>) -> Option<f64> {
    let last = laid.text_lines.iter().map(|part| part.line).max()?;
    let longest = (0..=last)
        .map(|line| {
            let parts = laid.text_lines.iter().filter(|part| part.line == line);
            let (start, end) = parts.fold((f64::MAX, f64::MIN), |(start, end), part| {
                (start.min(part.x), end.max(part.x + part.width))
            });
            (end - start).max(0.0)
        })
        .fold(0.0, f64::max);
    let edges = laid.border.left + laid.border.right + laid.padding.left + laid.padding.right;
    Some(edges + unit.map_or(longest, |unit| text_width_rounding::up(longest, unit)))
}

/// Limits every such text to its longest line, and tells whether there was one to limit.
/// `pixel` is the size of a pixel of the screen.
pub(super) fn limit(node: &mut sm::Node, laid: &BoxNode, pixel: f64) -> bool {
    limit_within(node, laid, pixel, Inherited::default(), false)
}

fn limit_within(
    node: &mut sm::Node,
    laid: &BoxNode,
    pixel: f64,
    around: Inherited,
    item: bool,
) -> bool {
    let sm::Node::Element(element) = &*node else {
        return false;
    };
    let words = around.within(element, pixel);
    let row = is_row(element);
    let grows =
        matches!(own(element, P::Grow), Some(sm::StyleValue::Number { value }) if *value > 0.0);
    let sized = grows || own(element, P::Width).is_some();
    let mut limited = false;
    if item
        && words.hugs
        && !sized
        && let Some(width) = hugged(laid, words.unit)
        && width + EQUAL < laid.width
    {
        let most = sm::StyleValue::Length {
            value: width,
            unit: sm::LengthUnit::Px,
        };
        let sizing = sm::StyleValue::Keyword {
            value: "border-box".to_owned(),
        };
        append(node, vec![(P::BoxSizing, sizing), (P::MaxWidth, most)]);
        limited = true;
    }
    for child in node.children_mut() {
        if let Some(laid) = laid.children.iter().find(|laid| laid.id == child.id()) {
            limited |= limit_within(child, laid, pixel, words, row);
        }
    }
    limited
}

/// Whether a text of the tree is as wide as its longest line.
pub(super) fn applies(node: &sm::Node) -> bool {
    matches!(node, sm::Node::Element(element)
        if keyword(element, P::TextWidthBasis) == Some("longest-line"))
}
