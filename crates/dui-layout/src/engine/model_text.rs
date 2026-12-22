//! Reads the literal text and attributes of model nodes.

use dui_core::source_model as sm;
use std::collections::BTreeSet;

pub(super) fn literal_expr(expr: &sm::Expr) -> Option<String> {
    if let sm::Expr::Literal { value } = expr {
        match value {
            serde_json::Value::String(text) => Some(text.clone()),
            serde_json::Value::Number(number) => Some(number.to_string()),
            serde_json::Value::Bool(value) => Some(value.to_string()),
            _ => None,
        }
    } else {
        None
    }
}

pub(super) fn node_text(node: &sm::Node) -> String {
    let mut out = String::new();
    if let sm::Node::Text(text) = node {
        for part in &text.parts {
            if let Some(part) = literal_expr(part) {
                out.push_str(&part);
            }
        }
    }
    out
}

pub(super) fn subtree_text(nodes: &[sm::Node]) -> String {
    let mut out = String::new();
    for node in nodes {
        match node {
            sm::Node::Text(_) => out.push_str(&node_text(node)),
            sm::Node::Element(element) => out.push_str(&subtree_text(element.visual_children())),
            sm::Node::Fragment(fragment) => out.push_str(&subtree_text(&fragment.children)),
            _ => {}
        }
    }
    out
}

pub(super) fn number_prop(element: &sm::Element, name: &str) -> Option<f64> {
    element
        .props
        .get(name)
        .and_then(literal_expr)
        .and_then(|value| value.parse::<f64>().ok())
}

pub(super) fn whitespace_only_text(node: &sm::Node) -> bool {
    let sm::Node::Text(text) = node else {
        return false;
    };
    text.parts
        .iter()
        .filter_map(literal_expr)
        .collect::<String>()
        .trim()
        .is_empty()
}

pub(super) fn collect_source_text_ids(nodes: &[sm::Node], out: &mut BTreeSet<String>) {
    for node in nodes {
        match node {
            sm::Node::Text(text) => {
                out.insert(text.id.clone());
            }
            sm::Node::Element(element) => collect_source_text_ids(element.visual_children(), out),
            sm::Node::Fragment(fragment) => collect_source_text_ids(&fragment.children, out),
            _ => {}
        }
    }
}

pub(super) fn flatten_fragment_nodes<'n>(node: &'n sm::Node, out: &mut Vec<&'n sm::Node>) {
    if let sm::Node::Fragment(fragment) = node {
        for child in &fragment.children {
            flatten_fragment_nodes(child, out);
        }
    } else {
        out.push(node);
    }
}

pub(super) fn find_model_node_by_id<'n>(nodes: &[&'n sm::Node], id: &str) -> Option<&'n sm::Node> {
    nodes.iter().copied().find(|child| match child {
        sm::Node::Element(element) => element.id == id,
        sm::Node::Text(text) => text.id == id,
        sm::Node::Fragment(fragment) => fragment.id == id,
        sm::Node::Placeholder(placeholder) => placeholder.id == id,
        sm::Node::Layer(layer) => layer.id == id,
        sm::Node::Instance(_)
        | sm::Node::Branch(_)
        | sm::Node::List(_)
        | sm::Node::Outlet(_)
        | sm::Node::RenderFunction(_)
        | sm::Node::Invoke(_)
        | sm::Node::CreateElement(_) => false,
    })
}
