//! Owns finding declarations and literal values in parsed files.

use super::{
    class_view, module_exports, render,
    syntax::{File, children, field, first, unwrap_expr},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use tree_sitter::Node as Ast;

pub(crate) type Files = BTreeMap<String, Arc<File>>;
pub(crate) fn export_text(text: &str) -> &str {
    text.strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'))
        .or_else(|| {
            text.strip_prefix('\'')
                .and_then(|text| text.strip_suffix('\''))
        })
        .unwrap_or(text)
}
pub(crate) fn symbol<'a>(
    files: &'a Files,
    file: &'a File,
    name: &'a str,
) -> Option<(&'a File, &'a str)> {
    if let Some((module, export)) = file.bindings.get(name) {
        let (module, export) = if files.contains_key(module) {
            (module, export)
        } else {
            file.binding_resolutions
                .get(name)
                .map(|(module, export)| (module, export))
                .unwrap_or((module, export))
        };
        let target = files.get(module)?;
        module_exports::resolve_export(files, target, export.as_str()).ok()
    } else {
        Some((file, name))
    }
}
pub(crate) fn literal(file: &File, node: Ast<'_>) -> Option<Value> {
    let n = unwrap_expr(node);
    let text = file.text(n);
    match n.kind() {
        "string" if text.starts_with('\'') && text.ends_with('\'') && !text.contains('\\') => {
            Some(text[1..text.len() - 1].into())
        }
        "number" => serde_json::from_str(text)
            .ok()
            .or_else(|| serde_json::Number::from_f64(text.parse().ok()?).map(Value::Number)),
        "string" | "true" | "false" | "null" => serde_json::from_str(text).ok(),
        _ => None,
    }
}
pub(crate) fn returned(f: Ast<'_>) -> Option<Ast<'_>> {
    if f.kind() == "method_definition" {
        return class_view::tail(f);
    }
    let body = field(f, "body")?;
    if body.kind() != "statement_block" {
        return Some(unwrap_expr(body));
    }
    let stmts = children(body);
    // A conditional early return changes the root. Keep such functions as placeholders.
    if stmts.iter().any(|n| {
        !matches!(
            n.kind(),
            "return_statement"
                | "lexical_declaration"
                | "variable_declaration"
                | "expression_statement"
                | "function_declaration"
        )
    }) || stmts
        .iter()
        .filter(|n| n.kind() == "return_statement")
        .count()
        != 1
    {
        return None;
    }
    stmts
        .into_iter()
        .find(|n| n.kind() == "return_statement")
        .and_then(first)
        .map(unwrap_expr)
}

pub(crate) fn object_property_nodes<'a>(file: &File, object: Ast<'a>) -> Vec<(String, Ast<'a>)> {
    if unwrap_expr(object).kind() != "object" {
        return Vec::new();
    }
    children(unwrap_expr(object))
        .into_iter()
        .filter_map(|child| {
            if child.kind() == "shorthand_property_identifier" {
                return Some((file.text(child).into(), child));
            }
            if child.kind() != "pair" {
                return None;
            }
            let key = field(child, "key").and_then(|key| render::object_key(file, key))?;
            Some((key, field(child, "value")?))
        })
        .collect()
}

pub(crate) fn find_value_declarator<'a>(file: &File, root: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        if node.kind() == "variable_declarator"
            && field(node, "name").is_some_and(|n| n.kind() == "identifier" && file.text(n) == name)
        {
            return Some(node);
        }
        pending.extend(children(node));
    }
    None
}

pub(crate) fn static_value_node<'a>(
    files: &'a Files,
    file: &'a File,
    node: Ast<'a>,
    depth: usize,
) -> Option<(&'a File, Ast<'a>)> {
    if depth > 8 {
        return None;
    }
    let node = unwrap_expr(node);
    if !matches!(node.kind(), "identifier" | "shorthand_property_identifier") {
        return Some((file, node));
    }
    let name = file.text(node);
    if let Some(declarator) = find_value_declarator(file, file.tree.root_node(), name)
        && let Some(value) = field(declarator, "value")
    {
        return static_value_node(files, file, value, depth + 1);
    }
    let (target, export) = symbol(files, file, name)?;
    let declarator = find_value_declarator(target, target.tree.root_node(), export)?;
    static_value_node(files, target, field(declarator, "value")?, depth + 1)
}

pub(crate) fn binding_names(file: &File, pattern: Option<Ast<'_>>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut pending = pattern.into_iter().collect::<Vec<_>>();
    while let Some(node) = pending.pop() {
        match node.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                out.insert(file.text(node).to_owned());
            }
            "pair_pattern" => {
                if let Some(value) = field(node, "value") {
                    pending.push(value);
                }
            }
            _ => pending.extend(children(node)),
        }
    }
    out
}
