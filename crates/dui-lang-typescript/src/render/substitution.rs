//! Reads an expression with a function's parameters replaced by its arguments.

use super::{Context, reads::push_direct_reads, syntax_values::object_key};
use crate::syntax::{File, children, field, first, unwrap_expr};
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
        if depth >= 8 {
            return m::Expr::Opaque {
                text: self.file.text(node).into(),
                reads: self.substituted_reads(node, substitutions),
            };
        }
        if self.substituted_reads(node, substitutions).is_empty() {
            return self.expr(node);
        }
        let opaque = |context: &Self| m::Expr::Opaque {
            text: context.file.text(node).into(),
            reads: context.substituted_reads(node, substitutions),
        };
        match node.kind() {
            "ternary_expression" => m::Expr::Conditional {
                condition: Box::new(self.expr_substituted(
                    field(node, "condition").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
                consequent: Box::new(self.expr_substituted(
                    field(node, "consequence").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
                alternate: Box::new(self.expr_substituted(
                    field(node, "alternative").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
            },
            "binary_expression" => m::Expr::Binary {
                operator: self.file.name(node, "operator").unwrap_or("?").into(),
                left: Box::new(self.expr_substituted(
                    field(node, "left").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
                right: Box::new(self.expr_substituted(
                    field(node, "right").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
            },
            "unary_expression" => m::Expr::Unary {
                operator: self.file.name(node, "operator").unwrap_or("?").into(),
                value: Box::new(self.expr_substituted(
                    field(node, "argument").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
            },
            "subscript_expression" => m::Expr::Index {
                object: Box::new(self.expr_substituted(
                    field(node, "object").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
                key: Box::new(self.expr_substituted(
                    field(node, "index").unwrap_or(node),
                    substitutions,
                    depth + 1,
                )),
            },
            "member_expression" => {
                let object = self.expr_substituted(
                    field(node, "object").unwrap_or(node),
                    substitutions,
                    depth + 1,
                );
                self.file
                    .name(node, "property")
                    .map(|property| Self::append_static_key(object, property.into()))
                    .unwrap_or_else(|| opaque(self))
            }
            "array" => m::Expr::Array {
                items: children(node)
                    .into_iter()
                    .map(|child| self.expr_substituted(child, substitutions, depth + 1))
                    .collect(),
            },
            "object" => {
                let mut properties = BTreeMap::new();
                let mut supported = true;
                for child in children(node) {
                    if child.kind() == "pair" {
                        let Some(key) =
                            field(child, "key").and_then(|key| object_key(self.file, key))
                        else {
                            supported = false;
                            break;
                        };
                        let Some(value) = field(child, "value") else {
                            supported = false;
                            break;
                        };
                        properties
                            .insert(key, self.expr_substituted(value, substitutions, depth + 1));
                    } else if child.kind() == "shorthand_property_identifier" {
                        let key = self.file.text(child).to_owned();
                        let value = self.expr_substituted(child, substitutions, depth + 1);
                        properties.insert(key, value);
                    } else {
                        supported = false;
                        break;
                    }
                }
                if supported {
                    m::Expr::Object { properties }
                } else {
                    opaque(self)
                }
            }
            "template_string" => {
                let parts = children(node);
                if parts.len() <= 32
                    && parts.iter().all(|part| {
                        matches!(part.kind(), "string_fragment" | "template_substitution")
                    })
                {
                    let mut text = m::Expr::Literal { value: "".into() };
                    for part in parts {
                        let piece = if part.kind() == "string_fragment" {
                            m::Expr::Literal {
                                value: self.file.text(part).into(),
                            }
                        } else if let Some(value) = first(part) {
                            self.expr_substituted(value, substitutions, depth + 1)
                        } else {
                            continue;
                        };
                        text = m::Expr::Binary {
                            operator: "+".into(),
                            left: Box::new(text),
                            right: Box::new(piece),
                        };
                    }
                    text
                } else {
                    opaque(self)
                }
            }
            _ => opaque(self),
        }
    }
}
