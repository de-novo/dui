//! Adds the edges of click handlers that navigate with React Router.

use super::{
    expressions::descendants,
    markup::{jsx_at, jsx_attr, open_tag},
    paths::internal_route,
    static_values::static_string,
};
use crate::{
    symbols::{Files, literal},
    syntax::{File, children, field, first, unwrap_expr},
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

fn navigate_names(file: &File, function: Ast<'_>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let Some(body) = field(function, "body") else {
        return names;
    };
    if body.kind() != "statement_block" {
        return names;
    }
    for variable in declaration_list(body) {
        if variable.kind() != "variable_declarator" {
            continue;
        }
        let Some(name) = file.name(variable, "name") else {
            continue;
        };
        let Some(call) = field(variable, "value")
            .map(unwrap_expr)
            .filter(|value| value.kind() == "call_expression")
        else {
            continue;
        };
        let Some(callee) = field(call, "function").map(unwrap_expr) else {
            continue;
        };
        if callee.kind() == "identifier"
            && react_router_export(file, file.text(callee), "useNavigate")
        {
            names.insert(name.to_owned());
        }
    }
    names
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

pub(super) fn edge_text(file: &File, expression: Option<Ast<'_>>) -> m::Expr {
    expression
        .and_then(|expression| literal(file, unwrap_expr(expression)))
        .map(|value| m::Expr::Literal { value })
        .unwrap_or_else(|| m::Expr::Opaque {
            text: expression
                .map(|expression| file.text(expression).into())
                .unwrap_or_default(),
            reads: vec![],
        })
}

pub(super) fn discover_navigate_edges(files: &Files, model: &mut m::SourceModel) {
    let mut additions = Vec::new();
    for component in &model.components {
        let Some((path, name)) = component.id.rsplit_once('#') else {
            continue;
        };
        let Some(file) = files.get(path) else {
            continue;
        };
        if !file.src.contains("useNavigate") {
            continue;
        }
        let Some((_, function)) = file.functions().into_iter().find(|(n, _)| *n == name) else {
            continue;
        };
        let navigate = navigate_names(file, function);
        if navigate.is_empty() {
            continue;
        }
        let mut nodes = vec![&component.root];
        while let Some(node) = nodes.pop() {
            nodes.extend(node.children());
            if !matches!(
                node,
                m::Node::Element(_) | m::Node::Instance(_) | m::Node::Placeholder(_)
            ) {
                continue;
            }
            let location = node.location();
            if location.file != file.path {
                continue;
            }
            let Some(jsx) = jsx_at(file, location) else {
                continue;
            };
            let open = open_tag(jsx);
            let Some(trigger) = jsx_attr(file, open, "onClick").map(unwrap_expr) else {
                continue;
            };
            let handler = match trigger.kind() {
                "identifier" => handler_function(file, function, file.text(trigger)),
                "arrow_function" | "function_expression" => Some(trigger),
                _ => None,
            };
            let Some(handler) = handler else {
                continue;
            };
            for (index, call) in navigate_calls(file, handler, &navigate)
                .into_iter()
                .enumerate()
            {
                let argument = field(call, "arguments").and_then(first);
                let to = argument
                    .and_then(|argument| static_string(files, file, argument))
                    .filter(|route| internal_route(route))
                    .map(|route| m::EdgeTarget::Route { route })
                    .unwrap_or_else(|| m::EdgeTarget::Opaque {
                        expr: edge_text(file, argument),
                    });
                additions.push(m::Edge {
                    id: if index == 0 {
                        format!("{}:navigate", node.id())
                    } else {
                        format!("{}:navigate.{}", node.id(), index + 1)
                    },
                    from: node.id().into(),
                    kind: m::EdgeKind::Navigate,
                    to,
                    origin: m::Origin::Syntax,
                    location: file.loc(call),
                });
            }
        }
    }
    let existing: BTreeSet<String> = model.edges.iter().map(|edge| edge.id.clone()).collect();
    additions.retain(|edge| !existing.contains(&edge.id));
    model.edges.extend(additions);
}
