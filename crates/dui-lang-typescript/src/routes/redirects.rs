//! Adds the edges of components that redirect with `next/navigation`.

use super::edges::{add_missing, call_edges};
use crate::{
    symbols::Files,
    syntax::{File, children, field},
};
use dui_core::source_model as m;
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
        if let Some((file, body)) = redirecting_body(files, component) {
            let mut calls = Vec::new();
            collect_next_redirect_calls(file, body, &mut calls);
            additions.extend(call_edges(
                files,
                file,
                component.root.id(),
                "redirect",
                calls,
            ));
        }
    }
    add_missing(model, additions);
}

/// The body of a component in a file that can redirect.
fn redirecting_body<'a>(files: &'a Files, component: &m::Component) -> Option<(&'a File, Ast<'a>)> {
    let (path, name) = component.id.rsplit_once('#')?;
    let file = files.get(path)?;
    if !file
        .bindings
        .values()
        .any(|(module, _)| module == "next/navigation")
    {
        return None;
    }
    let body = field(file.component_declaration(name)?, "body")?;
    Some((file, body))
}
