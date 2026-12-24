//! Reads an expression with a function's parameters replaced by its arguments.

use super::{
    Context,
    literals::{closed_properties, template_text},
    reads::push_direct_reads,
};
use crate::syntax::{File, children, field, unwrap_expr};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

impl Context<'_> {
    fn substituted_reads(
        &self,
        node: Ast<'_>,
        substitutions: &BTreeMap<String, m::Expr>,
    ) -> Vec<m::Expr> {
        fn uses_name(file: &File, node: Ast<'_>, name: &str) -> bool {
            if matches!(node.kind(), "identifier" | "shorthand_property_identifier")
                && file.text(node) == name
            {
                return true;
            }
            children(node)
                .into_iter()
                .any(|child| uses_name(file, child, name))
        }
        let mut reads = Vec::new();
        for (_, expr) in substitutions
            .iter()
            .filter(|(name, _)| uses_name(self.file, node, name))
        {
            push_direct_reads(expr, &mut reads);
        }
        reads
    }

    /// Lower a bounded expression inside a single-return project function after replacing
    /// its simple parameters with the caller's already modeled expressions. Unsupported
    /// syntax stays opaque, but retains the substituted inputs it reads.
    pub(super) fn expr_substituted(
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
        let opaque = || m::Expr::Opaque {
            text: self.file.text(node).into(),
            reads: self.substituted_reads(node, substitutions),
        };
        if depth >= 8 {
            return opaque();
        }
        if self.substituted_reads(node, substitutions).is_empty() {
            return self.expr(node);
        }
        let replaced = |node| self.expr_substituted(node, substitutions, depth + 1);
        let operand = |name| Box::new(replaced(field(node, name).unwrap_or(node)));
        let operator = || self.file.name(node, "operator").unwrap_or("?").into();
        match node.kind() {
            "ternary_expression" => m::Expr::Conditional {
                condition: operand("condition"),
                consequent: operand("consequence"),
                alternate: operand("alternative"),
            },
            "binary_expression" => m::Expr::Binary {
                operator: operator(),
                left: operand("left"),
                right: operand("right"),
            },
            "unary_expression" => m::Expr::Unary {
                operator: operator(),
                value: operand("argument"),
            },
            "subscript_expression" => m::Expr::Index {
                object: operand("object"),
                key: operand("index"),
            },
            "member_expression" => {
                let object = replaced(field(node, "object").unwrap_or(node));
                self.file
                    .name(node, "property")
                    .map(|property| Self::append_static_key(object, property.into()))
                    .unwrap_or_else(opaque)
            }
            "array" => m::Expr::Array {
                items: children(node).into_iter().map(replaced).collect(),
            },
            "object" => {
                closed_properties(self.file, &children(node), |value| Some(replaced(value)))
                    .map_or_else(opaque, |properties| m::Expr::Object { properties })
            }
            "template_string" => {
                template_text(self.file, node, |value| Some(replaced(value))).unwrap_or_else(opaque)
            }
            _ => opaque(),
        }
    }
}
