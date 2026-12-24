//! Owns the values the calling render scope provides and the reads of them in unproven code.

use super::{
    Compiler,
    lexical::Scope,
    model_values::{index, literal},
};
use crate::syntax::{File, children, field, unwrap_expr};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

/// Values visible in the render scope that called the pure compiler. They are host
/// facts, not module captures: project functions compiled in another file never see them.
#[derive(Clone)]
pub(crate) struct HostScope {
    pub path: String,
    pub names: BTreeMap<String, m::Expr>,
}

/// `object.a["b"]` as the object and the keys read from it, innermost first.
fn constant_path<'n>(file: &File, node: Ast<'n>) -> Option<(Ast<'n>, Vec<String>)> {
    let mut current = unwrap_expr(node);
    let mut path = Vec::new();
    loop {
        match current.kind() {
            "member_expression" => path.push(file.name(current, "property")?.to_owned()),
            "subscript_expression" => {
                let index = unwrap_expr(field(current, "index")?);
                if index.kind() != "string" && index.kind() != "number" {
                    return None;
                }
                path.push(match crate::render::static_literal(file, index)? {
                    serde_json::Value::String(value) => value,
                    serde_json::Value::Number(value) => value.to_string(),
                    _ => return None,
                });
            }
            _ => {
                path.reverse();
                return Some((current, path));
            }
        }
        current = unwrap_expr(field(current, "object")?);
    }
}

impl<'a> Compiler<'a> {
    pub(super) fn host_value(&self, scope: Scope<'_>, name: &str) -> Option<m::Expr> {
        if !scope.host_active {
            return None;
        }
        let host = self.host.as_ref()?;
        (host.path == scope.file.path).then(|| host.names.get(name).cloned())?
    }

    fn host_chain_expression(&self, scope: Scope<'_>, node: Ast<'_>) -> Option<m::Expr> {
        let (root, path) = constant_path(scope.file, node)?;
        if !matches!(root.kind(), "identifier" | "shorthand_property_identifier") {
            return None;
        }
        let name = scope.file.text(root);
        if scope.lexical.contains(name) {
            return None;
        }
        let value = self.host_value(scope, name)?;
        Some(
            path.into_iter()
                .fold(value, |object, key| index(object, literal(key), false)),
        )
    }

    fn collect_opaque_reads(&self, scope: Scope<'_>, node: Ast<'_>, reads: &mut Vec<m::Expr>) {
        if scope.depth >= 24 {
            return;
        }
        let node = unwrap_expr(node);
        if matches!(
            node.kind(),
            "arrow_function" | "function_expression" | "function_declaration"
        ) {
            return;
        }
        if let Some(expr) = self.host_chain_expression(scope, node) {
            crate::render::push_direct_reads(&expr, reads);
            reads.dedup();
            return;
        }
        for child in children(node) {
            let child_scope = if child.kind() == "arguments" {
                scope
            } else {
                scope.deeper()
            };
            self.collect_opaque_reads(child_scope, child, reads);
        }
    }

    pub(super) fn opaque_expr(&self, scope: Scope<'_>, node: Ast<'_>) -> m::Expr {
        let mut reads = Vec::new();
        self.collect_opaque_reads(scope, node, &mut reads);
        m::Expr::Opaque {
            text: scope.file.text(node).into(),
            reads,
        }
    }
}
