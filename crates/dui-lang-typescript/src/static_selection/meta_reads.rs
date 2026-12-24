//! Recognizes functions that only return the content of one meta tag.

use super::{
    super::{
        symbols::literal,
        syntax::{File, children, unwrap_expr},
    },
    html_meta::{MetaRead, html_meta},
    syntax_queries::{first_arg, returns_in},
};
use crate::syntax::{field, first};
use tree_sitter::Node as Ast;

pub(super) enum Fold {
    Str(String),
    Null,
}

/// A zero-argument function whose only browser result is one meta tag's content.
/// The non-browser arm must be `typeof document === "undefined"` returning null.
/// Any other return is a competing path and stays unresolved. Comments and non-meta
/// tags in the HTML are not reads.
pub(super) fn meta_content(file: &File, func: Ast<'_>, html: &str) -> Option<Fold> {
    let body = field(func, "body")?;
    let returns = returns_in(body);
    let mut saw_host_null = false;
    let mut final_return = None;
    for ret in returns {
        if children(body).contains(&ret) {
            if final_return.is_some() {
                return None;
            }
            final_return = Some(ret);
        } else if return_is_null(file, ret) && return_under_undefined_document(file, ret) {
            saw_host_null = true;
        } else {
            return None;
        }
    }
    if !saw_host_null {
        return None;
    }
    let final_return = final_return?;
    let expr = unwrap_expr(first(final_return)?);
    if expr.kind() != "ternary_expression" || !node_is_null(file, field(expr, "alternative")?) {
        return None;
    }
    let name = sole_meta_selector(file, body)?;
    let raw = match html_meta(html, &name) {
        MetaRead::Absent => String::new(),
        MetaRead::Value(value) => value,
        MetaRead::Competing => return None,
    };
    let trimmed = raw.trim().trim_end_matches('/').to_owned();
    if trimmed.is_empty() {
        Some(Fold::Null)
    } else {
        Some(Fold::Str(trimmed))
    }
}

fn return_is_null(file: &File, ret: Ast<'_>) -> bool {
    first(ret).is_some_and(|expr| node_is_null(file, expr))
}

fn node_is_null(file: &File, node: Ast<'_>) -> bool {
    let node = unwrap_expr(node);
    node.kind() == "null" || literal(file, node).is_some_and(|value| value.is_null())
}

fn return_under_undefined_document(file: &File, ret: Ast<'_>) -> bool {
    let mut cursor = ret.parent();
    while let Some(node) = cursor {
        if matches!(
            node.kind(),
            "function_declaration"
                | "function_expression"
                | "arrow_function"
                | "generator_function_declaration"
                | "method_definition"
                | "class_declaration"
        ) {
            return false;
        }
        if node.kind() == "if_statement"
            && field(node, "condition")
                .is_some_and(|condition| is_typeof_document_undefined(file, condition))
        {
            return true;
        }
        cursor = node.parent();
    }
    false
}

fn is_typeof_document_undefined(file: &File, condition: Ast<'_>) -> bool {
    let condition = unwrap_expr(condition);
    if condition.kind() != "binary_expression" || file.name(condition, "operator") != Some("===") {
        return false;
    }
    let Some(left) = field(condition, "left").map(unwrap_expr) else {
        return false;
    };
    let Some(right) = field(condition, "right").map(unwrap_expr) else {
        return false;
    };
    let (unary, other) = if left.kind() == "unary_expression" {
        (left, right)
    } else if right.kind() == "unary_expression" {
        (right, left)
    } else {
        return false;
    };
    if file.name(unary, "operator") != Some("typeof") {
        return false;
    }
    let Some(argument) = field(unary, "argument").or_else(|| first(unary)) else {
        return false;
    };
    let argument = unwrap_expr(argument);
    argument.kind() == "identifier"
        && file.text(argument) == "document"
        && literal(file, other)
            .and_then(|value| value.as_str().map(str::to_owned))
            .as_deref()
            == Some("undefined")
}

fn sole_meta_selector(file: &File, body: Ast<'_>) -> Option<String> {
    let mut names = Vec::new();
    fn walk(file: &File, node: Ast<'_>, root: bool, names: &mut Vec<String>) {
        if !root
            && matches!(
                node.kind(),
                "function_declaration"
                    | "function_expression"
                    | "arrow_function"
                    | "generator_function_declaration"
                    | "method_definition"
                    | "class_declaration"
            )
        {
            return;
        }
        if node.kind() == "call_expression"
            && let Some(function) = field(node, "function")
            && function.kind() == "member_expression"
            && file.name(function, "property") == Some("querySelector")
        {
            let name = first_arg(node)
                .and_then(|arg| literal(file, unwrap_expr(arg)))
                .and_then(|value| value.as_str().map(str::to_owned))
                .and_then(|text| meta_selector_name(&text))
                .unwrap_or_default();
            names.push(name);
        }
        for child in children(node) {
            walk(file, child, false, names);
        }
    }
    walk(file, body, true, &mut names);
    let [name] = names.as_slice() else {
        return None;
    };
    (!name.is_empty()).then(|| name.clone())
}

fn meta_selector_name(text: &str) -> Option<String> {
    let rest = text.strip_prefix("meta[name=")?;
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let rest = rest.get(quote.len_utf8()..)?;
    let end = rest.find(quote)?;
    let name = &rest[..end];
    if rest.get(end + quote.len_utf8()..)? != "]" {
        return None;
    }
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .then(|| name.to_owned())
}
