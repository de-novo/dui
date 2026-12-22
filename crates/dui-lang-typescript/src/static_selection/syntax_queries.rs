//! Finds calls, declarations and parameters in syntax.

use super::super::{
    symbols::{Files, symbol},
    syntax::{File, children, unwrap_expr},
};
use crate::syntax::{field, first};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

pub(super) fn is_react_hook(file: &File, call: Ast<'_>, name: &str) -> bool {
    if call.kind() != "call_expression" {
        return false;
    }
    let Some(function) = field(call, "function") else {
        return false;
    };
    (function.kind() == "identifier" && file.text(function) == name)
        || (function.kind() == "member_expression" && file.name(function, "property") == Some(name))
}

pub(super) fn walk_all<'a>(node: Ast<'a>, visit: &mut impl FnMut(Ast<'a>)) {
    visit(node);
    for child in children(node) {
        walk_all(child, visit);
    }
}

/// The first answer in source order.
pub(super) fn find_in<'a, T>(
    node: Ast<'a>,
    find: &mut impl FnMut(Ast<'a>) -> Option<T>,
) -> Option<T> {
    find(node).or_else(|| {
        children(node)
            .into_iter()
            .find_map(|child| find_in(child, find))
    })
}

pub(super) fn descendant_of(node: Ast<'_>, ancestor: Ast<'_>) -> bool {
    let mut current = Some(node);
    while let Some(item) = current {
        if item.id() == ancestor.id() {
            return true;
        }
        current = item.parent();
    }
    false
}

pub(super) fn enclosing_function(mut node: Ast<'_>) -> Option<Ast<'_>> {
    while let Some(parent) = node.parent() {
        if matches!(
            parent.kind(),
            "function_declaration" | "function_expression" | "arrow_function" | "method_definition"
        ) {
            return Some(parent);
        }
        node = parent;
    }
    None
}

pub(super) fn find_declarator<'a>(file: &File, root: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let mut found = None;
    walk_all(root, &mut |node| {
        if found.is_none()
            && node.kind() == "variable_declarator"
            && field(node, "name").is_some_and(|pattern| {
                file.text(pattern) == name
                    || children(pattern)
                        .into_iter()
                        .any(|child| child.kind() == "identifier" && file.text(child) == name)
            })
        {
            found = Some(node);
        }
    });
    found
}

pub(super) fn tree_uses_ident(file: &File, node: Ast<'_>, ident: &str) -> bool {
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        if node.kind() == "identifier" && file.text(node) == ident {
            return true;
        }
        pending.extend(children(node));
    }
    false
}

pub(super) fn parameter_names<'a>(file: &'a File, function: Ast<'a>) -> Option<Vec<&'a str>> {
    let parameters = field(function, "parameters")?;
    let mut out = Vec::new();
    for parameter in children(parameters) {
        let name = match parameter.kind() {
            "identifier" => Some(file.text(parameter)),
            "required_parameter" | "optional_parameter" => file
                .name(parameter, "pattern")
                .or_else(|| file.name(parameter, "name")),
            _ => None,
        }?;
        out.push(name);
    }
    Some(out)
}

