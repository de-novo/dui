//! Finds JSX elements and their attributes.

use super::expressions::descendants;
use crate::syntax::{File, children, field, first};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

pub(super) fn is_element(node: Ast<'_>) -> bool {
    matches!(node.kind(), "jsx_element" | "jsx_self_closing_element")
}

pub(super) fn open_tag(node: Ast<'_>) -> Ast<'_> {
    field(node, "open_tag").unwrap_or(node)
}

pub(super) fn jsx_attr<'a>(file: &File, open: Ast<'a>, key: &str) -> Option<Ast<'a>> {
    children(open)
        .into_iter()
        .filter(|node| node.kind() == "jsx_attribute")
        .find(|node| first(*node).is_some_and(|name| file.text(name) == key))
        .and_then(|node| children(node).get(1).copied())
}

pub(super) fn jsx_at<'a>(file: &'a File, location: &m::Location) -> Option<Ast<'a>> {
    descendants(file.tree.root_node()).into_iter().find(|node| {
        is_element(*node)
            && node.start_byte() == location.start as usize
            && node.end_byte() == location.end as usize
    })
}
