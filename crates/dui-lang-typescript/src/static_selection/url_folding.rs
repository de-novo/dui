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
    match node.kind() {
        "template_string" => {
            let mut out = String::new();
            for child in children(node) {
                match child.kind() {
                    "string_fragment" | "template_chars" => out.push_str(file.text(child)),
                    "template_substitution" | "substitution" => {
                        let inner = first(child)?;
                        match fold_value(files, file, inner, locals, html, depth + 1)? {
                            Fold::Str(value) => out.push_str(&value),
                            Fold::Null => return None,
                        }
                    }
                    _ => {}
                }
            }
            Some(Fold::Str(out))
        }
        "identifier" => {
            let name = file.text(node);
            if let Some(value) = locals.get(name) {
                return fold_value(files, file, *value, locals, html, depth + 1);
            }
            None
        }
        "call_expression" => {
            if callee_name(file, node)?.is_empty() || first_arg(node).is_some() {
                return None;
            }
            let name = callee_name(file, node)?;
            let (target, export) = symbol(files, file, name)?;
            let decl = function_decl(target, export)?;
            if let Some(content) = meta_content(target, decl, html) {
                return Some(content);
            }
            let body = field(decl, "body")?;
            if returns_in(body).len() != 1 {
                return None;
            }
            let mut inner = BTreeMap::new();
            for statement in children(body) {
                if matches!(
                    statement.kind(),
                    "lexical_declaration" | "variable_declaration"
                ) {
                    for declarator in children(statement) {
                        if let Some(name) = target.name(declarator, "name")
                            && let Some(value) = field(declarator, "value")
                        {
                            inner.insert(name.to_owned(), value);
                        }
                    }
                }
            }
            let returned = children(body).into_iter().find_map(|statement| {
                (statement.kind() == "return_statement")
                    .then(|| first(statement))
                    .flatten()
            })?;
            fold_value(files, target, returned, &inner, html, depth + 1)
        }
        "ternary_expression" => {
            let condition = field(node, "condition")?;
            let condition_name = unwrap_expr(condition);
            let decided = if condition_name.kind() == "identifier" {
                locals
                    .get(file.text(condition_name))
                    .and_then(|value| fold_value(files, file, *value, locals, html, depth + 1))
            } else {
                fold_value(files, file, condition, locals, html, depth + 1)
            };
            match decided? {
                Fold::Null => fold_value(
                    files,
                    file,
                    field(node, "alternative")?,
                    locals,
                    html,
                    depth + 1,
                ),
                Fold::Str(value) if value.is_empty() => fold_value(
                    files,
                    file,
                    field(node, "alternative")?,
                    locals,
                    html,
                    depth + 1,
                ),
                Fold::Str(_) => fold_value(
                    files,
                    file,
                    field(node, "consequence")?,
                    locals,
                    html,
                    depth + 1,
                ),
            }
        }
        "binary_expression" if file.name(node, "operator") == Some("+") => {
            let left = fold_value(files, file, field(node, "left")?, locals, html, depth + 1)?;
            let right = fold_value(files, file, field(node, "right")?, locals, html, depth + 1)?;
            match (left, right) {
                (Fold::Str(left), Fold::Str(right)) => Some(Fold::Str(left + &right)),
                _ => None,
            }
        }
        _ => None,
    }
}
