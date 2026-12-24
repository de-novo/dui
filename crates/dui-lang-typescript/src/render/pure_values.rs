//! Hands project expressions to the pure compiler with the names this component sees.

use super::Context;
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

impl Context<'_> {
    pub(crate) fn pure_host_scope(&self) -> crate::pure::HostScope {
        let mut names = BTreeMap::new();
        for (name, value) in &self.constants {
            names.insert(
                name.clone(),
                m::Expr::Literal {
                    value: value.clone(),
                },
            );
        }
        for slot in self.slots {
            names.insert(
                slot.name.clone(),
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                },
            );
        }
        for (name, list, path) in &self.items {
            names.insert(
                name.clone(),
                m::Expr::Item {
                    list: list.clone(),
                    path: path.clone(),
                },
            );
        }
        for scope in &self.bindings {
            for name in scope {
                names.insert(
                    name.clone(),
                    m::Expr::Binding {
                        name: name.clone(),
                        path: vec![],
                    },
                );
            }
        }
        crate::pure::HostScope {
            path: self.file.path.clone(),
            names,
        }
    }

    fn record_pure_diagnostics(&self, diagnostics: Vec<m::Diagnostic>) {
        if diagnostics.is_empty() {
            return;
        }
        let mut pending = self.pending_diagnostics.borrow_mut();
        for diagnostic in diagnostics {
            if !pending.contains(&diagnostic) {
                pending.push(diagnostic);
            }
        }
    }

    pub(super) fn pure_expression(&self, n: Ast<'_>) -> Option<m::Expr> {
        let mut compiler = crate::pure::Compiler::new(self.files, Some(self.pure_host_scope()));
        let expr = if n.kind() == "call_expression" {
            compiler.compile_render_call(self.file, n)
        } else {
            compiler.compile_render_expression(self.file, n)
        };
        self.record_pure_diagnostics(compiler.take_diagnostics());
        expr
    }

    pub(super) fn pure_expression_lazy(&self, n: Ast<'_>) -> Option<m::Expr> {
        let mut compiler = crate::pure::Compiler::new(self.files, Some(self.pure_host_scope()));
        let expr = compiler.compile_render_expression_lazy(self.file, n);
        self.record_pure_diagnostics(compiler.take_diagnostics());
        expr
    }

    pub(super) fn pure_expression_with_locals(
        &self,
        n: Ast<'_>,
        locals: &BTreeMap<String, m::Expr>,
    ) -> Option<m::Expr> {
        if locals.is_empty() {
            return self.pure_expression(n);
        }
        let mut host = self.pure_host_scope();
        for (name, expr) in locals {
            host.names.insert(name.clone(), expr.clone());
        }
        let mut compiler = crate::pure::Compiler::new(self.files, Some(host.clone()));
        let expr = if n.kind() == "call_expression" {
            compiler.compile_render_call(self.file, n)
        } else {
            compiler
                .compile_render_expression(self.file, n)
                .or_else(|| {
                    let mut lazy = crate::pure::Compiler::new(self.files, Some(host.clone()));
                    let expr = lazy.compile_render_expression_lazy(self.file, n);
                    self.record_pure_diagnostics(lazy.take_diagnostics());
                    expr
                })
        };
        self.record_pure_diagnostics(compiler.take_diagnostics());
        expr
    }
}
