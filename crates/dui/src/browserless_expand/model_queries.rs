//! Owns small lookups over expanded model elements shared by the measuring modules.

use dui_core::source_model::{self as sm};

pub(super) fn literal_string(expr: &sm::Expr) -> Option<&str> {
    match expr {
        sm::Expr::Literal { value } => value.as_str(),
        _ => None,
    }
}

pub(super) fn element_style_value(
    element: Option<&sm::Element>,
    property: sm::StyleProperty,
) -> Option<&sm::StyleValue> {
    element?
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == property)
        .map(|declaration| &declaration.value)
}

pub(super) fn collect_expanded_elements<'a>(
    node: &'a sm::Node,
    out: &mut std::collections::BTreeMap<String, &'a sm::Element>,
) {
    if let sm::Node::Element(element) = node {
        out.insert(element.id.clone(), element);
    }
    for child in node.children() {
        collect_expanded_elements(child, out);
    }
}