pub(super) fn call_node(node: Ast<'_>) -> Option<Ast<'_>> {
    let node = unwrap_await(node);
    (node.kind() == "call_expression").then_some(node)
}

pub(super) fn unwrap_await(mut node: Ast<'_>) -> Ast<'_> {
    loop {
        node = unwrap_expr(node);
        if node.kind() == "await_expression" {
            let Some(child) = first(node) else {
                return node;
            };
            node = child;
            continue;
        }
        return node;
    }
}

pub(super) fn callee_name<'a>(file: &'a File, call: Ast<'a>) -> Option<&'a str> {
    let function = field(call, "function")?;
    (function.kind() == "identifier").then(|| file.text(function))
}

pub(super) fn first_arg(call: Ast<'_>) -> Option<Ast<'_>> {
    field(call, "arguments").and_then(first)
}

pub(super) fn sole_argument(call: Ast<'_>) -> Option<Ast<'_>> {
    let args = children(field(call, "arguments")?);
    match args.as_slice() {
        [arg] => Some(unwrap_expr(*arg)),
        _ => None,
    }
}

// An unresolved or shadowed function name is not evidence for the built-in JSON response path.
pub(super) fn locally_shadowed(file: &File, node: Ast<'_>, name: &str) -> bool {
    let mut ancestor = node.parent();
    while let Some(scope) = ancestor {
        if matches!(scope.kind(), "statement_block" | "switch_body")
            && scope_binds(file, scope, name)
        {
            return true;
        }
        if super::super::symbols::binding_names(
            file,
            field(scope, "parameters").or_else(|| field(scope, "parameter")),
        )
        .contains(name)
        {
            return true;
        }
        ancestor = scope.parent();
    }
    false
}

pub(super) fn scope_binds(file: &File, scope: Ast<'_>, name: &str) -> bool {
    let mut pending = children(scope);
    while let Some(node) = pending.pop() {
        match node.kind() {
            "function_declaration" | "generator_function_declaration" | "class_declaration" => {
                if file.name(node, "name") == Some(name) {
                    return true;
                }
            }
            "function_expression"
            | "arrow_function"
            | "generator_function"
            | "method_definition"
            | "class" => {}
            "variable_declarator" => {
                if super::super::symbols::binding_names(file, field(node, "name")).contains(name) {
                    return true;
                }
            }
            _ => pending.extend(children(node)),
        }
    }
    false
}

pub(super) fn sole_parameter<'a>(file: &'a File, decl: Ast<'a>) -> Option<&'a str> {
    let params = field(decl, "parameters")?;
    let parts: Vec<Ast<'a>> = if params.kind() == "identifier" {
        vec![params]
    } else {
        children(params)
    };
    let formals: Vec<Ast<'a>> = parts
        .into_iter()
        .filter(|node| {
            matches!(
                node.kind(),
                "identifier" | "required_parameter" | "optional_parameter"
            )
        })
        .collect();
    let [formal] = formals.as_slice() else {
        return None;
    };
    match formal.kind() {
        "identifier" => Some(file.text(*formal)),
        _ => file
            .name(*formal, "pattern")
            .or_else(|| file.name(*formal, "name")),
    }
}

pub(super) fn returns_in(body: Ast<'_>) -> Vec<Ast<'_>> {
    let mut out = Vec::new();
    fn walk<'a>(node: Ast<'a>, root: bool, out: &mut Vec<Ast<'a>>) {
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
        if node.kind() == "return_statement" {
            out.push(node);
        }
        for child in children(node) {
            walk(child, false, out);
        }
    }
    walk(body, true, &mut out);
    out
}

pub(super) fn function_decl<'a>(file: &'a File, name: &str) -> Option<Ast<'a>> {
    file.declarations().into_iter().find(|node| {
        file.name(*node, "name") == Some(name)
            && matches!(
                node.kind(),
                "function_declaration" | "generator_function_declaration"
            )
    })
}

/// The function that `name` stands for in `file`, with the file that declares it.
pub(super) fn project_function<'a>(
    files: &'a Files,
    file: &'a File,
    name: &'a str,
) -> Option<(&'a File, Ast<'a>)> {
    let (target, export) = symbol(files, file, name)?;
    let function = find_variable_declarator(target, target.tree.root_node(), export)
        .and_then(|declarator| function_value(declarator))
        .or_else(|| function_decl(target, export))?;
    Some((target, function))
}

