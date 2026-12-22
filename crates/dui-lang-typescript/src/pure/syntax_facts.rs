//! Owns facts read directly from syntax: literals, member chains, declarations and assignments.

use crate::syntax::{File, children, field, first, unwrap_expr};
use tree_sitter::Node as Ast;

pub(super) fn same_syntax(file: &File, left: Ast<'_>, right: Ast<'_>) -> bool {
    if left.kind() != right.kind() {
        return false;
    }
    let a = children(left);
    let b = children(right);
    if a.len() != b.len() {
        return false;
    }
    if a.is_empty() {
        return file.text(left).trim() == file.text(right).trim();
    }
    a.into_iter().zip(b).all(|(a, b)| same_syntax(file, a, b))
}

pub(super) fn declaration_is_const(file: &File, declarator: Ast<'_>) -> bool {
    declarator.parent().is_some_and(|parent| {
        parent
            .child(0)
            .is_some_and(|token| file.text(token) == "const")
    })
}

fn assignment_to_node(file: &File, node: Ast<'_>, name: &str) -> bool {
    let own = match node.kind() {
        "assignment_expression" | "augmented_assignment_expression" => field(node, "left")
            .map(unwrap_expr)
            .is_some_and(|left| left.kind() == "identifier" && file.text(left) == name),
        "update_expression" => first(node)
            .map(unwrap_expr)
            .is_some_and(|target| target.kind() == "identifier" && file.text(target) == name),
        _ => false,
    };
    own || children(node)
        .into_iter()
        .any(|child| assignment_to_node(file, child, name))
}

pub(super) fn assignment_to(file: &File, node: Ast<'_>, name: &str) -> bool {
    if node != file.tree.root_node() {
        return assignment_to_node(file, node, name);
    }
    if let Some(result) = file.assignment_cache.lock().get(name) {
        return *result;
    }
    let result = assignment_to_node(file, node, name);
    file.assignment_cache.lock().insert(name.to_owned(), result);
    result
}

pub(super) fn static_member_chain(file: &File, node: Ast<'_>) -> Option<Vec<String>> {
    let node = unwrap_expr(node);
    if matches!(node.kind(), "identifier" | "shorthand_property_identifier") {
        return Some(vec![file.text(node).to_owned()]);
    }
    if node.kind() != "member_expression" || field(node, "optional_chain").is_some() {
        return None;
    }
    let mut chain = static_member_chain(file, field(node, "object")?)?;
    chain.push(file.name(node, "property")?.to_owned());
    Some(chain)
}

pub(super) fn pure_literal(file: &File, node: Ast<'_>) -> Option<serde_json::Value> {
    let node = unwrap_expr(node);
    let text = file.text(node);
    match node.kind() {
        "number" => serde_json::from_str(text).ok().or_else(|| {
            serde_json::Number::from_f64(text.parse().ok()?).map(serde_json::Value::Number)
        }),
        "string" if text.starts_with('"') && text.ends_with('"') => serde_json::from_str(text).ok(),
        "string" if text.starts_with('\'') && text.ends_with('\'') && !text.contains('\\') => {
            Some(text[1..text.len() - 1].into())
        }
        "true" => Some(true.into()),
        "false" => Some(false.into()),
        "null" => Some(serde_json::Value::Null),
        _ => None,
    }
}

/// Whether `node` is just the name `name`.
pub(super) fn is_identifier(file: &File, node: Ast<'_>, name: &str) -> bool {
    let node = unwrap_expr(node);
    node.kind() == "identifier" && file.text(node) == name
}

/// The keyword of a `const` or `let` declaration.
pub(super) fn declaration_keyword<'f>(file: &'f File, statement: Ast<'_>) -> Option<&'f str> {
    if !matches!(
        statement.kind(),
        "lexical_declaration" | "variable_declaration"
    ) {
        return None;
    }
    let keyword = file.text(statement.child(0)?);
    matches!(keyword, "const" | "let").then_some(keyword)
}

/// The statements a branch or loop body runs, with or without braces.
pub(super) fn block_statements(body: Ast<'_>) -> Vec<Ast<'_>> {
    if body.kind() == "statement_block" {
        children(body)
    } else {
        vec![body]
    }
}

pub(super) fn else_statements(statement: Ast<'_>) -> Vec<Ast<'_>> {
    field(statement, "alternative")
        .and_then(first)
        .map(block_statements)
        .unwrap_or_default()
}
