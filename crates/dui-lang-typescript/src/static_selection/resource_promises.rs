//! Recognizes a promise that settles with the load of one script.

use super::{
    super::{
        symbols::{Files, literal, symbol},
        syntax::{File, children, unwrap_expr},
    },
    syntax_queries::{
        collect_kind, find_variable_declarator, function_decl, nth, parameter_text,
        project_function, subtree_has,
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

/// The script a function loads and whether its promise surely resolves on load. The promise must
/// reject when the script fails, and the function must return it.
pub(super) fn resource_promise(files: &Files, file: &File, name: &str) -> Option<(String, bool)> {
    let (file, function) = project_function(files, file, name)?;
    let body = field(function, "body").unwrap_or(function);
    let promise = sole_promise(file, body)?;
    let executor = nth(field(promise, "arguments")?, 0).map(unwrap_expr)?;
    let parameters = children(field(executor, "parameters")?);
    let resolve = parameter_text(file, *parameters.first()?)?;
    let reject = parameter_text(file, *parameters.get(1)?)?;
    let body_of_executor = field(executor, "body").unwrap_or(executor);
    let script = script_element(file, body_of_executor)?;
    let resource = assigned_source(files, file, body_of_executor, script)?;
    let settles_on = |event: &str, settle: &str| {
        listeners(file, body_of_executor, script, event)
            .into_iter()
            .any(|listener| listener_always_calls(files, file, listener, settle, 0))
    };
    (settles_on("error", reject) && returns_promise(file, body, promise))
        .then(|| (resource, settles_on("load", resolve)))
}

fn sole_promise<'a>(file: &File, body: Ast<'a>) -> Option<Ast<'a>> {
    let mut created = Vec::new();
    collect_kind(body, "new_expression", &mut created);
    let mut promises = created
        .into_iter()
        .filter(|node| field(*node, "constructor").is_some_and(|c| file.text(c) == "Promise"));
    promises.next().filter(|_| promises.next().is_none())
}

/// The variable that holds `document.createElement("script")`.
fn script_element<'a>(file: &'a File, body: Ast<'a>) -> Option<&'a str> {
    let creates_script = |node: Ast<'_>| {
        node.kind() == "call_expression"
            && field(node, "function").is_some_and(|function| {
                function.kind() == "member_expression"
                    && file.name(function, "property") == Some("createElement")
            })
            && nth(field(node, "arguments").unwrap_or(node), 0)
                .and_then(|argument| literal(file, unwrap_expr(argument)))
                == Some(Value::String("script".into()))
    };
    let mut declarators = Vec::new();
    collect_kind(body, "variable_declarator", &mut declarators);
    declarators
        .into_iter()
        .find(|declarator| {
            field(*declarator, "value").is_some_and(|value| subtree_has(value, &creates_script))
        })
        .and_then(|declarator| file.name(declarator, "name"))
}

/// The URL of the last `element.src = ..`.
fn assigned_source(files: &Files, file: &File, body: Ast<'_>, element: &str) -> Option<String> {
    let mut assignments = Vec::new();
    collect_kind(body, "assignment_expression", &mut assignments);
    let source = assignments.into_iter().rfind(|assignment| {
        field(*assignment, "left").is_some_and(|left| is_member(file, left, element, "src"))
    })?;
    module_static_string(files, file, field(source, "right")?, 0)
}

fn is_member(file: &File, node: Ast<'_>, object: &str, property: &str) -> bool {
    node.kind() == "member_expression"
        && file.name(node, "property") == Some(property)
        && field(node, "object").is_some_and(|node| file.text(node) == object)
}

/// The functions `element` calls on `event`.
fn listeners<'a>(file: &File, body: Ast<'a>, element: &str, event: &str) -> Vec<Ast<'a>> {
    let mut calls = Vec::new();
    collect_kind(body, "call_expression", &mut calls);
    calls
        .into_iter()
        .filter(|call| {
            field(*call, "function")
                .is_some_and(|function| is_member(file, function, element, "addEventListener"))
        })
        .filter_map(|call| {
            let arguments = field(call, "arguments").unwrap_or(call);
            let name = literal(file, unwrap_expr(nth(arguments, 0)?))?;
            (name.as_str() == Some(event)).then(|| nth(arguments, 1).map(unwrap_expr))?
        })
        .collect()
}

/// A cached promise variable is dataflow only when at least one return exposes the same
/// construction. Direct `return new Promise` is also accepted.
fn returns_promise(file: &File, body: Ast<'_>, promise: Ast<'_>) -> bool {
    let holds_promise =
        |value: Ast<'_>| subtree_has(value, &|node| node.byte_range() == promise.byte_range());
    let mut bindings = Vec::new();
    collect_kind(body, "assignment_expression", &mut bindings);
    collect_kind(body, "variable_declarator", &mut bindings);
    let mut names = Vec::new();
    for binding in bindings {
        let (name, value) = if binding.kind() == "assignment_expression" {
            (field(binding, "left"), field(binding, "right"))
        } else {
            (field(binding, "name"), field(binding, "value"))
        };
        if let (Some(name), Some(value)) = (name, value)
            && name.kind() == "identifier"
            && holds_promise(value)
        {
            if !transparent_rethrow_chain(file, value, promise) {
                return false;
            }
            names.push(file.text(name));
        }
    }
    let mut returns = Vec::new();
    collect_kind(body, "return_statement", &mut returns);
    returns.into_iter().any(|statement| {
        nth(statement, 0).is_some_and(|value| {
            holds_promise(value)
                || (value.kind() == "identifier" && names.contains(&file.text(value)))
        })
    })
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
