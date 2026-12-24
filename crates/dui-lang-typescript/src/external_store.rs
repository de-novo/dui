//! Bounded proof of React external-store first client snapshots.
//!
//! React reads `getSnapshot` on a client render; `getServerSnapshot` is only for server
//! rendering and hydration. This pass therefore inspects only the client snapshot. It never
//! runs code: a value is proven only when a parameterless project snapshot function returns a
//! closed literal, a module binding's literal initial value, or a static field of one.
use super::{
    initial_media_query, render,
    symbols::{Files, symbol},
};
use crate::syntax::{File, children, field, unwrap_expr};
use dui_core::source_model as m;
use serde_json::Value;
use tree_sitter::Node as Ast;

fn react_store_call(file: &File, call: Ast<'_>) -> bool {
    if call.kind() != "call_expression" {
        return false;
    }
    let Some(callee) = field(call, "function").map(unwrap_expr) else {
        return false;
    };
    if callee.kind() == "identifier" {
        return file
            .bindings
            .get(file.text(callee))
            .is_some_and(|(module, export)| module == "react" && export == "useSyncExternalStore");
    }
    callee.kind() == "member_expression"
        && field(callee, "optional_chain").is_none()
        && file.name(callee, "property") == Some("useSyncExternalStore")
        && field(callee, "object").is_some_and(|object| {
            file.bindings
                .get(file.text(object))
                .is_some_and(|(module, export)| {
                    module == "react" && matches!(export.as_str(), "default" | "*")
                })
        })
}

fn lookup_json_field(value: Value, key: &str) -> Option<Value> {
    value.as_object()?.get(key).cloned()
}

fn variable_value(files: &Files, file: &File, name: &str, depth: usize) -> Option<Value> {
    if depth > 12 {
        return None;
    }
    let (target, export) = symbol(files, file, name)?;
    let declaration = target
        .declarations()
        .into_iter()
        .find(|node| target.name(*node, "name") == Some(export))?;
    if declaration.kind() != "variable_declarator" {
        return None;
    }
    // Both const and let are read at their module initializer. Mutating methods can run only
    // after that first module value exists; a top-level mutation is outside this bounded proof.
    value_of(files, target, field(declaration, "value")?, depth + 1)
}

fn value_of(files: &Files, file: &File, node: Ast<'_>, depth: usize) -> Option<Value> {
    if depth > 12 {
        return None;
    }
    let node = unwrap_expr(node);
    if let Some(value) = render::static_literal(file, node) {
        return Some(value);
    }
    match node.kind() {
        "identifier" | "shorthand_property_identifier" => {
            variable_value(files, file, file.text(node), depth + 1)
        }
        "member_expression" if field(node, "optional_chain").is_none() => {
            let object = value_of(files, file, field(node, "object")?, depth + 1)?;
            lookup_json_field(object, file.name(node, "property")?)
        }
        _ => None,
    }
}

fn function_return<'a>(_file: &'a File, function: Ast<'a>) -> Option<Ast<'a>> {
    if !initial_media_query::synchronous_parameterless(function) {
        return None;
    }
    initial_media_query::returned_expression(field(function, "body")?)
}

fn snapshot_function_value(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    depth: usize,
) -> Option<Value> {
    if depth > 8 {
        return None;
    }
    let node = unwrap_expr(node);
    if matches!(node.kind(), "arrow_function" | "function_expression") {
        let returned = function_return(file, node)?;
        // React requires getSnapshot to return a cached value while the store is unchanged.
        // A fresh object or array literal is therefore not a valid snapshot proof; objects must
        // come through a module binding or another stable project value.
        if matches!(returned.kind(), "object" | "array") {
            return None;
        }
        return value_of(files, file, returned, 0);
    }
    if node.kind() != "identifier" {
        return None;
    }
    let (target, export) = symbol(files, file, file.text(node))?;
    let declaration = target
        .declarations()
        .into_iter()
        .find(|node| target.name(*node, "name") == Some(export))?;
    if declaration.kind() == "function_declaration" {
        let returned = super::symbols::returned(declaration)?;
        if matches!(returned.kind(), "object" | "array") {
            return None;
        }
        return value_of(files, target, returned, 0);
    }
    if declaration.kind() == "variable_declarator" {
        let value = unwrap_expr(field(declaration, "value")?);
        if matches!(value.kind(), "arrow_function" | "function_expression") {
            return snapshot_function_value(files, target, value, depth + 1);
        }
    }
    None
}

fn store_call_value(files: &Files, file: &File, call: Ast<'_>, depth: usize) -> Option<Value> {
    if depth > 8 || !react_store_call(file, call) {
        return None;
    }
    let arguments = children(field(call, "arguments")?);
    // React documents getServerSnapshot as server/hydration-only. The browserless first
    // client render reads the second argument, so the third argument is deliberately unused.
    let snapshot = arguments.get(1)?;
    snapshot_function_value(files, file, *snapshot, depth + 1)
}

/// Prove the first client snapshot of a direct `useSyncExternalStore` call, or of a
/// parameterless project hook whose return is exactly one such call.
pub(super) fn first_visit(
    files: &Files,
    file: &File,
    call: Ast<'_>,
    depth: usize,
) -> Option<Value> {
    if depth > 8 {
        return None;
    }
    if let Some(value) = store_call_value(files, file, call, depth) {
        return Some(value);
    }
    let callee = field(call, "function").map(unwrap_expr)?;
    if callee.kind() != "identifier" {
        return None;
    }
    let (target, export) = symbol(files, file, file.text(callee))?;
    let declaration = target
        .declarations()
        .into_iter()
        .find(|node| target.name(*node, "name") == Some(export))?;
    let returned = if declaration.kind() == "function_declaration" {
        if !children(field(declaration, "parameters")?).is_empty() {
            return None;
        }
        super::symbols::returned(declaration)?
    } else if declaration.kind() == "variable_declarator" {
        let function = unwrap_expr(field(declaration, "value")?);
        if !matches!(function.kind(), "arrow_function" | "function_expression") {
            return None;
        }
        function_return(target, function)?
    } else {
        return None;
    };
    if returned.kind() == "call_expression" {
        store_call_value(files, target, returned, depth + 1)
    } else {
        None
    }
}

/// Convenience expression form used by extraction.
pub(super) fn first_visit_expr(files: &Files, file: &File, call: Ast<'_>) -> Option<m::Expr> {
    first_visit(files, file, call, 0).map(|value| m::Expr::Literal { value })
}
