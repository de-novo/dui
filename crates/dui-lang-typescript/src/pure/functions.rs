//! Owns lowering a function to parameters and a body.

use super::{
    Compiler, MAX_DEPTH,
    binding_patterns::parameter_list,
    lexical::Scope,
    opacity::{has_opaque, is_opaque, opaque_allowed_as_recursion, opaque_only_in_lazy_arms},
};
use crate::syntax::{children, field};
use dui_core::source_model as m;
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

pub(super) fn is_function(node: Ast<'_>) -> bool {
    matches!(
        node.kind(),
        "arrow_function" | "function_expression" | "function_declaration"
    )
}

impl<'a> Compiler<'a> {
    pub(super) fn function_node(&mut self, scope: Scope<'_>, function: Ast<'_>) -> Option<m::Expr> {
        if scope.depth >= MAX_DEPTH
            || !self.spend()
            || !is_function(function)
            || children(function)
                .iter()
                .any(|child| child.kind() == "async")
        {
            return None;
        }
        let (parameters, names): (Vec<_>, Vec<_>) =
            parameter_list(scope.file, function)?.into_iter().unzip();
        let mut inner = scope.lexical.clone();
        inner.program_mutables.clear();
        for name in names.into_iter().flatten() {
            inner = inner.with(&name);
            inner.program_mutables.insert(name);
        }
        inner
            .copy_mutable_objects
            .retain(|name| inner.program_mutables.contains(name));
        let body = self.function_body(
            scope.deeper().with_lexical(&inner),
            field(function, "body")?,
        )?;
        let active_names: BTreeSet<String> =
            self.active.keys().map(|(_, name)| name.clone()).collect();
        if is_opaque(&body)
            || (!opaque_allowed_as_recursion(&body, &active_names)
                && !opaque_only_in_lazy_arms(&body))
        {
            return None;
        }
        Some(m::Expr::Function {
            parameters,
            body: Box::new(body),
        })
    }

    /// The value a function body returns. A nested expression is preferred; a program is used
    /// when the body loops or mutates, or when the expression has unproven parts.
    pub(super) fn function_body(&mut self, scope: Scope<'_>, body: Ast<'_>) -> Option<m::Expr> {
        if body.kind() != "statement_block" {
            return Some(self.expression(scope, body));
        }
        let nested = self
            .memo_body(scope, body)
            .or_else(|| self.statements_expression(scope, &children(body)));
        match nested {
            Some(expr) if has_opaque(&expr) => Some(self.program_body(scope, body).unwrap_or(expr)),
            Some(expr) => Some(expr),
            None => self.program_body(scope, body),
        }
    }
}
