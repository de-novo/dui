//! Turns JavaScript expressions into model expressions.

use super::{
    Context,
    reads::push_direct_reads,
    scope::opaque_local_parameters,
    static_eval::{eval_static, plus_json, static_literal, static_path, truthy_json},
    syntax_values::object_key,
};
use crate::{
    symbols::literal,
    syntax::{children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::BTreeMap;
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
    fn structured_expr(&self, node: Ast<'_>) -> Option<m::Expr> {
        self.structured_expr_at(node, 0)
    }
    fn structured_expr_at(&self, node: Ast<'_>, depth: usize) -> Option<m::Expr> {
        if depth >= 24 {
            return None;
        }
        let n = unwrap_expr(node);
        if n.kind() == "ternary_expression" {
            let arm = |node| {
                self.structured_operand_at(node, depth + 1)
                    .or_else(|| (self.file.text(node) == "undefined").then_some(m::Expr::Undefined))
            };
            return Some(m::Expr::Conditional {
                condition: Box::new(self.structured_operand_at(field(n, "condition")?, depth + 1)?),
                consequent: Box::new(arm(field(n, "consequence")?)?),
                alternate: Box::new(arm(field(n, "alternative")?)?),
            });
        }
        if n.kind() == "template_string" {
            let parts = children(n);
            if parts.len() > 32
                || !parts
                    .iter()
                    .all(|p| matches!(p.kind(), "string_fragment" | "template_substitution"))
            {
                return None;
            }
            let mut text = m::Expr::Literal { value: "".into() };
            for part in parts {
                let piece = if part.kind() == "string_fragment" {
                    m::Expr::Literal {
                        value: self.file.text(part).into(),
                    }
                } else if let Some(value) = first(part) {
                    self.structured_operand_at(value, depth + 1)?
                } else {
                    continue;
                };
                text = m::Expr::Binary {
                    operator: "+".into(),
                    left: Box::new(text),
                    right: Box::new(piece),
                };
            }
            return Some(text);
        }
        if n.kind() == "object" {
            let mut properties = BTreeMap::new();
            for child in children(n) {
                match child.kind() {
                    "pair" => {
                        let key = field(child, "key").and_then(|key| object_key(self.file, key))?;
                        let value =
                            self.structured_operand_at(field(child, "value")?, depth + 1)?;
                        properties.insert(key, value);
                    }
                    "shorthand_property_identifier" => {
                        let key = self.file.text(child).to_owned();
                        let value = self.binding_at(child, depth + 1)?;
                        properties.insert(key, value);
                    }
                    _ => return None,
                }
            }
            return Some(m::Expr::Object { properties });
        }
        if n.kind() == "unary_expression" && self.file.name(n, "operator") == Some("!") {
            return Some(m::Expr::Unary {
                operator: "!".into(),
                value: Box::new(self.structured_operand_at(field(n, "argument")?, depth + 1)?),
            });
        }
        if n.kind() == "binary_expression" {
            let operator = self.file.name(n, "operator")?;
            if matches!(
                operator,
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
            ) {
                return Some(m::Expr::Binary {
                    operator: operator.into(),
                    left: Box::new(self.structured_operand_at(field(n, "left")?, depth + 1)?),
                    right: Box::new(self.structured_operand_at(field(n, "right")?, depth + 1)?),
                });
            }
        }
        None
    }

    pub(crate) fn expr(&self, node: Ast<'_>) -> m::Expr {
        let n = unwrap_expr(node);
        if let Some(expr) = self
            .catalog_preview
            .and_then(|p| p.expr(self.file, n, self.slots))
        {
            return expr;
        }
        if let Some(catalog) = self.message_catalog
            && let Some(expr) = crate::message_namespace::resolve_message_parent(
                catalog, self.files, self.file, n, self.slots,
            )
        {
            return expr;
        }
        if n.kind() == "template_string" {
            let parts = children(n);
            if parts.len() <= 32
                && parts
                    .iter()
                    .all(|p| matches!(p.kind(), "string_fragment" | "template_substitution"))
            {
                let mut text = m::Expr::Literal { value: "".into() };
                for part in parts {
                    let piece = if part.kind() == "string_fragment" {
                        m::Expr::Literal {
                            value: self.file.text(part).into(),
                        }
                    } else if let Some(value) = first(part) {
                        self.expr(value)
                    } else {
                        continue;
                    };
                    text = m::Expr::Binary {
                        operator: "+".into(),
                        left: Box::new(text),
                        right: Box::new(piece),
                    };
                }
                return text;
            }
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
        if n.kind() == "object" {
            let parts = children(n);
            let mut base = None;
            let mut start = 0;
            if let Some(first_part) = parts.first()
                && first_part.kind() == "spread_element"
                && let Some(value) = first(*first_part)
            {
                base = Some(Box::new(self.expr(value)));
                start = 1;
            }
            let mut properties = BTreeMap::new();
            let mut supported = true;
            for child in parts.iter().skip(start) {
                match child.kind() {
                    "pair" => {
                        let Some(key) =
                            field(*child, "key").and_then(|key| object_key(self.file, key))
                        else {
                            supported = false;
                            break;
                        };
                        let Some(value) = field(*child, "value") else {
                            supported = false;
                            break;
                        };
                        properties.insert(key, self.expr(value));
                    }
                    "shorthand_property_identifier" => {
                        let key = self.file.text(*child).to_owned();
                        properties.insert(key, self.expr(*child));
                    }
                    _ => {
                        supported = false;
                        break;
                    }
                }
            }
            if supported {
                return if let Some(base) = base {
                    m::Expr::Record {
                        base: Some(base),
                        fields: properties,
                    }
                } else {
                    m::Expr::Object { properties }
                };
            }
        }
        if let Some(value) = self.static_value(n) {
            return m::Expr::Literal { value };
        }
        if let Some(config) = super::super::provider::config(self.files, self.file, n) {
            return config;
        }
        if let Some(expr) = self.project_switch_call(n, 0) {
            return expr;
        }
        if let Some(expr) = self.pure_expression(n) {
            return expr;
        }
        if let Some(structured) = self.structured_expr(n) {
            return structured;
        }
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
        if !local_parameters.is_empty() {
            reads.retain(|read| {
                !matches!(read, m::Expr::Binding { name, .. } if local_parameters.contains(name))
            });
        }
        m::Expr::Opaque {
            text: self.file.text(n).into(),
            reads,
        }
    }
}
