//! Owns resolving a name to the project declaration it refers to.

use super::{
    Compiler, MAX_DEPTH, MAX_RECURSION_UNROLL,
    lexical::Lexical,
    opacity::is_opaque,
    syntax_facts::{assignment_to, declaration_is_const},
};
use crate::{
    symbols::symbol,
    syntax::{File, field, unwrap_expr},
};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

impl<'a> Compiler<'a> {
    fn project_name_exists(&self, file: &File, name: &str) -> bool {
        file.bindings.contains_key(name)
            || file.declarations().into_iter().any(|declaration| {
                matches!(
                    declaration.kind(),
                    "function_declaration" | "variable_declarator" | "class_declaration"
                ) && file.name(declaration, "name") == Some(name)
            })
    }

    /// Resolve only a closed object literal written in one declarator. `Object.entries`
    /// exposes insertion order, so this helper deliberately does not use the model's sorted
    /// object representation; callers iterate the original syntax in source order.
    pub(super) fn static_object_literal(
        &self,
        file: &'a File,
        node: Ast<'a>,
    ) -> Option<(&'a File, Ast<'a>, bool)> {
        let node = unwrap_expr(node);
        if node.kind() == "object" {
            return Some((file, node, true));
        }
        if node.kind() != "identifier" {
            return None;
        }
        let (target, export) = symbol(self.files, file, file.text(node))?;
        let declaration = target.declarations().into_iter().find(|declaration| {
            target.name(*declaration, "name") == Some(export)
                && declaration.kind() == "variable_declarator"
        })?;
        if !declaration_is_const(target, declaration) {
            return None;
        }
        let value = unwrap_expr(field(declaration, "value")?);
        (value.kind() == "object").then_some((target, value, false))
    }

    pub(super) fn global(
        &self,
        file: &File,
        name: &str,
        lexical: &Lexical,
        host_active: bool,
    ) -> bool {
        !lexical.contains(name)
            && self.host_value(file, name, host_active).is_none()
            && !self.project_name_exists(file, name)
    }

    fn export_expression(&mut self, target: &File, export: &str, depth: usize) -> Option<m::Expr> {
        if depth >= MAX_DEPTH || !self.spend() {
            return None;
        }
        let key = (target.path.clone(), export.to_owned());
        let nesting = self.active.get(&key).copied().unwrap_or(0);
        if nesting >= MAX_RECURSION_UNROLL {
            return None;
        }
        if nesting == 0
            && let Some(cached) = self.export_cache.get(&key)
        {
            return cached.clone();
        }
        self.active.insert(key.clone(), nesting + 1);
        let result = (|| {
            let declaration = target.declarations().into_iter().find(|declaration| {
                target.name(*declaration, "name") == Some(export)
                    && matches!(
                        declaration.kind(),
                        "function_declaration" | "variable_declarator"
                    )
            })?;
            match declaration.kind() {
                "function_declaration" => {
                    if assignment_to(target, target.tree.root_node(), export) {
                        return None;
                    }
                    self.function_node(target, declaration, Lexical::default(), false, depth + 1)
                }
                "variable_declarator" => {
                    if !declaration_is_const(target, declaration) {
                        return None;
                    }
                    let value = unwrap_expr(field(declaration, "value")?);
                    if matches!(value.kind(), "arrow_function" | "function_expression") {
                        self.function_node(target, value, Lexical::default(), false, depth + 1)
                    } else {
                        let expr =
                            self.expression(target, value, &Lexical::default(), false, depth + 1);
                        (!is_opaque(&expr)).then_some(expr)
                    }
                }
                _ => None,
            }
        })();
        if nesting == 0 {
            self.active.remove(&key);
            self.export_cache.insert(key, result.clone());
        } else {
            self.active.insert(key, nesting);
        }
        result
    }

    pub(super) fn symbol_expression(
        &mut self,
        file: &File,
        name: &str,
        depth: usize,
    ) -> Option<m::Expr> {
        let (target, export) = symbol(self.files, file, name)?;
        self.export_expression(target, export, depth + 1)
    }
}