/// The function a variable is initialized with.
pub(super) fn function_value(declarator: Ast<'_>) -> Option<Ast<'_>> {
    field(declarator, "value")
        .map(unwrap_expr)
        .filter(|value| matches!(value.kind(), "arrow_function" | "function"))
}

/// The state name behind every setter of a `[state, setter]` pair, by setter.
pub(super) fn state_setters(
    file: &File,
    root: Ast<'_>,
    is_state_hook: impl Fn(Ast<'_>) -> bool,
) -> BTreeMap<String, String> {
    let mut declarators = Vec::new();
    collect_kind(root, "variable_declarator", &mut declarators);
    declarators
        .into_iter()
        .filter(|declarator| {
            field(*declarator, "value")
                .map(unwrap_expr)
                .is_some_and(|value| value.kind() == "call_expression" && is_state_hook(value))
        })
        .filter_map(|declarator| {
            let pattern = field(declarator, "name")?;
            if pattern.kind() != "array_pattern" {
                return None;
            }
            let [state, setter, ..] = children(pattern)[..] else {
                return None;
            };
            Some((file.text(setter).to_owned(), file.text(state).to_owned()))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Settled resource-element promise effects

pub(super) fn nth(node: Ast<'_>, index: usize) -> Option<Ast<'_>> {
    children(node).into_iter().nth(index)
}

pub(super) fn component_node<'a>(file: &'a File, component: &m::Component) -> Option<Ast<'a>> {
    let name = component.id.rsplit('#').next()?;
    if let Some(node) = function_decl(file, name) {
        return Some(node);
    }
    find_variable_declarator(file, file.tree.root_node(), name)
        .filter(|node| {
            field(*node, "value").is_some_and(|value| {
                matches!(unwrap_expr(value).kind(), "arrow_function" | "function")
            })
        })
        .map(|node| unwrap_expr(field(node, "value").unwrap_or(node)))
}

pub(super) fn scan_use_effects<'a>(file: &File, root: Ast<'a>) -> Vec<(Ast<'a>, Option<Ast<'a>>)> {
    let mut out = Vec::new();
    walk_all(root, &mut |node| {
        if node.kind() == "call_expression" && is_react_hook(file, node, "useEffect") {
            let args = field(node, "arguments").unwrap_or(node);
            if let Some(callback) = nth(args, 0).map(unwrap_expr)
                && matches!(callback.kind(), "arrow_function" | "function_expression")
            {
                out.push((callback, nth(args, 1).map(unwrap_expr)));
            }
        }
    });
    out
}

pub(super) fn walk_shallow_calls<'a>(node: Ast<'a>, out: &mut Vec<Ast<'a>>) {
    if node.kind() == "call_expression" {
        out.push(node);
    }
    for child in children(node) {
        // Continuation evidence must be in the callback itself; nested functions passed to
        // libraries are not executed as part of the chain continuation.
        if matches!(
            child.kind(),
            "arrow_function" | "function" | "function_expression"
        ) && child.id() != node.id()
        {
            continue;
        }
        walk_shallow_calls(child, out);
    }
}

pub(super) fn find_variable_declarator<'a>(
    file: &'a File,
    node: Ast<'a>,
    name: &str,
) -> Option<Ast<'a>> {
    if node.kind() == "variable_declarator" && file.name(node, "name") == Some(name) {
        return Some(node);
    }
    for child in children(node) {
        if let Some(found) = find_variable_declarator(file, child, name) {
            return Some(found);
        }
    }
    None
}

pub(super) fn subtree_has(node: Ast<'_>, pred: &impl Fn(Ast<'_>) -> bool) -> bool {
    if pred(node) {
        return true;
    }
    children(node)
        .into_iter()
        .any(|child| subtree_has(child, pred))
}

pub(super) fn parameter_text<'a>(file: &'a File, node: Ast<'a>) -> Option<&'a str> {
    match node.kind() {
        "identifier" => Some(file.text(node)),
        "required_parameter" | "optional_parameter" => file
            .name(node, "pattern")
            .or_else(|| file.name(node, "name")),
        _ => None,
    }
}

pub(super) fn collect_kind<'a>(node: Ast<'a>, kind: &str, out: &mut Vec<Ast<'a>>) {
    if node.kind() == kind {
        out.push(node)
    }
    for child in children(node) {
        collect_kind(child, kind, out)
    }
}
