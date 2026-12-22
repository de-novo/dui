//! Adds the edges of click handlers that navigate with React Router.

use super::{
    edges::{add_missing, call_edges},
    expressions::descendants,
    markup::{jsx_at, jsx_attr, open_tag},
};
use crate::{
    symbols::Files,
    syntax::{File, children, field, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

fn react_router_export(file: &File, local: &str, exported_name: &str) -> bool {
    let Some((module, exported)) = file.bindings.get(local) else {
        return false;
    };
    matches!(
        module.as_str(),
        "react-router" | "react-router-dom" | "react-router/dom"
    ) && exported == exported_name
}

fn declaration_list(body: Ast<'_>) -> Vec<Ast<'_>> {
    children(body)
        .into_iter()
        .filter(|statement| {
            matches!(
                statement.kind(),
                "lexical_declaration" | "variable_declaration"
            )
        })
        .flat_map(children)
        .collect()
}

/// The local names a component gives to what `useNavigate` returns.
fn navigate_names(file: &File, function: Ast<'_>) -> BTreeSet<String> {
    let Some(body) = field(function, "body").filter(|body| body.kind() == "statement_block") else {
        return BTreeSet::new();
    };
    declaration_list(body)
        .into_iter()
        .filter(|variable| variable.kind() == "variable_declarator")
        .filter(|variable| {
            field(*variable, "value")
                .map(unwrap_expr)
                .filter(|value| value.kind() == "call_expression")
                .and_then(|call| field(call, "function"))
                .map(unwrap_expr)
                .is_some_and(|callee| {
                    callee.kind() == "identifier"
                        && react_router_export(file, file.text(callee), "useNavigate")
                })
        })
        .filter_map(|variable| file.name(variable, "name"))
        .map(str::to_owned)
        .collect()
}

fn handler_function<'a>(file: &'a File, component: Ast<'a>, name: &str) -> Option<Ast<'a>> {
    let body = field(component, "body")?;
    if body.kind() != "statement_block" {
        return None;
    }
    for variable in declaration_list(body) {
        if variable.kind() == "variable_declarator"
            && file.name(variable, "name") == Some(name)
            && let Some(value) = field(variable, "value").map(unwrap_expr)
            && matches!(value.kind(), "arrow_function" | "function_expression")
        {
            return Some(value);
        }
    }
    children(body).into_iter().find(|statement| {
        statement.kind() == "function_declaration" && file.name(*statement, "name") == Some(name)
    })
}

fn navigate_calls<'a>(file: &File, root: Ast<'a>, names: &BTreeSet<String>) -> Vec<Ast<'a>> {
    descendants(root)
        .into_iter()
        .filter(|node| {
            node.kind() == "call_expression"
                && field(*node, "function")
                    .map(unwrap_expr)
                    .is_some_and(|function| {
                        function.kind() == "identifier" && names.contains(file.text(function))
                    })
        })
        .collect()
}

pub(super) fn discover_navigate_edges(files: &Files, model: &mut m::SourceModel) {
    let additions = model
        .components
        .iter()
        .flat_map(|component| component_edges(files, component))
        .collect();
    add_missing(model, additions);
}

fn component_edges(files: &Files, component: &m::Component) -> Vec<m::Edge> {
    let Some((file, function)) = declaring_function(files, component) else {
        return Vec::new();
    };
    let navigate = navigate_names(file, function);
    if navigate.is_empty() {
        return Vec::new();
    }
    let mut edges = Vec::new();
    let mut nodes = vec![&component.root];
    while let Some(node) = nodes.pop() {
        nodes.extend(node.children());
        if let Some(handler) = click_handler(file, function, node) {
            let calls = navigate_calls(file, handler, &navigate);
            edges.extend(call_edges(files, file, node.id(), "navigate", calls));
        }
    }
    edges
}

fn declaring_function<'a>(
    files: &'a Files,
    component: &m::Component,
) -> Option<(&'a File, Ast<'a>)> {
    let (path, name) = component.id.rsplit_once('#')?;
    let file = files
        .get(path)
        .filter(|file| file.src.contains("useNavigate"))?;
    let (_, function) = file.functions().into_iter().find(|(n, _)| *n == name)?;
    Some((file, function))
}

/// The function that runs when the element of a model node is clicked.
fn click_handler<'a>(file: &'a File, component: Ast<'a>, node: &m::Node) -> Option<Ast<'a>> {
    let location = node.location();
    let has_element = matches!(
        node,
        m::Node::Element(_) | m::Node::Instance(_) | m::Node::Placeholder(_)
    );
    if !has_element || location.file != file.path {
        return None;
    }
    let open = open_tag(jsx_at(file, location)?);
    let trigger = unwrap_expr(jsx_attr(file, open, "onClick")?);
    match trigger.kind() {
        "identifier" => handler_function(file, component, file.text(trigger)),
        "arrow_function" | "function_expression" => Some(trigger),
        _ => None,
    }
}
