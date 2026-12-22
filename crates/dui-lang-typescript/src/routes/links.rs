//! Resolves the targets of links whose address is a constant expression.

use super::{
    markup::{jsx_at, jsx_attr, open_tag},
    paths::internal_route,
    static_values::static_string,
};
use crate::{symbols::Files, syntax::File};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

fn link_key(file: &File, open: Ast<'_>) -> Option<&'static str> {
    let name = file.name(open, "name")?;
    if name == "a" {
        return Some("href");
    }
    let (module, exported) = file.bindings.get(name)?;
    if module == "next/link" && exported == "default" {
        return Some("href");
    }
    (matches!(
        module.as_str(),
        "react-router" | "react-router-dom" | "react-router/dom"
    ) && matches!(exported.as_str(), "Link" | "NavLink"))
    .then_some("to")
}

pub(super) fn resolve_link_targets(files: &Files, model: &mut m::SourceModel) {
    for edge in &mut model.edges {
        if edge.kind != m::EdgeKind::Link || !matches!(edge.to, m::EdgeTarget::Opaque { .. }) {
            continue;
        }
        let Some(file) = files.get(&edge.location.file) else {
            continue;
        };
        let Some(jsx) = jsx_at(file, &edge.location) else {
            continue;
        };
        let open = open_tag(jsx);
        let Some(key) = link_key(file, open) else {
            continue;
        };
        let Some(target) = jsx_attr(file, open, key) else {
            continue;
        };
        if let Some(route) = static_string(files, file, target)
            && internal_route(&route)
        {
            edge.to = m::EdgeTarget::Route { route };
        }
    }
}
