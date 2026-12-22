//! Owns the ancestors JSX proves for one element.

use super::selector_subject::ident;
use crate::syntax::{File, children, first};
use tree_sitter::Node as Ast;

#[derive(Clone)]
pub(super) struct StaticAncestor {
    pub(super) tag: String,
    pub(super) classes: Option<String>,
    pub(super) first_child: Option<bool>,
    pub(super) last_child: Option<bool>,
}

// Unknown siblings (expressions, fragments or component instances) may emit elements.
fn edge_child(file: &File, node: Ast<'_>, first_child: bool) -> Option<bool> {
    let parent = node.parent()?.child_by_field_name("open_tag")?;
    if !file
        .text(parent.child_by_field_name("name")?)
        .starts_with(|c: char| c.is_ascii_lowercase())
    {
        return None;
    }
    let sibling = if first_child {
        Ast::prev_named_sibling
    } else {
        Ast::next_named_sibling
    };
    let mut current = sibling(&node);
    while let Some(next) = current {
        match next.kind() {
            "jsx_text" | "jsx_opening_element" | "jsx_closing_element" => {}
            "jsx_element" | "jsx_self_closing_element" => {
                let tag = next.child_by_field_name("open_tag").unwrap_or(next);
                let name = file.text(tag.child_by_field_name("name")?);
                return name
                    .starts_with(|c: char| c.is_ascii_lowercase())
                    .then_some(false);
            }
            _ => return None,
        }
        current = sibling(&next);
    }
    Some(true)
}

// Walk only intrinsic JSX ancestors. A component or expression boundary can add
// wrappers, so failure to prove a match beyond that boundary stays unknown.
fn list_template_call(file: &File, call: Ast<'_>, target_start: usize) -> bool {
    if call.kind() != "call_expression" {
        return false;
    }
    let Some(function) = crate::syntax::field(call, "function") else {
        return false;
    };
    if file.name(function, "property") != Some("map") {
        return false;
    }
    let Some(arguments) = crate::syntax::field(call, "arguments") else {
        return false;
    };
    let Some(callback) = children(arguments)
        .first()
        .copied()
        .map(crate::syntax::unwrap_expr)
    else {
        return false;
    };
    callback.kind() == "arrow_function"
        && target_start >= callback.start_byte()
        && target_start < callback.end_byte()
}

fn inside_list_callback(file: &File, node: Ast<'_>, target_start: usize) -> bool {
    let mut current = node;
    loop {
        let Some(parent) = current.parent() else {
            return false;
        };
        match parent.kind() {
            "arguments" => {
                return parent
                    .parent()
                    .is_some_and(|call| list_template_call(file, call, target_start));
            }
            "parenthesized_expression"
            | "as_expression"
            | "satisfies_expression"
            | "non_null_expression" => current = parent,
            _ => return false,
        }
    }
}

fn implicit_html_parent() -> StaticAncestor {
    StaticAncestor {
        tag: "html".into(),
        classes: None,
        first_child: None,
        last_child: None,
    }
}

pub(super) fn static_ancestors(file: &File, open: Ast<'_>) -> (Vec<StaticAncestor>, bool) {
    let target = open.child_by_field_name("name").map(|name| file.text(name));
    if target.is_some_and(|name| name.eq_ignore_ascii_case("html")) {
        return (Vec::new(), true);
    }
    let current = if open.kind() == "jsx_opening_element" {
        open.parent()
    } else {
        Some(open)
    };
    let target_start = open.start_byte();
    let mut next = current.and_then(|node| node.parent());
    let mut ancestors = Vec::new();
    let mut body_without_html = target.is_some_and(|name| name.eq_ignore_ascii_case("body"));
    while let Some(mut node) = next {
        loop {
            match node.kind() {
                "jsx_element" | "jsx_self_closing_element" => break,
                "jsx_expression"
                | "jsx_fragment"
                | "ternary_expression"
                | "binary_expression"
                | "parenthesized_expression"
                | "return_statement"
                | "statement_block"
                | "if_statement"
                | "else_clause"
                | "for_statement"
                | "for_in_statement"
                | "for_of_statement"
                | "while_statement"
                | "do_statement"
                | "switch_statement"
                | "switch_case"
                | "try_statement"
                | "catch_clause"
                | "finally_clause"
                | "block"
                | "expression_statement"
                | "arguments"
                | "array"
                | "sequence_expression" => {}
                "arrow_function" if inside_list_callback(file, node, target_start) => {}
                "call_expression" if list_template_call(file, node, target_start) => {}
                "function_declaration" | "method_definition" | "program" => {
                    if body_without_html {
                        ancestors.push(implicit_html_parent());
                        return (ancestors, true);
                    }
                    return (ancestors, false);
                }
                _ => return (ancestors, false),
            }
            let Some(parent) = node.parent() else {
                if body_without_html {
                    ancestors.push(implicit_html_parent());
                    return (ancestors, true);
                }
                return (ancestors, false);
            };
            node = parent;
        }
        let tag = node.child_by_field_name("open_tag").unwrap_or(node);
        let Some(name) = tag.child_by_field_name("name").map(|n| file.text(n)) else {
            return (ancestors, false);
        };
        if !name.starts_with(|c: char| c.is_ascii_lowercase()) || !ident(name) {
            return (ancestors, false);
        }
        let mut classes = None;
        let mut dynamic = false;
        for attribute in tag.children_by_field_name("attribute", &mut tag.walk()) {
            if attribute.kind() != "jsx_attribute" {
                dynamic = true;
                break;
            }
            if first(attribute).is_some_and(|key| file.text(key) == "className") {
                classes = children(attribute)
                    .get(1)
                    .and_then(|value| crate::symbols::literal(file, *value))
                    .and_then(|value| value.as_str().map(str::to_owned));
                if classes.is_none() {
                    dynamic = true;
                    break;
                }
            }
        }
        if dynamic {
            return (ancestors, false);
        }
        ancestors.push(StaticAncestor {
            tag: name.into(),
            classes: Some(classes.unwrap_or_default()),
            first_child: edge_child(file, node, true),
            last_child: edge_child(file, node, false),
        });
        if name.eq_ignore_ascii_case("html") {
            return (ancestors, true);
        }
        if name.eq_ignore_ascii_case("body") {
            body_without_html = true;
        } else if body_without_html {
            body_without_html = false;
        }
        next = node.parent();
    }
    if body_without_html {
        ancestors.push(implicit_html_parent());
        return (ancestors, true);
    }
    (ancestors, false)
}
