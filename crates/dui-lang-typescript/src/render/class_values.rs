//! Turns class inputs and class helper calls into expressions.

use super::{
    Context,
    class_helpers::{
        project_class_helper, registry_export_target, registry_helper_kind, registry_variant_config,
    },
    project_functions::{project_function_parts, project_switch_function_parts},
};
use crate::syntax::{children, field, unwrap_expr};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

impl Context<'_> {
    pub(super) fn class_input(&self, node: Ast<'_>) -> m::Expr {
        let node = unwrap_expr(node);
        self.class_call(node, None, 0)
            .unwrap_or_else(|| self.expr(node))
    }

    fn class_input_substituted(
        &self,
        node: Ast<'_>,
        substitutions: &BTreeMap<String, m::Expr>,
        depth: usize,
    ) -> m::Expr {
        let node = unwrap_expr(node);
        if matches!(node.kind(), "identifier" | "shorthand_property_identifier")
            && let Some(expr) = substitutions.get(self.file.text(node))
        {
            return expr.clone();
        }
        self.class_call(node, Some(substitutions), depth)
            .unwrap_or_else(|| self.expr_substituted(node, substitutions, depth))
    }

    pub(super) fn project_switch_call(&self, node: Ast<'_>, depth: usize) -> Option<m::Expr> {
        if depth >= 5 || node.kind() != "call_expression" {
            return None;
        }
        let function = field(node, "function")?;
        if function.kind() != "identifier"
            || self.file.bindings.contains_key(self.file.text(function))
        {
            return None;
        }
        let parts = project_switch_function_parts(self.file, self.file.text(function))?;
        if parts.parameters.iter().any(|(_, rest, _)| *rest) {
            return None;
        }
        let supplied = children(field(node, "arguments")?);
        if supplied.len() > parts.parameters.len()
            || parts
                .parameters
                .iter()
                .skip(supplied.len())
                .any(|(_, _, optional)| !optional)
        {
            return None;
        }
        let mut substitutions = BTreeMap::new();
        for (index, (name, _, _)) in parts.parameters.iter().enumerate() {
            let value = supplied
                .get(index)
                .map_or(m::Expr::Undefined, |argument| self.expr(*argument));
            substitutions.insert(name.clone(), value);
        }
        let discriminant = self.expr_substituted(parts.discriminant, &substitutions, depth + 1);
        let mut out = parts.default.map_or(m::Expr::Undefined, |default| {
            self.expr_substituted(default, &substitutions, depth + 1)
        });
        for (case, returned) in parts.cases.iter().rev() {
            out = m::Expr::Conditional {
                condition: Box::new(m::Expr::Binary {
                    operator: "===".into(),
                    left: Box::new(discriminant.clone()),
                    right: Box::new(m::Expr::Literal {
                        value: case.clone(),
                    }),
                }),
                consequent: Box::new(self.expr_substituted(*returned, &substitutions, depth + 1)),
                alternate: Box::new(out),
            };
        }
        Some(out)
    }

    fn argument_class_expr(
        &self,
        node: Ast<'_>,
        substitutions: Option<&BTreeMap<String, m::Expr>>,
        depth: usize,
    ) -> m::Expr {
        if let Some(substitutions) = substitutions {
            self.class_input_substituted(node, substitutions, depth)
        } else {
            self.class_input(node)
        }
    }

    /// Substitute a same-file, single-expression function called in class position.
    /// The body must be expression-pure by construction: no statements, assignments,
    /// loops, or nested control flow can occur inside the single returned expression.
    fn project_function_class_call(
        &self,
        local: &str,
        arguments: Ast<'_>,
        substitutions: Option<&BTreeMap<String, m::Expr>>,
        depth: usize,
    ) -> Option<m::Expr> {
        if depth >= 5 || self.file.bindings.contains_key(local) {
            return None;
        }
        let (parameters, body) = project_function_parts(self.file, local)?;
        if parameters.iter().any(|(_, rest, _)| *rest) {
            return None;
        }
        let supplied = children(arguments);
        if supplied.len() > parameters.len()
            || parameters
                .iter()
                .skip(supplied.len())
                .any(|(_, _, optional)| !optional)
        {
            return None;
        }
        let mut substituted = BTreeMap::new();
        for (index, (name, _, _)) in parameters.iter().enumerate() {
            let value = supplied.get(index).map_or(m::Expr::Undefined, |node| {
                self.argument_class_expr(*node, substitutions, depth + 1)
            });
            substituted.insert(name.clone(), value);
        }
        Some(self.class_input_substituted(body, &substituted, depth + 1))
    }

    fn class_call(
        &self,
        node: Ast<'_>,
        substitutions: Option<&BTreeMap<String, m::Expr>>,
        depth: usize,
    ) -> Option<m::Expr> {
        if depth >= 6 || node.kind() != "call_expression" {
            return None;
        }
        let function = field(node, "function")?;
        if function.kind() != "identifier" {
            return None;
        }
        let args = field(node, "arguments")?;
        let local = self.file.text(function);
        if let Some((module, export)) = self.file.bindings.get(local)
            && let Some((module, export)) = registry_export_target(self.files, module, export, 0)
            && let Some(registry) = self.registry
            && let Some((rule, package)) =
                registry.class_helper_rule(&self.file.path, &module, &export)
            && let Some(helper) = registry_helper_kind(&rule.helper)
            && !matches!(helper, m::RegistryClassHelper::Cva)
        {
            return Some(m::Expr::RegistryClass {
                registry_class: Box::new(m::RegistryClass {
                    rule: rule.id.clone(),
                    package,
                    helper,
                    arguments: children(args)
                        .into_iter()
                        .map(|n| self.argument_class_expr(n, substitutions, depth))
                        .collect(),
                    config: None,
                }),
            });
        }
        if !self.file.bindings.contains_key(local)
            && let Some((config, module, export)) =
                registry_variant_config(self.files, self.file, local)
            && let Some(registry) = self.registry
            && let Some((rule, package)) =
                registry.class_helper_rule(&self.file.path, &module, &export)
        {
            return Some(m::Expr::RegistryClass {
                registry_class: Box::new(m::RegistryClass {
                    rule: rule.id.clone(),
                    package,
                    helper: m::RegistryClassHelper::Cva,
                    arguments: children(args)
                        .into_iter()
                        .map(|n| self.argument_class_expr(n, substitutions, depth))
                        .collect(),
                    config: Some(config),
                }),
            });
        }
        if let Some(registry) = self.registry
            && let Some(project) = project_class_helper(self.files, registry, self.file, local)
        {
            let arguments = children(args)
                .into_iter()
                .map(|n| self.argument_class_expr(n, substitutions, depth))
                .collect::<Vec<_>>();
            let clsx = m::Expr::RegistryClass {
                registry_class: Box::new(m::RegistryClass {
                    rule: project.clsx_rule,
                    package: project.clsx_package,
                    helper: m::RegistryClassHelper::Clsx,
                    arguments,
                    config: None,
                }),
            };
            return Some(if let Some(merge) = project.merge {
                m::Expr::RegistryClass {
                    registry_class: Box::new(m::RegistryClass {
                        rule: merge.rule,
                        package: merge.package,
                        helper: m::RegistryClassHelper::TailwindMerge,
                        arguments: vec![clsx],
                        config: merge
                            .theme
                            .map(|theme| m::RegistryClassConfig::TailwindMerge { theme }),
                    }),
                }
            } else {
                clsx
            });
        }
        if let Some(expr) = self.project_function_class_call(local, args, substitutions, depth) {
            return Some(expr);
        }
        None
    }
}
