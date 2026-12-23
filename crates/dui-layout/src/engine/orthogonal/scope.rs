//! Which boxes are laid out in a vertical writing mode here, and which boxes inside them have
//! a writing mode of their own.

use super::{replaced, transpose, turn::Flow};
use crate::engine::element_style::default_display;
use dui_core::source_model as sm;

use sm::StyleProperty as P;

/// Elements whose content is not the boxes of their children: replaced content, and controls.
const REPLACED: [&str; 14] = [
    "img", "svg", "video", "canvas", "iframe", "object", "embed", "input", "textarea", "select",
    "button", "progress", "meter", "audio",
];

const BLOCK_LEVEL: [&str; 5] = ["block", "flow-root", "flex", "grid", "list-item"];
const INLINE_LEVEL: [&str; 4] = ["inline", "inline-block", "inline-flex", "inline-grid"];

/// The writing mode of an element: `Some(None)` is horizontal-tb and `None` unproven.
pub(super) fn mode(element: &sm::Element, parent: Option<Flow>) -> Option<Option<Flow>> {
    if element
        .unmodeled_style
        .iter()
        .any(|style| style.css_property.contains("writing-mode"))
    {
        return None;
    }
    let Some(declaration) = element
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == P::WritingMode)
    else {
        return Some(parent);
    };
    if declaration.when.is_some() {
        return None;
    }
    match &declaration.value {
        sm::StyleValue::Keyword { value } => match value.as_str() {
            "horizontal-tb" | "initial" => Some(None),
            "inherit" => Some(parent),
            other => Flow::from_keyword(other).map(Some),
        },
        _ => None,
    }
}

fn display(element: &sm::Element) -> &str {
    transpose::keyword(element, P::Display).unwrap_or_else(|| default_display(&element.tag))
}

pub(super) fn block_level(element: &sm::Element) -> bool {
    BLOCK_LEVEL.contains(&display(element))
}

pub(super) fn is_replaced(element: &sm::Element) -> bool {
    REPLACED
        .iter()
        .any(|tag| element.tag.eq_ignore_ascii_case(tag))
}

/// The display of a box whose writing mode is not its parent's: a block container starts a
/// block formatting context of its own, and an inline box is an inline-block
/// (CSS Writing Modes 4 §3.2). `None` for a box that is not laid out here.
pub(super) fn independent_display(element: &sm::Element) -> Option<&str> {
    match display(element) {
        "block" => Some("flow-root"),
        "inline" => Some("inline-block"),
        other => (BLOCK_LEVEL.contains(&other) || INLINE_LEVEL.contains(&other)).then_some(other),
    }
}

/// Whether the subtree of `element`, whose writing mode is `flow`, is laid out here: every
/// writing mode in it is proven, its replaced elements can be turned, and a box with another
/// writing mode is a block or an inline box.
pub(super) fn laid_out_here(element: &sm::Element, flow: Flow) -> bool {
    if is_replaced(element) {
        return replaced::turns(element);
    }
    element.children.iter().all(|child| match child {
        sm::Node::Element(child) if is_replaced(child) => {
            mode(child, Some(flow)).is_some() && replaced::turns(child)
        }
        sm::Node::Element(child) => match mode(child, Some(flow)) {
            // A horizontal box lays its contents out as any page does.
            Some(None) => independent_display(child).is_some(),
            Some(Some(own)) => {
                (own == flow || independent_display(child).is_some()) && laid_out_here(child, own)
            }
            None => false,
        },
        sm::Node::Text(_) => true,
        // Nodes the expansion leaves unexpanded have no proven boxes to turn.
        sm::Node::Fragment(_)
        | sm::Node::Layer(_)
        | sm::Node::Instance(_)
        | sm::Node::Branch(_)
        | sm::Node::List(_)
        | sm::Node::Outlet(_)
        | sm::Node::RenderFunction(_)
        | sm::Node::Invoke(_)
        | sm::Node::CreateElement(_)
        | sm::Node::Placeholder(_) => false,
    })
}
