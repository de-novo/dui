//! Owns lowering a function to parameters and a body.

use super::{
    Compiler, MAX_DEPTH,
    binding_patterns::parameter_list,
    lexical::Lexical,
    opacity::{has_opaque, is_opaque, opaque_allowed_as_recursion, opaque_only_in_lazy_arms},
};
use crate::syntax::{File, children, field};
use dui_core::source_model as m;
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

impl<'a> Compiler<'a> {
    pub(super) fn function_node(
        &mut self,
        file: &File,
        function: Ast<'_>,
        outer: Lexical,
        host_active: bool,
        depth: usize,
    ) -> Option<m::Expr> {
        if depth >= MAX_DEPTH
            || !self.spend()
            || !matches!(
                function.kind(),
                "arrow_function" | "function_expression" | "function_declaration"
            )
            || children(function)
                .iter()
                .any(|child| child.kind() == "async")
        {
            return None;
        }
        let parameters = parameter_list(file, function)?;
        let mut inner = outer;
        inner.program_mutables.clear();
        let mut param_names = BTreeSet::new();
        let mut patterns = Vec::new();
        for (pattern, names) in parameters {
            for name in names {
                inner = inner.with(&name);
                inner.program_mutables.insert(name.clone());
                param_names.insert(name);
            }
            patterns.push(pattern);
        }
        inner
            .copy_mutable_objects
            .retain(|name| param_names.contains(name));
        let body = field(function, "body")?;
        let body = if body.kind() == "statement_block" {
            let chain = self
                .memo_body(file, body, &inner, host_active, depth + 1)
                .or_else(|| {
                    self.statements_expression(file, children(body), &inner, host_active, depth + 1)
                });
            match chain {
                Some(expr) if has_opaque(&expr) => self
                    .program_body(file, body, &inner, host_active, depth + 1)
                    .unwrap_or(expr),
                Some(expr) => expr,
                None => self.program_body(file, body, &inner, host_active, depth + 1)?,
            }
        } else {
            self.expression(file, body, &inner, host_active, depth + 1)
        };
        let active_names: BTreeSet<String> =
            self.active.keys().map(|(_, name)| name.clone()).collect();
        if is_opaque(&body)
            || (!opaque_allowed_as_recursion(&body, &active_names)
                && !opaque_only_in_lazy_arms(&body))
        {
            return None;
        }
        Some(m::Expr::Function {
            parameters: patterns,
            body: Box::new(body),
        })
    }
}
