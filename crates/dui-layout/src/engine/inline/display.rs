//! Tells inline boxes from atomic boxes and blocks.

use crate::{
    engine::{
        element_style::{compute_element_style, default_display},
        model_text::whitespace_only_text,
        style_values::{keyword, physical_float_side},
    },
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;

pub(in crate::engine) fn inline_display(display: &str) -> bool {
    matches!(
        display,
        "inline" | "inline-block" | "inline-flex" | "inline-grid" | "inline-table"
    )
}

pub(in crate::engine) fn atomic_inline_display(display: &str) -> bool {
    matches!(
        display,
        "inline-block" | "inline-flex" | "inline-grid" | "inline-table"
    )
}

/// Whether `display: contents` strips only the element's principal box. CSS Display 3
/// Appendix B makes replaced elements, most form controls and outer SVG elements compute it
/// to `none` instead; those stay on the existing hidden path.
pub(in crate::engine) fn display_contents_flattens_tag(tag: &str) -> bool {
    let tag = tag.to_ascii_lowercase();
    !matches!(
        tag.as_str(),
        "br" | "wbr"
            | "meter"
            | "progress"
            | "canvas"
            | "embed"
            | "object"
            | "audio"
            | "iframe"
            | "img"
            | "video"
            | "frame"
            | "frameset"
            | "input"
            | "textarea"
            | "select"
            | "svg"
    )
}

/// An element whose box is replaced by its children in the surrounding formatting context.
pub(super) fn boxless(element: &sm::Element, display: &str) -> bool {
    display == "contents" && display_contents_flattens_tag(&element.tag)
}

/// Whether a child of a display-contents element can be hoisted without joining the
/// surrounding inline formatting context. Block-level and out-of-flow boxes keep the same
/// ordering and containing-block behavior when they become siblings of the contents element.
/// Inline content needs inline-run splicing and is handled separately/conservatively.
pub(in crate::engine) fn contents_child_hoists_as_independent_box(
    node: &sm::Node,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> bool {
    match node {
        sm::Node::Text(_) => whitespace_only_text(node),
        sm::Node::Fragment(fragment) => fragment
            .children
            .iter()
            .all(|child| contents_child_hoists_as_independent_box(child, inherited, env)),
        sm::Node::Element(element) => {
            let (style, display) = element_inline_display(element, inherited, env);
            if display == "none" {
                return true;
            }
            if display == "contents" {
                return !display_contents_flattens_tag(&element.tag)
                    || element
                        .visual_children()
                        .iter()
                        .all(|child| contents_child_hoists_as_independent_box(child, &style, env));
            }
            matches!(
                keyword(&style.values, sm::StyleProperty::Position),
                Some("absolute" | "fixed")
            ) || !inline_display(&display)
        }
        _ => true,
    }
}

pub(super) fn flow_break(element: &sm::Element, style: &ComputedStyle, display: &str) -> bool {
    element.tag.eq_ignore_ascii_case("br")
        && element.visual_children().is_empty()
        && matches!(display, "inline" | "block" | "none")
        && physical_float_side(style).is_none()
        && !matches!(
            keyword(&style.values, sm::StyleProperty::Position),
            Some("absolute" | "fixed")
        )
}

pub(in crate::engine) fn element_inline_display(
    element: &sm::Element,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> (ComputedStyle, String) {
    let style = compute_element_style(element, inherited, env);
    let display = keyword(&style.values, sm::StyleProperty::Display)
        .unwrap_or_else(|| default_display(&element.tag))
        .to_owned();
    // Keep both sides in the same inline context. The line builder
    // emits a hard break for a visible br and nothing for a hidden one.
    if flow_break(element, &style, &display) {
        return (style, "inline".to_owned());
    }
    let blockified = !matches!(display.as_str(), "none" | "contents")
        && physical_float_side(&style).is_some()
        && !matches!(
            keyword(&style.values, sm::StyleProperty::Position),
            Some("absolute" | "fixed")
        );
    (
        style,
        if blockified {
            "block".to_owned()
        } else {
            display
        },
    )
}

/// Whether an inline box's subtree holds an in-flow block-level box. Atomic inline
/// boxes establish their own formatting context, so their children do not split the
/// outer inline box (CSS 2.1 §9.2.1.1).
pub(in crate::engine) fn inline_subtree_node_has_block(
    node: &sm::Node,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> bool {
    match node {
        sm::Node::Element(child) => {
            if matches!(
                child.tag.as_str(),
                "circle" | "ellipse" | "line" | "path" | "polygon" | "polyline" | "rect" | "use"
            ) {
                return true;
            }
            let (child_style, display) = element_inline_display(child, inherited, env);
            if display == "none" {
                return false;
            }
            if boxless(child, &display) {
                return inline_subtree_has_block(child, &child_style, env);
            }
            if inline_display(&display) {
                !atomic_inline_display(&display)
                    && !inline_replaced_element(child)
                    && inline_subtree_has_block(child, &child_style, env)
            } else {
                !matches!(
                    keyword(&child_style.values, sm::StyleProperty::Position),
                    Some("absolute" | "fixed")
                )
            }
        }
        sm::Node::Fragment(fragment) => fragment
            .children
            .iter()
            .any(|child| inline_subtree_node_has_block(child, inherited, env)),
        _ => false,
    }
}

pub(super) fn inline_subtree_has_block(
    element: &sm::Element,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> bool {
    element
        .visual_children()
        .iter()
        .any(|child| inline_subtree_node_has_block(child, inherited, env))
}

/// Replaced elements that can sit in an inline formatting context as atomic boxes sized
/// from their natural dimensions and CSS sizes (HTML §15.4.1, CSS 2.1 §10.3.2).
pub(in crate::engine) fn inline_replaced_element(element: &sm::Element) -> bool {
    // The contents of a control and the fallback of an embedded document are not boxes of
    // the page.
    match element.tag.as_str() {
        "img" | "canvas" | "svg" | "input" | "textarea" | "select" | "iframe" | "video"
        | "audio" | "embed" | "progress" | "meter" => true,
        "object" | "button" => element.visual_children().is_empty(),
        _ => false,
    }
}

/// Whether an element below `element` is positioned `absolute` (with `absolute`) or `fixed`.
pub(super) fn has_positioned_descendant(element: &sm::Element, absolute: bool) -> bool {
    let children = element.visual_children().iter();
    children
        .filter_map(|child| {
            if let sm::Node::Element(child) = child {
                Some(child)
            } else {
                None
            }
        })
        .any(|child| {
            child.style.iter().any(|declaration| {
                declaration.property == sm::StyleProperty::Position
                    && matches!(
                        &declaration.value,
                        sm::StyleValue::Keyword { value }
                            if value == "fixed" || (absolute && value == "absolute")
                    )
            }) || has_positioned_descendant(child, absolute)
        })
}

/// Append an inline-level replaced element as one atomic inline box (U+FFFC stands for
/// the object in the line-breaking text). A size that cannot be proven stays a zero box
/// marked unresolved; it is never silently dropped.
pub(in crate::engine) fn block_level_display(display: &str) -> bool {
    matches!(display, "block" | "flow-root")
}
