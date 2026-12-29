//! Makes navigation edges of the calls that change the route.

use super::{paths::internal_route, static_values::static_string};
use crate::{
    symbols::{Files, literal},
    syntax::{File, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

/// One edge for each call. The first argument of a call is where it leads.
pub(super) fn call_edges<'a>(
    files: &'a Files,
    file: &'a File,
    from: &str,
    suffix: &str,
    calls: Vec<Ast<'a>>,
) -> impl Iterator<Item = m::Edge> {
    calls.into_iter().enumerate().map(move |(index, call)| {
        let argument = field(call, "arguments").and_then(first);
        m::Edge {
            id: if index == 0 {
                format!("{from}:{suffix}")
            } else {
                format!("{from}:{suffix}.{}", index + 1)
            },
            from: from.into(),
            kind: m::EdgeKind::Navigate,
            to: destination(files, file, argument),
            address: None,
            origin: m::Origin::Syntax,
            location: file.loc(call),
        }
    })
}

fn destination(files: &Files, file: &File, argument: Option<Ast<'_>>) -> m::EdgeTarget {
    argument
        .and_then(|argument| static_string(files, file, argument))
        .filter(|route| internal_route(route))
        .map(|route| m::EdgeTarget::Route { route })
        .unwrap_or_else(|| m::EdgeTarget::Opaque {
            expr: edge_text(file, argument),
        })
}

fn edge_text(file: &File, expression: Option<Ast<'_>>) -> m::Expr {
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

pub(super) fn add_missing(model: &mut m::SourceModel, mut edges: Vec<m::Edge>) {
    let existing: BTreeSet<&str> = model.edges.iter().map(|edge| edge.id.as_str()).collect();
    edges.retain(|edge| !existing.contains(edge.id.as_str()));
    model.edges.extend(edges);
}
