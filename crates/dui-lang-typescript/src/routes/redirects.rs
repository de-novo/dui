//! Adds the edges of components that redirect with `next/navigation`.

use super::{navigation::edge_text, paths::internal_route, static_values::static_string};
use crate::{
    symbols::Files,
    syntax::{File, children, field, first},
};
use dui_core::source_model as m;
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

fn collect_next_redirect_calls<'a>(file: &'a File, node: Ast<'a>, out: &mut Vec<Ast<'a>>) {
    if matches!(
        node.kind(),
        "function_declaration" | "function_expression" | "arrow_function" | "method_definition"
    ) {
        return;
    }
    if crate::module_exports::next_navigation_redirect_name(file, node).is_some() {
        out.push(node);
    }
    for child in children(node) {
        collect_next_redirect_calls(file, child, out);
    }
}

pub(super) fn discover_next_redirect_edges(files: &Files, model: &mut m::SourceModel) {
    let mut additions = Vec::new();
    for component in &model.components {
        let Some((path, name)) = component.id.rsplit_once('#') else {
            continue;
        };
        let Some(file) = files.get(path) else {
            continue;
        };
        if !file
            .bindings
            .values()
            .any(|(module, _)| module == "next/navigation")
        {
            continue;
        }
        let Some(function) = file.component_declaration(name) else {
            continue;
        };
        let Some(body) = field(function, "body") else {
            continue;
        };
        let mut calls = Vec::new();
        collect_next_redirect_calls(file, body, &mut calls);
        for (index, call) in calls.into_iter().enumerate() {
            let argument = field(call, "arguments").and_then(first);
            let to = argument
                .and_then(|argument| static_string(files, file, argument))
                .filter(|route| internal_route(route))
                .map(|route| m::EdgeTarget::Route { route })
                .unwrap_or_else(|| m::EdgeTarget::Opaque {
                    expr: edge_text(file, argument),
                });
            let root_id = component.root.id();
            additions.push(m::Edge {
                id: if index == 0 {
                    format!("{root_id}:redirect")
                } else {
                    format!("{root_id}:redirect.{}", index + 1)
                },
                from: root_id.into(),
                kind: m::EdgeKind::Navigate,
                to,
                origin: m::Origin::Syntax,
                location: file.loc(call),
            });
        }
    }
    let existing: BTreeSet<String> = model.edges.iter().map(|edge| edge.id.clone()).collect();
    additions.retain(|edge| !existing.contains(&edge.id));
    model.edges.extend(additions);
}
