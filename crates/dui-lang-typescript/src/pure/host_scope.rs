//! Owns the values the calling render scope provides and the reads of them in unproven code.

use super::{Compiler, lexical::Lexical};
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

impl<'a> Compiler<'a> {
    pub(super) fn host_value(&self, file: &File, name: &str, host_active: bool) -> Option<m::Expr> {
        if !host_active {
            return None;
        }
        let host = self.host.as_ref()?;
        (host.path == file.path).then(|| host.names.get(name).cloned())?
    }

    fn host_chain_expression(
        &self,
        file: &File,
        node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
    ) -> Option<m::Expr> {
        let mut current = unwrap_expr(node);
        let mut path = Vec::new();
        while matches!(current.kind(), "member_expression" | "subscript_expression") {
            if current.kind() == "member_expression" {
                path.push(file.name(current, "property")?.to_owned());
            } else {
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
            current = unwrap_expr(field(current, "object")?);
        }
        if !matches!(
            current.kind(),
            "identifier" | "shorthand_property_identifier"
        ) {
            return None;
        }
        let name = file.text(current);
        if lexical.contains(name) {
            return None;
        }
        let mut expr = self.host_value(file, name, host_active)?;
        for key in path.into_iter().rev() {
            expr = m::Expr::Index {
                object: Box::new(expr),
                key: Box::new(m::Expr::Literal { value: key.into() }),
            };
        }
        Some(expr)
    }

    fn collect_opaque_reads(
        &self,
        file: &File,
        node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
        reads: &mut Vec<m::Expr>,
    ) {
        if depth >= 24 {
            return;
        }
        let node = unwrap_expr(node);
        if matches!(
            node.kind(),
            "arrow_function" | "function_expression" | "function_declaration"
        ) {
            return;
        }
        if let Some(expr) = self.host_chain_expression(file, node, lexical, host_active) {
            crate::render::push_direct_reads(&expr, reads);
            reads.dedup();
            return;
        }
        for child in children(node) {
            let next = if child.kind() == "arguments" {
                depth
            } else {
                depth + 1
            };
            self.collect_opaque_reads(file, child, lexical, host_active, next, reads);
        }
    }

    pub(super) fn opaque_expr(
        &self,
        file: &File,
        node: Ast<'_>,
        lexical: &Lexical,
        host_active: bool,
        depth: usize,
    ) -> m::Expr {
        let mut reads = Vec::new();
        self.collect_opaque_reads(file, node, lexical, host_active, depth, &mut reads);
        m::Expr::Opaque {
            text: file.text(node).into(),
            reads,
        }
    }
}
