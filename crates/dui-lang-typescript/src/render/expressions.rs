//! Turns JavaScript expressions into model expressions.

use super::{
    Context,
    literals::{closed_properties, template_text},
    reads::push_direct_reads,
    scope::opaque_local_parameters,
    static_eval::{eval_static, plus_json, static_literal, static_path, truthy_json},
};
use crate::{
    symbols::literal,
    syntax::{children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

impl Context<'_> {
    /// Evaluate only syntax-proven immutable bindings and closed boolean/string/class-helper
    /// expressions. Anything outside this bounded subset remains opaque rather than executed.
    pub(super) fn static_value(&self, node: Ast<'_>) -> Option<serde_json::Value> {
        let n = unwrap_expr(node);
        if let Some(value) = eval_static(self.files, self.file, n, 0) {
            return Some(value);
        }
        if let Some(value) = static_literal(self.file, n) {
            return Some(value);
        }
        if n.kind() == "identifier" || n.kind() == "member_expression" {
            let mut base = n;
            let mut path = Vec::new();
            while base.kind() == "member_expression" {
                path.push(self.file.name(base, "property")?.to_owned());
                base = field(base, "object")?;
            }
            if base.kind() == "identifier" {
                path.reverse();
                return self
                    .constants
                    .get(self.file.text(base))
                    .and_then(|value| static_path(value, &path));
            }
        }
        match n.kind() {
            "ternary_expression" => {
                let condition = self.static_value(field(n, "condition")?)?;
                if truthy_json(&condition) {
                    self.static_value(field(n, "consequence")?)
                } else {
                    self.static_value(field(n, "alternative")?)
                }
            }
            "binary_expression" => {
                let left = self.static_value(field(n, "left")?)?;
                let operator = self.file.name(n, "operator")?;
                match operator {
                    "+" => plus_json(left, self.static_value(field(n, "right")?)?),
                    "&&" => {
                        if truthy_json(&left) {
                            self.static_value(field(n, "right")?)
                        } else {
                            Some(left)
                        }
                    }
                    "||" => {
                        if truthy_json(&left) {
                            Some(left)
                        } else {
                            self.static_value(field(n, "right")?)
                        }
                    }
                    "===" => Some((self.static_value(field(n, "right")?) == Some(left)).into()),
                    "!==" => Some((self.static_value(field(n, "right")?) != Some(left)).into()),
                    _ => None,
                }
            }
            "unary_expression" if self.file.name(n, "operator") == Some("!") => {
                Some((!truthy_json(&self.static_value(field(n, "argument")?)?)).into())
            }
            "call_expression" => crate::catalog::lookup(self.files, self.file, n),
            _ => None,
        }
    }
    pub(super) fn structured_operand_at(&self, node: Ast<'_>, depth: usize) -> Option<m::Expr> {
        if depth >= 24 {
            return None;
        }
        let n = unwrap_expr(node);
        if let Some(expr) = self
            .catalog_preview
            .and_then(|p| p.expr(self.file, n, self.slots))
        {
            return Some(expr);
        }
        if let Some(value) = literal(self.file, n) {
            return Some(m::Expr::Literal { value });
        }
        if let Some(catalog) = self.message_catalog
            && let Some(expr) = crate::message_namespace::resolve_message_parent(
                catalog, self.files, self.file, n, self.slots,
            )
        {
            return Some(expr);
        }
        if let Some(read) = self.table_chain(n) {
            return Some(read);
        }
        if let Some(read) = self.binding_at(n, depth) {
            return Some(read);
        }
        if let Some(expr) = self.project_switch_call(n, depth) {
            return Some(expr);
        }
        if let Some(value) = self.static_value(n) {
            return Some(m::Expr::Literal { value });
        }
        // Tree-sitter records the `undefined` keyword as its own node. A slot or
        // lexical binding named `undefined` has already won above; otherwise the
        // identifier is the language's known undefined value.
        if n.kind() == "undefined" || (n.kind() == "identifier" && self.file.text(n) == "undefined")
        {
            return Some(m::Expr::Undefined);
        }
        self.structured_expr_at(n, depth)
    }
    fn structured_expr_at(&self, node: Ast<'_>, depth: usize) -> Option<m::Expr> {
        if depth >= 24 {
            return None;
        }
        let n = unwrap_expr(node);
        let structured = |node| self.structured_operand_at(node, depth + 1);
        let operand = |name| structured(field(n, name)?).map(Box::new);
        let arm = |name| {
            let node = field(n, name)?;
            structured(node)
                .or_else(|| (self.file.text(node) == "undefined").then_some(m::Expr::Undefined))
                .map(Box::new)
        };
        match n.kind() {
            "ternary_expression" => Some(m::Expr::Conditional {
                condition: operand("condition")?,
                consequent: arm("consequence")?,
                alternate: arm("alternative")?,
            }),
            "template_string" => template_text(self.file, n, structured),
            "object" => {
                let properties = closed_properties(self.file, &children(n), |value| {
                    if value.kind() == "shorthand_property_identifier" {
                        self.binding_at(value, depth + 1)
                    } else {
                        structured(value)
                    }
                })?;
                Some(m::Expr::Object { properties })
            }
            "unary_expression" if self.file.name(n, "operator") == Some("!") => {
                Some(m::Expr::Unary {
                    operator: "!".into(),
                    value: operand("argument")?,
                })
            }
            "binary_expression" => {
                let operator = self.file.name(n, "operator").filter(|operator| {
                    matches!(
                        *operator,
                        "+" | "&&"
                            | "||"
                            | "??"
                            | "in"
                            | "==="
                            | "!=="
                            | "=="
                            | "!="
                            | ">"
                            | ">="
                            | "<"
                            | "<="
                    )
                })?;
                Some(m::Expr::Binary {
                    operator: operator.into(),
                    left: operand("left")?,
                    right: operand("right")?,
                })
            }
            _ => None,
        }
    }

    pub(crate) fn expr(&self, node: Ast<'_>) -> m::Expr {
        let n = unwrap_expr(node);
        if let Some(expr) = self.catalog_text(n) {
            return expr;
        }
        if n.kind() == "template_string"
            && let Some(text) = template_text(self.file, n, |value| Some(self.expr(value)))
        {
            return text;
        }
        if let Some(chain) = self.table_chain(n) {
            return chain;
        }
        if let Some(slot) = crate::module_state::call_slot(self.slots, self.file, n) {
            return m::Expr::Slot {
                slot: slot.id.clone(),
                path: vec![],
            };
        }
        if let Some(value) = literal(self.file, n) {
            return m::Expr::Literal { value };
        }
        if let Some(component) = self.component
            && let Some(host) = crate::initial_media_query::host_expr(self.file, component, n)
        {
            return host;
        }
        if let Some(read) = self.binding(n) {
            return read;
        }
        if n.kind() == "object"
            && let Some(object) = self.object_expr(n)
        {
            return object;
        }
        if let Some(value) = self.static_value(n) {
            return m::Expr::Literal { value };
        }
        crate::provider::config(self.files, self.file, n)
            .or_else(|| self.project_switch_call(n, 0))
            .or_else(|| self.pure_expression(n))
            .or_else(|| self.structured_expr_at(n, 0))
            .unwrap_or_else(|| self.opaque_expr(n))
    }

    /// Text that a message catalog supplies for `n`.
    fn catalog_text(&self, n: Ast<'_>) -> Option<m::Expr> {
        self.catalog_preview
            .and_then(|p| p.expr(self.file, n, self.slots))
            .or_else(|| {
                crate::message_namespace::resolve_message_parent(
                    self.message_catalog?,
                    self.files,
                    self.file,
                    n,
                    self.slots,
                )
            })
    }

    /// An object literal, with at most one spread at its start.
    fn object_expr(&self, n: Ast<'_>) -> Option<m::Expr> {
        let members = children(n);
        let spread = members
            .first()
            .filter(|member| member.kind() == "spread_element")
            .and_then(|member| first(*member));
        let base = spread.map(|value| Box::new(self.expr(value)));
        let members = &members[usize::from(base.is_some())..];
        let properties = closed_properties(self.file, members, |value| Some(self.expr(value)))?;
        Some(match base {
            Some(_) => m::Expr::Record {
                base,
                fields: properties,
            },
            None => m::Expr::Object { properties },
        })
    }

    /// The source text of an expression the model cannot hold, with everything it reads.
    fn opaque_expr(&self, n: Ast<'_>) -> m::Expr {
        let mut reads = vec![];
        let mut pending = children(n);
        pending.reverse();
        while let Some(c) = pending.pop() {
            if let Some(read) = self.binding(c) {
                push_direct_reads(&read, &mut reads);
            } else if !matches!(c.kind(), "arrow_function" | "function_expression") {
                pending.extend(children(c).into_iter().rev())
            }
        }
        let mut local_parameters = std::collections::BTreeSet::new();
        opaque_local_parameters(self.file, n, &mut local_parameters);
        reads.retain(|read| {
            !matches!(read, m::Expr::Binding { name, .. } if local_parameters.contains(name))
        });
        m::Expr::Opaque {
            text: self.file.text(n).into(),
            reads,
        }
    }
}
