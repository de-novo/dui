//! Expands spread attributes into the props their target accepts.

use super::{
    Context,
    reads::expr_has_bounded_object,
    syntax_values::{enclosing_const, object_key},
};
use crate::{
    symbols::symbol,
    syntax::{children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

impl Context<'_> {
    /// A closed binding pattern cannot read a declared prop it omits. An explicit
    /// rest binding or indirect access through arguments/eval keeps the old boundary.
    pub(super) fn ignores_declared_prop(&self, target: &str, key: &str) -> bool {
        let Some((path, name)) = target.rsplit_once('#') else {
            return false;
        };
        let Some(file) = self.files.get(path) else {
            return false;
        };
        let Some((_, func)) = file.functions().into_iter().find(|(n, _)| *n == name) else {
            return false;
        };
        if file.text(func).contains("arguments") || file.text(func).contains("eval") {
            return false;
        }
        let Some(param) = field(func, "parameters").and_then(first) else {
            return false;
        };
        let Some(pattern) = field(param, "pattern").filter(|p| p.kind() == "object_pattern") else {
            return false;
        };
        let props = crate::slots::destructured_props(file, pattern);
        if props.len() != children(pattern).len() || props.iter().any(|prop| prop.key == key) {
            return false;
        }
        let Some(mut ty) = field(param, "type").map(unwrap_expr) else {
            return false;
        };
        let mut source = file.as_ref();
        if ty.kind() == "type_identifier" {
            let Some((owner, name)) = symbol(self.files, source, source.text(ty)) else {
                return false;
            };
            let Some(decl) = owner.declarations().into_iter().find(|n| {
                matches!(n.kind(), "interface_declaration" | "type_alias_declaration")
                    && owner.name(*n, "name") == Some(name)
            }) else {
                return false;
            };
            let Some(body) = field(decl, "body").or_else(|| field(decl, "value")) else {
                return false;
            };
            ty = body;
            source = owner;
        }
        matches!(ty.kind(), "object_type" | "interface_body")
            && children(ty).into_iter().any(|member| {
                member.kind() == "property_signature" && source.name(member, "name") == Some(key)
            })
    }
    /// Project a local JSX spread built from the component's named prop slots and
    /// explicit overrides. Escaped or previously used records remain unknown.
    pub(super) fn forwarded_record(
        &self,
        usage: Ast<'_>,
        target: &str,
    ) -> Option<BTreeMap<String, m::Expr>> {
        if usage.kind() != "identifier" {
            return None;
        }
        let name = self.file.text(usage);
        let obj = enclosing_const(self.file, usage, name)?;
        if obj.kind() != "object" {
            return None;
        }
        let declaration = obj.parent()?;
        let binding_name = field(declaration, "name")?;
        let block = declaration.parent()?.parent()?;
        if block.kind() != "statement_block" {
            return None;
        }
        let mut pending = children(block);
        while let Some(n) = pending.pop() {
            if n == usage || n == binding_name {
                continue;
            }
            if matches!(n.kind(), "identifier" | "shorthand_property_identifier")
                && self.file.text(n) == name
            {
                return None;
            }
            pending.extend(children(n));
        }
        let members = children(obj);
        let (base, overrides) = members.split_first()?;
        if base.kind() != "spread_element"
            || first(*base).is_none_or(|v| {
                v.kind() != "identifier" || Some(self.file.text(v)) != self.props_object
            })
        {
            return None;
        }
        let accepted = &self.signatures[target];
        if accepted.iter().any(|s| s.name.starts_with("...")) {
            return None;
        }
        let accepts = |key: &str| {
            accepted
                .iter()
                .any(|s| s.kind == m::SlotKind::Prop && s.name == key)
        };
        let mut result: BTreeMap<_, _> = self
            .slots
            .iter()
            .filter(|s| s.kind == m::SlotKind::Prop && accepts(&s.name))
            .map(|s| {
                (
                    s.name.clone(),
                    m::Expr::Slot {
                        slot: s.id.clone(),
                        path: vec![],
                    },
                )
            })
            .collect();
        for member in overrides {
            let (key, value) = match member.kind() {
                "pair" => (
                    object_key(self.file, field(*member, "key")?)?,
                    self.expr(field(*member, "value")?),
                ),
                "shorthand_property_identifier" => (
                    self.file.text(*member).to_owned(),
                    self.named_read(self.file.text(*member))
                        .unwrap_or_else(|| self.expr(*member)),
                ),
                _ => return None,
            };
            if !accepts(&key) {
                return None;
            }
            result.insert(key, value);
        }
        Some(result)
    }
    /// A JSX spread of `condition ? object : object` whose arms are closed literals, nested
    /// conditionals of those literals, or an unknown value. Unknown values stay unresolved.
    pub(super) fn conditional_object_spread(
        &self,
        node: Ast<'_>,
        target: &str,
    ) -> Option<Result<m::Expr, ()>> {
        let n = unwrap_expr(node);
        let n = if matches!(n.kind(), "identifier" | "shorthand_property_identifier") {
            enclosing_const(self.file, n, self.file.text(n))?
        } else {
            n
        };
        let expr = self.conditional_spread_expr(n)?;
        Some(self.restrict_spread_props(expr, target))
    }
    pub(super) fn conditional_spread_expr(&self, node: Ast<'_>) -> Option<m::Expr> {
        let n = unwrap_expr(node);
        if n.kind() != "ternary_expression" {
            return None;
        }
        let consequent = self.spread_arm(field(n, "consequence")?);
        let alternate = self.spread_arm(field(n, "alternative")?);
        if !expr_has_bounded_object(&consequent) && !expr_has_bounded_object(&alternate) {
            return None;
        }
        Some(m::Expr::Conditional {
            condition: Box::new(self.expr(field(n, "condition")?)),
            consequent: Box::new(consequent),
            alternate: Box::new(alternate),
        })
    }
    pub(super) fn spread_arm(&self, node: Ast<'_>) -> m::Expr {
        let n = unwrap_expr(node);
        if let Some(properties) = self.closed_object(n) {
            return m::Expr::Object { properties };
        }
        if n.kind() == "ternary_expression"
            && let Some(expr) = self.conditional_spread_expr(n)
        {
            return expr;
        }
        self.expr(n)
    }
    /// Keys are visible and values may still be unknown. A nested spread or method is not closed.
    fn closed_object(&self, node: Ast<'_>) -> Option<BTreeMap<String, m::Expr>> {
        let n = unwrap_expr(node);
        if n.kind() != "object" {
            return None;
        }
        let mut properties = BTreeMap::new();
        for child in children(n) {
            match child.kind() {
                "pair" => {
                    let key = object_key(self.file, field(child, "key")?)?;
                    properties.insert(key, self.expr(field(child, "value")?));
                }
                "shorthand_property_identifier" => {
                    let key = self.file.text(child).to_owned();
                    properties.insert(key, self.expr(child));
                }
                _ => return None,
            }
        }
        Some(properties)
    }
    pub(super) fn prop_accepted(&self, target: &str, key: &str) -> bool {
        self.signatures.get(target).is_some_and(|slots| {
            slots.iter().any(|slot| {
                slot.kind == m::SlotKind::Prop && (slot.name == key || slot.name.starts_with("..."))
            })
        })
    }
    fn restrict_spread_props(&self, expr: m::Expr, target: &str) -> Result<m::Expr, ()> {
        match expr {
            m::Expr::Object { properties } => {
                let mut kept = BTreeMap::new();
                for (key, value) in properties {
                    if self.prop_accepted(target, &key) {
                        kept.insert(key, value);
                    } else if !self.ignores_declared_prop(target, &key) {
                        return Err(());
                    }
                }
                Ok(m::Expr::Object { properties: kept })
            }
            m::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => Ok(m::Expr::Conditional {
                condition,
                consequent: Box::new(self.restrict_spread_props(*consequent, target)?),
                alternate: Box::new(self.restrict_spread_props(*alternate, target)?),
            }),
            other => Ok(other),
        }
    }
}
