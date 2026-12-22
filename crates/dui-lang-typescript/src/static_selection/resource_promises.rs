//! Recognizes a promise that settles with the load of one script.

use super::{
    super::{
        symbols::{Files, literal, symbol},
        syntax::{File, children, unwrap_expr},
    },
    syntax_queries::{
        collect_kind, find_variable_declarator, function_decl, nth, parameter_text, subtree_has,
    },
};
use crate::syntax::field;
use serde_json::Value;
use tree_sitter::Node as Ast;

fn transparent_rethrow_chain(file: &File, value: Ast<'_>, promise: Ast<'_>) -> bool {
    let mut calls = Vec::new();
    collect_kind(value, "call_expression", &mut calls);
    for call in calls {
        let Some(callee) = field(call, "function") else {
            continue;
        };
        if callee.kind() != "member_expression" || file.name(callee, "property") != Some("catch") {
            continue;
        }
        if !subtree_has(call, &|node| node.byte_range() == promise.byte_range()) {
            continue;
        }
        let Some(handler) = nth(field(call, "arguments").unwrap_or(call), 0).map(unwrap_expr)
        else {
            return false;
        };
        if !matches!(
            handler.kind(),
            "arrow_function" | "function" | "function_expression"
        ) {
            return false;
        }
        let Some(parameter) = children(field(handler, "parameters").unwrap_or(handler))
            .first()
            .and_then(|node| parameter_text(file, *node).map(str::to_owned))
        else {
            return false;
        };
        let mut throws = Vec::new();
        collect_kind(
            field(handler, "body").unwrap_or(handler),
            "throw_statement",
            &mut throws,
        );
        if throws.len() != 1
            || nth(throws[0], 0).map(unwrap_expr).is_none_or(|thrown| {
                thrown.kind() != "identifier" || file.text(thrown) != parameter
            })
        {
            return false;
        }
    }
    true
}

pub(super) fn resource_promise(files: &Files, file: &File, name: &str) -> Option<(String, bool)> {
    let resolved = symbol(files, file, name)?;
    let target_file = resolved.0;
    let node = find_variable_declarator(target_file, target_file.tree.root_node(), resolved.1)
        .and_then(|decl| field(decl, "value"))
        .filter(|value| matches!(unwrap_expr(*value).kind(), "arrow_function" | "function"))
        .map(unwrap_expr)
        .or_else(|| function_decl(target_file, resolved.1))?;
    let body = field(node, "body").unwrap_or(node);
    let mut promises = Vec::new();
    collect_kind(body, "new_expression", &mut promises);
    let promises: Vec<_> = promises
        .into_iter()
        .filter(|node| {
            field(*node, "constructor").is_some_and(|c| target_file.text(c) == "Promise")
        })
        .collect();
    let [promise] = promises.as_slice() else {
        return None;
    };
    let executor = nth(field(*promise, "arguments")?, 0).map(unwrap_expr)?;
    let params = children(field(executor, "parameters")?);
    let resolve = params
        .first()
        .and_then(|p| parameter_text(target_file, *p))?;
    let reject = params
        .get(1)
        .and_then(|p| parameter_text(target_file, *p))?;
    let executor_body = field(executor, "body").unwrap_or(executor);
    let mut elements = Vec::new();
    collect_kind(executor_body, "variable_declarator", &mut elements);
    let mut element = None;
    for decl in elements {
        let Some(value) = field(decl, "value") else {
            continue;
        };
        if !subtree_has(value, &|n| {
            n.kind() == "call_expression"
                && field(n, "function").is_some_and(|f| {
                    f.kind() == "member_expression"
                        && target_file.name(f, "property") == Some("createElement")
                        && nth(field(n, "arguments").unwrap_or(n), 0)
                            .and_then(|arg| literal(target_file, unwrap_expr(arg)))
                            == Some(Value::String("script".into()))
                })
        }) {
            continue;
        }
        element = target_file.name(decl, "name").map(str::to_owned);
        break;
    }
    let element = element?;
    let mut resource = None;
    let mut assignments = Vec::new();
    collect_kind(executor_body, "assignment_expression", &mut assignments);
    for assignment in assignments {
        let Some(left) = field(assignment, "left") else {
            continue;
        };
        if left.kind() != "member_expression"
            || target_file.name(left, "property") != Some("src")
            || field(left, "object").is_none_or(|object| target_file.text(object) != element)
        {
            continue;
        }
        resource = field(assignment, "right")
            .and_then(|right| module_static_string(files, target_file, right, 0));
    }
    let resource = resource?;
    let mut calls = Vec::new();
    collect_kind(executor_body, "call_expression", &mut calls);
    let mut error_rejects = false;
    let mut load_resolves = false;
    for call in calls {
        let Some(function) = field(call, "function") else {
            continue;
        };
        if function.kind() != "member_expression"
            || target_file.name(function, "property") != Some("addEventListener")
            || field(function, "object").is_none_or(|object| target_file.text(object) != element)
        {
            continue;
        }
        let args = field(call, "arguments").unwrap_or(call);
        let event = nth(args, 0).and_then(|arg| literal(target_file, unwrap_expr(arg)));
        let listener = nth(args, 1).map(unwrap_expr);
        match (event, listener) {
            (Some(Value::String(event)), Some(listener)) if event == "error" => {
                error_rejects |= listener_always_calls(files, target_file, listener, reject, 0);
            }
            (Some(Value::String(event)), Some(listener)) if event == "load" => {
                load_resolves |= listener_always_calls(files, target_file, listener, resolve, 0);
            }
            _ => {}
        }
    }
    if !error_rejects {
        return None;
    }
    // A cached promise variable is dataflow only when at least one return exposes the same
    // construction. Direct `return new Promise` is also accepted.
    let mut returns = Vec::new();
    collect_kind(body, "return_statement", &mut returns);
    let mut promise_names = Vec::new();
    let mut transparent = true;
    let mut bindings = Vec::new();
    collect_kind(body, "assignment_expression", &mut bindings);
    collect_kind(body, "variable_declarator", &mut bindings);
    for binding in bindings {
        let (name, value) = if binding.kind() == "assignment_expression" {
            (field(binding, "left"), field(binding, "right"))
        } else {
            (field(binding, "name"), field(binding, "value"))
        };
        if let (Some(name), Some(value)) = (name, value)
            && name.kind() == "identifier"
            && subtree_has(value, &|n| n.byte_range() == promise.byte_range())
        {
            if !transparent_rethrow_chain(target_file, value, *promise) {
                transparent = false;
            }
            promise_names.push(target_file.text(name));
        }
    }
    if !transparent {
        return None;
    }
    let returned = returns.iter().any(|statement| {
        nth(*statement, 0).is_some_and(|value| {
            subtree_has(value, &|n| n.byte_range() == promise.byte_range())
                || (value.kind() == "identifier"
                    && promise_names.contains(&target_file.text(value)))
        })
    });
    if !returned {
        return None;
    }
    Some((resource, load_resolves))
}

