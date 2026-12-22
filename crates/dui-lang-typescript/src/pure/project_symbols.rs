//! Owns resolving a name to the project declaration it refers to.

use super::{
    Compiler, MAX_DEPTH, MAX_RECURSION_UNROLL,
    lexical::Scope,
    opacity::is_opaque,
    syntax_facts::{assignment_to, declaration_is_const},
};
use crate::symbols::{Files, symbol};
use crate::syntax::{File, field, unwrap_expr};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

fn declaration_named<'f>(file: &'f File, name: &str, kinds: &[&str]) -> Option<Ast<'f>> {
    file.declarations().into_iter().find(|declaration| {
        kinds.contains(&declaration.kind()) && file.name(*declaration, "name") == Some(name)
    })
}

/// The initializer of the `const` that `name` refers to from `file`.
fn const_initializer<'f>(
    files: &'f Files,
    file: &'f File,
    name: &'f str,
) -> Option<(&'f File, Ast<'f>)> {
    let (target, export) = symbol(files, file, name)?;
    let declaration = declaration_named(target, export, &["variable_declarator"])?;
    if !declaration_is_const(target, declaration) {
        return None;
    }
    Some((target, unwrap_expr(field(declaration, "value")?)))
}

/// Resolve only a closed object literal written in one declarator. `Object.entries` exposes
/// insertion order, so this deliberately does not use the model's sorted object representation;
/// callers iterate the original syntax in source order.
pub(super) fn const_object_literal<'f>(
    files: &'f Files,
    file: &'f File,
    name: &'f str,
) -> Option<(&'f File, Ast<'f>)> {
    const_initializer(files, file, name).filter(|(_, value)| value.kind() == "object")
}

/// The function a project name refers to.
pub(super) fn project_function<'f>(
    files: &'f Files,
    file: &'f File,
    name: &'f str,
) -> Option<(&'f File, Ast<'f>)> {
    let (target, export) = symbol(files, file, name)?;
    let declaration = declaration_named(
        target,
        export,
        &["function_declaration", "variable_declarator"],
    )?;
    if declaration.kind() == "function_declaration" {
        return Some((target, declaration));
    }
    if !declaration_is_const(target, declaration) {
        return None;
    }
    let value = unwrap_expr(field(declaration, "value")?);
    matches!(value.kind(), "arrow_function" | "function_expression").then_some((target, value))
}

impl<'a> Compiler<'a> {
    /// Whether nothing in the project or render scope shadows the JavaScript global `name`.
    pub(super) fn is_global(&self, scope: Scope<'_>, name: &str) -> bool {
        !scope.lexical.contains(name)
            && self.host_value(scope, name).is_none()
            && !scope.file.bindings.contains_key(name)
            && declaration_named(
                scope.file,
                name,
                &[
                    "function_declaration",
                    "variable_declarator",
                    "class_declaration",
                ],
            )
            .is_none()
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

    /// The value of a module declaration, unrolled a bounded number of times when it refers to
    /// itself.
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
        let result = self.declared_value(Scope::module(target, depth + 1), export);
        if nesting == 0 {
            self.active.remove(&key);
            self.export_cache.insert(key, result.clone());
        } else {
            self.active.insert(key, nesting);
        }
        result
    }

    fn declared_value(&mut self, scope: Scope<'_>, export: &str) -> Option<m::Expr> {
        let file = scope.file;
        let declaration = declaration_named(
            file,
            export,
            &["function_declaration", "variable_declarator"],
        )?;
        if declaration.kind() == "function_declaration" {
            if assignment_to(file, file.tree.root_node(), export) {
                return None;
            }
            return self.function_node(scope, declaration);
        }
        if !declaration_is_const(file, declaration) {
            return None;
        }
        let value = unwrap_expr(field(declaration, "value")?);
        if matches!(value.kind(), "arrow_function" | "function_expression") {
            return self.function_node(scope, value);
        }
        let expr = self.expression(scope, value);
        (!is_opaque(&expr)).then_some(expr)
    }
}
