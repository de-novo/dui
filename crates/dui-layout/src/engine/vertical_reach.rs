//! What a vertical writing mode changes outside its own boxes. The engine lays out
//! horizontal-tb only (CSS Writing Modes 4 §3.1), and a vertical box reports that itself.
//! Its wrong size also sizes the auto-sized boxes around it and moves the boxes after it,
//! and a horizontal box inside a vertical container is placed along the wrong block axis.
//! Those boxes get a reason here instead of a silent position.

use super::writing_mode::WritingModeOrientation;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

const IN_VERTICAL: &str = "writingMode: this horizontal-tb box is inside a vertical writing mode, which is laid out as horizontal-tb; its position is not drawn";
const SIZE: &str = "writingMode: a vertical writing mode inside this box is laid out as horizontal-tb; its content size is not proven";
const POSITION: &str = "writingMode: a vertical writing mode before this box is laid out as horizontal-tb; its position is not proven";

/// The reason each affected element gets, by model id.
pub(super) fn reasons(
    root: &sm::Node,
    evidence: &BTreeMap<String, WritingModeOrientation>,
) -> BTreeMap<String, &'static str> {
    let mut out = BTreeMap::new();
    walk(root, WritingModeOrientation::Horizontal, evidence, &mut out);
    out
}

/// Whether the node's size, as its container sees it, is not proven.
fn walk(
    node: &sm::Node,
    parent: WritingModeOrientation,
    evidence: &BTreeMap<String, WritingModeOrientation>,
    out: &mut BTreeMap<String, &'static str>,
) -> bool {
    let sm::Node::Element(element) = node else {
        return children(node.children(), parent, evidence, out);
    };
    let own = evidence
        .get(&element.id)
        .copied()
        .unwrap_or(WritingModeOrientation::Horizontal);
    let horizontal = own == WritingModeOrientation::Horizontal;
    if horizontal && parent != WritingModeOrientation::Horizontal && !placed_by_insets(element) {
        out.entry(element.id.clone()).or_insert(IN_VERTICAL);
    }
    let inner = children(node.children(), own, evidence, out);
    let escapes = if horizontal {
        let unproven = inner && !definite(element);
        if unproven {
            out.entry(element.id.clone()).or_insert(SIZE);
        }
        unproven
    } else {
        // Only the outermost vertical box counts: the boxes inside it report themselves.
        parent == WritingModeOrientation::Horizontal && !definite(element)
    };
    escapes && !out_of_flow(element)
}

fn children(
    nodes: Vec<&sm::Node>,
    orientation: WritingModeOrientation,
    evidence: &BTreeMap<String, WritingModeOrientation>,
    out: &mut BTreeMap<String, &'static str>,
) -> bool {
    let mut escaped = false;
    for child in nodes {
        if escaped {
            mark_position(child, out);
        }
        escaped |= walk(child, orientation, evidence, out);
    }
    escaped
}

fn mark_position(node: &sm::Node, out: &mut BTreeMap<String, &'static str>) {
    match node {
        sm::Node::Element(element) => {
            if !out_of_flow(element) {
                out.entry(element.id.clone()).or_insert(POSITION);
            }
        }
        other => {
            for child in other.children() {
                mark_position(child, out);
            }
        }
    }
}

fn last(element: &sm::Element, property: sm::StyleProperty) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == property && declaration.when.is_none())
        .map(|declaration| &declaration.value)
}

fn length(element: &sm::Element, property: sm::StyleProperty) -> bool {
    matches!(last(element, property), Some(sm::StyleValue::Length { .. }))
}

/// A declared length on both axes keeps the box's size whatever its writing mode.
fn definite(element: &sm::Element) -> bool {
    length(element, sm::StyleProperty::Width) && length(element, sm::StyleProperty::Height)
}

fn out_of_flow(element: &sm::Element) -> bool {
    matches!(
        last(element, sm::StyleProperty::Position),
        Some(sm::StyleValue::Keyword { value }) if value == "absolute" || value == "fixed"
    )
}

/// An absolute box with a declared inset on both axes needs no static position.
fn placed_by_insets(element: &sm::Element) -> bool {
    let inset = |property| {
        last(element, property).is_some_and(|value| {
            !matches!(value, sm::StyleValue::Keyword { value } if value == "auto")
                && !matches!(value, sm::StyleValue::Unresolved { .. })
        })
    };
    out_of_flow(element)
        && (inset(sm::StyleProperty::Left) || inset(sm::StyleProperty::Right))
        && (inset(sm::StyleProperty::Top) || inset(sm::StyleProperty::Bottom))
}
