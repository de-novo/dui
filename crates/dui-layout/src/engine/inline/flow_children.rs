//! Splits the children of a block into runs of inline content, blocks and boxes out of the flow.

use super::{
    display::{
        boxless, contents_child_hoists_as_independent_box, element_inline_display, flow_break,
        inline_display, inline_replaced_element, inline_subtree_has_block,
    },
    edges::inline_edges_take_space,
};
use crate::{
    engine::{
        element_style::replaced_element_tag,
        model_text::{node_text, whitespace_only_text},
        style_values::{keyword, non_percent_style_length_px},
        text_style::{effective_line_height, text_style},
    },
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;

#[derive(Clone)]
pub(in crate::engine) struct FlowInlineNode<'n> {
    pub(in crate::engine) node: &'n sm::Node,
    pub(in crate::engine) inherited: ComputedStyle,
}

pub(in crate::engine) enum FlowChild<'n> {
    Inline(FlowInlineNode<'n>),
    /// An absolutely positioned or fixed box. It takes no part in the flow, so the inline
    /// content on both sides of it still shares one line (CSS 2.1 §9.3.1).
    OutOfFlow(FlowInlineNode<'n>),
    /// `display: none`: it keeps a record without a size and leaves the line around it whole.
    Hidden(FlowInlineNode<'n>),
    Block {
        node: &'n sm::Node,
        inherited: ComputedStyle,
    },
}

// CSS 2.1 §9.4.2, §10.3.9. A sole full-line inline block is atomic to
// its parent, but its own text still wraps in the allocated content box.
// Give it a layout node so the intrinsic pass and final pass use the same
// child tree. Keep mixed lines and baseline-dependent items in the line
// formatter. The middle-aligned box must cover the parent's line strut.
pub(in crate::engine) fn fills_inline_line(
    children: &[sm::Node],
    parent: &ComputedStyle,
    env: LayoutEnvironment,
) -> bool {
    use sm::StyleProperty as P;
    let [sm::Node::Element(item)] = children else {
        return false;
    };
    if replaced_element_tag(&item.tag)
        || !item.style.iter().any(|d| d.property == P::Width)
        || !item
            .children
            .iter()
            .any(|node| !node_text(node).trim().is_empty())
    {
        return false;
    }
    let (style, display) = element_inline_display(item, parent, env);
    let values = &style.values;
    if display != "inline-block"
        || keyword(values, P::BoxSizing) != Some("border-box")
        || keyword(values, P::VerticalAlign) != Some("middle")
        || !matches!(
            keyword(values, P::Position),
            None | Some("static" | "relative")
        )
        || !matches!(
            values.get(&P::Width),
            Some(sm::StyleValue::Length {
                value: 100.0,
                unit: sm::LengthUnit::Percent
            })
        )
        || [
            P::MaxWidth,
            P::MinWidth,
            P::Height,
            P::MaxHeight,
            P::AspectRatio,
        ]
        .iter()
        .any(|p| values.contains_key(p))
        || [P::MarginStart, P::MarginEnd, P::MarginTop, P::MarginBottom]
            .iter()
            .any(|p| {
                !matches!(
                    values.get(p),
                    None | Some(sm::StyleValue::Length { value: 0.0, .. })
                )
            })
        || !item.children.iter().all(|n| inline_level(n, &style, env))
    {
        return false;
    }
    let outer = text_style(parent, env);
    let inner = text_style(&style, env);
    // Match inline_entries_line_height: a single middle-aligned item
    // fills the line if its extent already covers the line-height floor.
    outer.line_height.is_some()
        && inner.line_height.is_some()
        && effective_line_height(&inner)
            + [P::PaddingTop, P::PaddingBottom]
                .into_iter()
                .filter_map(|p| non_percent_style_length_px(values.get(&p), env, inner.font.size))
                .sum::<f64>()
            >= effective_line_height(&outer)
}

/// Absolutely positioned and fixed boxes inside an inline node whose containing block is
/// outside it. A positioned inline box is itself the containing block of its descendants,
/// and an atomic inline box lays out its own contents.
pub(in crate::engine) fn escaping_out_of_flow<'n>(
    node: &'n sm::Node,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
    out: &mut Vec<FlowInlineNode<'n>>,
) {
    match node {
        sm::Node::Element(element) => {
            let (style, display) = element_inline_display(element, inherited, env);
            if display == "none" {
                return;
            }
            if boxless(element, &display) {
                for child in element.visual_children() {
                    escaping_out_of_flow(child, &style, env, out);
                }
                return;
            }
            match keyword(&style.values, sm::StyleProperty::Position) {
                Some("absolute" | "fixed") => {
                    out.push(FlowInlineNode {
                        node,
                        inherited: inherited.clone(),
                    });
                    return;
                }
                Some("relative" | "sticky") => return,
                _ => {}
            }
            if display != "inline" || inline_replaced_element(element) {
                return;
            }
            for child in element.visual_children() {
                escaping_out_of_flow(child, &style, env, out);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &fragment.children {
                escaping_out_of_flow(child, inherited, env, out);
            }
        }
        _ => {}
    }
}

/// Whether every node belongs to one inline formatting context and no box in it has to be
/// positioned by the block container instead.
pub(in crate::engine) fn inline_only(
    nodes: &[sm::Node],
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> bool {
    nodes.iter().all(|node| {
        inline_level(node, inherited, env) && {
            let mut escaping = Vec::new();
            escaping_out_of_flow(node, inherited, env, &mut escaping);
            escaping.is_empty()
        }
    })
}

fn inline_level(node: &sm::Node, inherited: &ComputedStyle, env: LayoutEnvironment) -> bool {
    match node {
        sm::Node::Text(_) => true,
        sm::Node::Element(element) => {
            if matches!(
                element.tag.as_str(),
                "circle" | "ellipse" | "line" | "path" | "polygon" | "polyline" | "rect" | "use"
            ) {
                return false;
            }
            let (style, display) = element_inline_display(element, inherited, env);
            if boxless(element, &display) {
                return element
                    .visual_children()
                    .iter()
                    .all(|child| inline_level(child, &style, env));
            }
            inline_display(&display)
                && (display != "inline" || !inline_subtree_has_block(element, &style, env))
        }
        sm::Node::Fragment(fragment) => fragment
            .children
            .iter()
            .all(|child| inline_level(child, inherited, env)),
        _ => false,
    }
}

/// Split one flow child into inline runs and in-flow block-level boxes. A non-atomic
/// inline element that contains a block is itself split: its inline descendants keep
/// its computed style as their inheritance context, while the block descendants are
/// hoisted to the surrounding block container (CSS 2.1 §9.2.1.1).
pub(in crate::engine) fn split_flow_node<'n>(
    node: &'n sm::Node,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
    out: &mut Vec<FlowChild<'n>>,
) {
    match node {
        sm::Node::Text(_) => out.push(FlowChild::Inline(FlowInlineNode {
            node,
            inherited: inherited.clone(),
        })),
        sm::Node::Fragment(fragment) => {
            for child in &fragment.children {
                split_flow_node(child, inherited, env, out);
            }
        }
        sm::Node::Element(element) => {
            if matches!(
                element.tag.as_str(),
                "circle" | "ellipse" | "line" | "path" | "polygon" | "polyline" | "rect" | "use"
            ) {
                out.push(FlowChild::Block {
                    node,
                    inherited: inherited.clone(),
                });
                return;
            }
            let (style, display) = element_inline_display(element, inherited, env);
            let out_of_flow = matches!(
                keyword(&style.values, sm::StyleProperty::Position),
                Some("absolute" | "fixed")
            );
            if boxless(element, &display)
                && !element
                    .visual_children()
                    .iter()
                    .all(|child| contents_child_hoists_as_independent_box(child, &style, env))
            {
                for child in element.visual_children() {
                    split_flow_node(child, &style, env, out);
                }
                return;
            }
            if display == "none" {
                out.push(FlowChild::Hidden(FlowInlineNode {
                    node,
                    inherited: inherited.clone(),
                }));
            } else if out_of_flow {
                out.push(FlowChild::OutOfFlow(FlowInlineNode {
                    node,
                    inherited: inherited.clone(),
                }));
            } else if inline_display(&display) {
                if display == "inline" && inline_subtree_has_block(element, &style, env) {
                    for child in element.visual_children() {
                        split_flow_node(child, &style, env, out);
                    }
                } else {
                    out.push(FlowChild::Inline(FlowInlineNode {
                        node,
                        inherited: inherited.clone(),
                    }));
                }
            } else {
                out.push(FlowChild::Block {
                    node,
                    inherited: inherited.clone(),
                });
            }
        }
        _ => out.push(FlowChild::Block {
            node,
            inherited: inherited.clone(),
        }),
    }
}

pub(in crate::engine) fn inline_run_has_content(
    run: &[FlowInlineNode<'_>],
    env: LayoutEnvironment,
) -> bool {
    run.iter()
        .any(|part| inline_node_has_content(part.node, &part.inherited, env))
}

pub(in crate::engine) fn inline_node_has_content(
    node: &sm::Node,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> bool {
    match node {
        sm::Node::Text(_) => !whitespace_only_text(node),
        sm::Node::Element(element) => {
            if inline_replaced_element(element) {
                return true;
            }
            let (style, display) = element_inline_display(element, inherited, env);
            if boxless(element, &display) {
                return element
                    .visual_children()
                    .iter()
                    .any(|child| inline_node_has_content(child, &style, env));
            }
            if !inline_display(&display)
                || matches!(
                    keyword(&style.values, sm::StyleProperty::Position),
                    Some("absolute" | "fixed")
                )
            {
                return false;
            }
            if display == "inline" && inline_edges_take_space(&style, env) {
                return true;
            }
            if flow_break(element, &style, &display) {
                return true;
            }
            if element.visual_children().is_empty() {
                return matches!(
                    display.as_str(),
                    "inline-block" | "inline-flex" | "inline-grid" | "inline-table"
                );
            }
            element
                .visual_children()
                .iter()
                .any(|child| inline_node_has_content(child, &style, env))
        }
        sm::Node::Fragment(fragment) => fragment
            .children
            .iter()
            .any(|child| inline_node_has_content(child, inherited, env)),
        _ => false,
    }
}

/// Whether normal flow starts with a direct inline formatting context that has actual
/// content. Outside marker alignment to a first line inside a later block child is a
/// different geometry question and stays unknown instead of borrowing that line.
pub(in crate::engine) fn flow_starts_with_inline_content(
    element: &sm::Element,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> bool {
    for child in element.visual_children() {
        if whitespace_only_text(child) {
            continue;
        }
        let mut pieces = Vec::new();
        split_flow_node(child, inherited, env, &mut pieces);
        for piece in pieces {
            return match piece {
                FlowChild::Hidden(_) => continue,
                FlowChild::Inline(part) => inline_node_has_content(part.node, &part.inherited, env),
                FlowChild::OutOfFlow(_) | FlowChild::Block { .. } => false,
            };
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::inline_level;
    use crate::{
        engine::tests::{displayed, element, text},
        style::{ComputedStyle, FontUnitMetrics, LayoutEnvironment},
    };
    use dui_core::source_model as sm;
    use std::collections::BTreeMap;

    #[test]
    fn svg_graphics_elements_are_not_inline_text_items() {
        let circle = sm::Node::Element(element("c", "circle", Vec::new()));
        let inherited = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        assert!(!inline_level(&circle, &inherited, env));
    }

    #[test]
    fn inline_flex_elements_are_inline_level_in_mixed_inline_content() {
        let inner = displayed(
            element("inner", "span", vec![text("inner-text", "inside")]),
            "inline-flex",
        );
        let inherited = ComputedStyle {
            ruby: None,
            values: BTreeMap::new(),
            font_size_evidence: None,
            unresolved: Vec::new(),
            unresolved_values: BTreeMap::new(),
            inherited_display: None,
            font_state: Default::default(),
        };
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        assert!(inline_level(&sm::Node::Element(inner), &inherited, env));
    }
}
