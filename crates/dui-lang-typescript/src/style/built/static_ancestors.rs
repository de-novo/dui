//! Owns the ancestors JSX proves for one element.

use super::selector_subject::ident;
use crate::syntax::{File, children, first};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

#[derive(Clone)]
pub(super) struct StaticAncestor {
    pub(super) tag: String,
    pub(super) classes: Option<String>,
    pub(super) first_child: Option<bool>,
    pub(super) last_child: Option<bool>,
}

impl StaticAncestor {
    pub(super) fn element(&self, location: &m::Location) -> m::Element {
        m::Element {
            prop_sources: vec![],
            id: String::new(),
            tag: self.tag.clone(),
            role: None,
            role_provenance: None,
            module: None,
            package: None,
            props: BTreeMap::new(),
            class_evidence: None,
            style: vec![],
            unresolved_style: vec![],
            unmodeled_style: vec![],
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            control: None,
            symbol: None,
            particles: None,
            embedded_document: None,
            drawing: None,
            children: vec![],
            shadow_root: None,
            location: location.clone(),
        }
    }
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

/// Whether `call` is a `.map()` whose inline callback renders the target.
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

/// What an element is nested in, one step outwards.
enum Enclosing<'t> {
    Element(Ast<'t>),
    /// The boundary of the component or file.
    Boundary,
    /// Syntax that may render the element anywhere.
    Unknown,
}

/// Walk only intrinsic JSX ancestors. A component or expression boundary can add
/// wrappers, so failure to prove a match beyond that boundary stays unknown.
fn enclosing<'t>(file: &File, from: Option<Ast<'t>>, target_start: usize) -> Enclosing<'t> {
    let mut next = from;
    while let Some(node) = next {
        match node.kind() {
            "jsx_element" | "jsx_self_closing_element" => return Enclosing::Element(node),
            "function_declaration" | "method_definition" | "program" => {
                return Enclosing::Boundary;
            }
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
            _ => return Enclosing::Unknown,
        }
        next = node.parent();
    }
    Enclosing::Boundary
}

/// The class list of an opening tag, when no spread or expression can change it.
fn static_class_list(file: &File, tag: Ast<'_>) -> Option<String> {
    let mut classes = String::new();
    for attribute in tag.children_by_field_name("attribute", &mut tag.walk()) {
        if attribute.kind() != "jsx_attribute" {
            return None;
        }
        if first(attribute).is_some_and(|key| file.text(key) == "className") {
            let value = children(attribute).get(1).copied()?;
            classes = crate::symbols::literal(file, value)?.as_str()?.to_owned();
        }
    }
    Some(classes)
}

fn static_ancestor(file: &File, node: Ast<'_>) -> Option<StaticAncestor> {
    let tag = node.child_by_field_name("open_tag").unwrap_or(node);
    let name = tag.child_by_field_name("name").map(|n| file.text(n))?;
    if !name.starts_with(|c: char| c.is_ascii_lowercase()) || !ident(name) {
        return None;
    }
    Some(StaticAncestor {
        tag: name.into(),
        classes: Some(static_class_list(file, tag)?),
        first_child: edge_child(file, node, true),
        last_child: edge_child(file, node, false),
    })
}

/// The proven ancestors of `open` from the inside out, and whether they reach the document root.
pub(super) fn static_ancestors(file: &File, open: Ast<'_>) -> (Vec<StaticAncestor>, bool) {
    let target = open.child_by_field_name("name").map(|name| file.text(name));
    let is_target = |tag: &str| target.is_some_and(|name| name.eq_ignore_ascii_case(tag));
    if is_target("html") {
        return (Vec::new(), true);
    }
    let element = if open.kind() == "jsx_opening_element" {
        open.parent()
    } else {
        Some(open)
    };
    let mut next = element.and_then(|node| node.parent());
    let mut ancestors = Vec::new();
    let mut outermost_is_body = is_target("body");
    loop {
        let node = match enclosing(file, next, open.start_byte()) {
            Enclosing::Element(node) => node,
            Enclosing::Boundary => {
                // The document root is implied around a body.
                if outermost_is_body {
                    ancestors.push(implicit_html_parent());
                }
                return (ancestors, outermost_is_body);
            }
            Enclosing::Unknown => return (ancestors, false),
        };
        let Some(ancestor) = static_ancestor(file, node) else {
            return (ancestors, false);
        };
        let is_root = ancestor.tag.eq_ignore_ascii_case("html");
        outermost_is_body = ancestor.tag.eq_ignore_ascii_case("body");
        ancestors.push(ancestor);
        if is_root {
            return (ancestors, true);
        }
        next = node.parent();
    }
}