fn module_static_string(files: &Files, file: &File, node: Ast<'_>, depth: usize) -> Option<String> {
    if depth > 4 {
        return None;
    }
    let node = unwrap_expr(node);
    if let Some(Value::String(value)) = literal(file, node) {
        return Some(value);
    }
    match node.kind() {
        "binary_expression" => {
            if field(node, "operator").map(|op| file.text(op)) != Some("+") {
                return None;
            }
            let left = module_static_string(files, file, field(node, "left")?, depth + 1)?;
            let right = module_static_string(files, file, field(node, "right")?, depth + 1)?;
            Some(left + &right)
        }
        "template_string" => {
            let mut out = String::new();
            for child in children(node) {
                match child.kind() {
                    "string_fragment" => out.push_str(file.text(child)),
                    "template_substitution" => out.push_str(&module_static_string(
                        files,
                        file,
                        nth(child, 0)?,
                        depth + 1,
                    )?),
                    _ => {}
                }
            }
            Some(out)
        }
        "identifier" => {
            let resolved = symbol(files, file, file.text(node))?;
            let target = resolved.0;
            let decl = find_variable_declarator(target, target.tree.root_node(), resolved.1)?;
            module_static_string(files, target, field(decl, "value")?, depth + 1)
        }
        _ => None,
    }
}

fn listener_always_calls(
    files: &Files,
    file: &File,
    listener: Ast<'_>,
    name: &str,
    depth: usize,
) -> bool {
    if depth > 2 {
        return false;
    }
    let listener = unwrap_expr(listener);
    if listener.kind() == "identifier" {
        let text = file.text(listener);
        if text == name {
            return true;
        }
        let Some(resolved) = symbol(files, file, text) else {
            return false;
        };
        let Some(target) = Some(resolved.0) else {
            return false;
        };
        if let Some(decl) = find_variable_declarator(target, target.tree.root_node(), resolved.1)
            && let Some(value) = field(decl, "value")
        {
            return listener_always_calls(files, target, value, name, depth + 1);
        }
        if let Some(function) = function_decl(target, resolved.1) {
            return listener_always_calls(files, target, function, name, depth + 1);
        }
        return false;
    }
    if !matches!(
        listener.kind(),
        "arrow_function" | "function" | "function_declaration" | "function_expression"
    ) {
        return false;
    }
    let body = field(listener, "body").unwrap_or(listener);
    if is_direct_call(file, unwrap_expr(body), name) {
        return true;
    }
    if body.kind() != "statement_block" {
        return false;
    }
    statements_always_call(file, body, name)
}

fn is_direct_call(file: &File, node: Ast<'_>, name: &str) -> bool {
    node.kind() == "call_expression"
        && field(node, "function")
            .is_some_and(|function| function.kind() == "identifier" && file.text(function) == name)
}

fn statements_always_call(file: &File, body: Ast<'_>, name: &str) -> bool {
    for statement in children(body) {
        match statement.kind() {
            "expression_statement"
                if is_direct_call(
                    file,
                    nth(statement, 0).map(unwrap_expr).unwrap_or(statement),
                    name,
                ) =>
            {
                return true;
            }
            "if_statement" => {
                let consequence = field(statement, "consequence");
                let alternative = field(statement, "alternative");
                if consequence.is_some_and(|node| statements_always_call(file, node, name))
                    && alternative.is_some_and(|node| statements_always_call(file, node, name))
                {
                    return true;
                }
                // A conditional rejection/return may prevent a later resolve. Without a
                // small control-flow proof the listener is not unconditional evidence.
                return false;
            }
            _ => {}
        }
    }
    false
}
