//! Folds a URL expression to one string.

use super::{
    super::{
        symbols::{Files, literal, symbol},
        syntax::{File, children, unwrap_expr},
    },
    meta_reads::{Fold, meta_content},
    syntax_queries::{callee_name, first_arg, function_decl, returns_in, unwrap_await},
};
use crate::syntax::{field, first};
use serde_json::Value;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

pub(super) fn fold_string(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    locals: &BTreeMap<String, Ast<'_>>,
    html: &str,
    depth: usize,
) -> Option<String> {
    match fold_value(files, file, node, locals, html, depth)? {
        Fold::Str(value) => Some(value),
        Fold::Null => None,
    }
}

fn fold_value(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    locals: &BTreeMap<String, Ast<'_>>,
    html: &str,
    depth: usize,
) -> Option<Fold> {
    if depth > 8 {
        return None;
    }
    let node = unwrap_await(node);
    if let Some(value) = literal(file, node) {
        return match value {
            Value::String(value) => Some(Fold::Str(value)),
            Value::Null => Some(Fold::Null),
            _ => None,
        };
    }
    let fold = |node| fold_value(files, file, node, locals, html, depth + 1);
    match node.kind() {
        "template_string" => {
            let mut out = String::new();
            for child in children(node) {
                match child.kind() {
                    "string_fragment" | "template_chars" => out.push_str(file.text(child)),
                    "template_substitution" | "substitution" => match fold(first(child)?)? {
                        Fold::Str(value) => out.push_str(&value),
                        Fold::Null => return None,
                    },
                    _ => {}
                }
            }
            Some(Fold::Str(out))
        }
        "identifier" => fold(*locals.get(file.text(node))?),
        "call_expression" => fold_call(files, file, node, html, depth),
        "ternary_expression" => {
            // A bare name is looked up here, so its value folds one level less deep.
            let condition = unwrap_expr(field(node, "condition")?);
            let decided = if condition.kind() == "identifier" {
                fold(*locals.get(file.text(condition))?)
            } else {
                fold(condition)
            };
            let branch = match decided? {
                Fold::Str(value) if !value.is_empty() => "consequence",
                Fold::Str(_) | Fold::Null => "alternative",
            };
            fold(field(node, branch)?)
        }
        "binary_expression" if file.name(node, "operator") == Some("+") => {
            match (fold(field(node, "left")?)?, fold(field(node, "right")?)?) {
                (Fold::Str(left), Fold::Str(right)) => Some(Fold::Str(left + &right)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// A call without arguments: the content of a meta tag, or the one value the function returns.
fn fold_call(files: &Files, file: &File, call: Ast<'_>, html: &str, depth: usize) -> Option<Fold> {
    let name = callee_name(file, call)?;
    if name.is_empty() || first_arg(call).is_some() {
        return None;
    }
    let (target, export) = symbol(files, file, name)?;
    let decl = function_decl(target, export)?;
    if let Some(content) = meta_content(target, decl, html) {
        return Some(content);
    }
    let body = field(decl, "body")?;
    if returns_in(body).len() != 1 {
        return None;
    }
    let mut locals = BTreeMap::new();
    for statement in children(body) {
        if matches!(
            statement.kind(),
            "lexical_declaration" | "variable_declaration"
        ) {
            for declarator in children(statement) {
                if let Some(name) = target.name(declarator, "name")
                    && let Some(value) = field(declarator, "value")
                {
                    locals.insert(name.to_owned(), value);
                }
            }
        }
    }
    let returned = children(body).into_iter().find_map(|statement| {
        (statement.kind() == "return_statement")
            .then(|| first(statement))
            .flatten()
    })?;
    fold_value(files, target, returned, &locals, html, depth + 1)
}
