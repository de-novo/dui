//! Placeholders and the reasons an expression stays unproven.

use super::state::Expander;
use crate::expr_label::{expr_label, placeholder_subject, source_excerpt};
use crate::runtime::js_value::{same_json, truthy};
use crate::runtime::json::{exact_json_runtime, runtime_json};
use crate::runtime::value::{Eval, RuntimeValue, Scope};
use dui_core::source_model as sm;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

impl<'a> Expander<'a> {
    pub(crate) fn unresolved_spread_fields(
        &mut self,
        expr: &sm::Expr,
        scope: &Scope,
        budget: &mut usize,
    ) -> Option<BTreeMap<String, Eval>> {
        match expr {
            sm::Expr::Object { properties } => Some(
                properties
                    .iter()
                    .map(|(key, property)| {
                        (key.clone(), self.eval_expr(property, scope, None, budget))
                    })
                    .collect(),
            ),
            sm::Expr::Literal { value } => {
                let Value::Object(fields) = value else {
                    return None;
                };
                Some(
                    fields
                        .iter()
                        .map(|(key, value)| (key.clone(), Eval::known(exact_json_runtime(value))))
                        .collect(),
                )
            }
            sm::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                let condition = self.eval_expr(condition, scope, None, budget);
                if condition.known {
                    return self.unresolved_spread_fields(
                        if truthy(&condition.value) {
                            consequent
                        } else {
                            alternate
                        },
                        scope,
                        budget,
                    );
                }
                let consequent = self.unresolved_spread_fields(consequent, scope, budget)?;
                let alternate = self.unresolved_spread_fields(alternate, scope, budget)?;
                let mut merged = BTreeMap::new();
                let keys: BTreeSet<String> =
                    consequent.keys().chain(alternate.keys()).cloned().collect();
                for key in keys {
                    let left = consequent.get(&key);
                    let right = alternate.get(&key);
                    let matched = match (left, right) {
                        (Some(left), Some(right)) if left.known && right.known => {
                            same_json(&left.value, &right.value)
                        }
                        _ => false,
                    };
                    merged.insert(
                        key,
                        if matched {
                            left.cloned().unwrap_or_else(Eval::unknown)
                        } else {
                            Eval::unknown()
                        },
                    );
                }
                Some(merged)
            }
            _ => None,
        }
    }

    pub(crate) fn slot_declaration_detail(slot: &sm::Slot) -> String {
        let kind = match slot.kind {
            sm::SlotKind::Prop => "prop",
            sm::SlotKind::Local => "local state",
            sm::SlotKind::Store => "store value",
            sm::SlotKind::Context => "context value",
            sm::SlotKind::Route => "route value",
            sm::SlotKind::Query => "query value",
            sm::SlotKind::External => "external value",
        };
        if let Some(source) = &slot.source {
            return format!(
                "{kind} {} reads {}, which is not proven",
                slot.name,
                source_excerpt(source, 84)
            );
        }
        if let Some(initial) = &slot.initial {
            return format!(
                "{kind} {} has no proven input and its default {} is not proven",
                slot.name,
                expr_label(initial)
            );
        }
        format!(
            "{kind} {} has no proven value in the selected state",
            slot.name
        )
    }

    pub(crate) fn unproven_detail(
        &mut self,
        expr: &sm::Expr,
        scope: &Scope,
        depth: usize,
    ) -> String {
        if depth >= 5 {
            return "the expression is too deep to explain deterministically".to_owned();
        }
        match expr {
            sm::Expr::Slot { slot, path } => {
                if let Some(detail) = scope.unproven_slots.get(slot) {
                    return detail.clone();
                }
                let declaration = self.slot_declarations.get(slot).copied();
                match scope.slots.get(slot) {
                    None => declaration
                        .map(Self::slot_declaration_detail)
                        .unwrap_or_else(|| format!("slot {slot} has no proven value")),
                    Some(RuntimeValue::Unknown) => declaration
                        .map(Self::slot_declaration_detail)
                        .unwrap_or_else(|| format!("slot {slot} has no proven value")),
                    Some(_) if !path.is_empty() => format!(
                        "the proven slot value has no proven path {}",
                        path.join(".")
                    ),
                    Some(_) => format!("slot {slot} has no proven value"),
                }
            }
            sm::Expr::Item { list, path } => {
                if !scope.items.contains_key(list) {
                    format!("list item {list} has no proven value")
                } else if !path.is_empty() {
                    format!("the list item has no proven path {}", path.join("."))
                } else {
                    format!("list item {list} has no proven value")
                }
            }
            sm::Expr::Binding { name, path } => {
                if !scope.bindings.contains_key(name) {
                    format!("binding {name} has no proven value")
                } else if !path.is_empty() {
                    format!("the binding has no proven path {}", path.join("."))
                } else {
                    format!("binding {name} has no proven value")
                }
            }
            sm::Expr::Context { context, path, .. } => {
                let suffix = if path.is_empty() {
                    String::new()
                } else {
                    format!(" at path {}", path.join("."))
                };
                format!("context {context}{suffix} has no proven provider value")
            }
            sm::Expr::Opaque { text, .. } => format!(
                "opaque expression {} has no proven input in the selected state",
                source_excerpt(text, 84)
            ),
            sm::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                let mut budget = 1_024;
                let condition_value = self.eval_expr(condition, scope, None, &mut budget);
                if !condition_value.known {
                    return format!(
                        "its condition is unproven ({})",
                        self.unproven_detail(condition, scope, depth + 1)
                    );
                }
                let branch = if truthy(&condition_value.value) {
                    consequent
                } else {
                    alternate
                };
                format!(
                    "the selected conditional arm is unproven ({})",
                    self.unproven_detail(branch, scope, depth + 1)
                )
            }
            sm::Expr::Binary { left, right, .. } => {
                let mut budget = 1_024;
                self.unproven_part("its left operand", left, scope, depth, &mut budget)
                    .or_else(|| {
                        self.unproven_part("its right operand", right, scope, depth, &mut budget)
                    })
                    .unwrap_or_else(|| {
                        "the operator cannot prove a value from these operands".to_owned()
                    })
            }
            sm::Expr::Unary { value, .. } => format!(
                "its operand is unproven ({})",
                self.unproven_detail(value, scope, depth + 1)
            ),
            sm::Expr::Index { object, key } | sm::Expr::OptionalIndex { object, key } => {
                let mut budget = 1_024;
                self.unproven_part("its object", object, scope, depth, &mut budget)
                    .or_else(|| self.unproven_part("its key", key, scope, depth, &mut budget))
                    .unwrap_or_else(|| "the indexed key is absent from the proven value".to_owned())
            }
            sm::Expr::Array { items } => items
                .iter()
                .find_map(|item| {
                    self.unproven_part("an array item", item, scope, depth, &mut 1_024)
                })
                .unwrap_or_else(|| "the array cannot be proven".to_owned()),
            sm::Expr::Object { properties } => properties
                .iter()
                .find_map(|(key, value)| {
                    let what = format!("object property {key}");
                    self.unproven_part(&what, value, scope, depth, &mut 1_024)
                })
                .unwrap_or_else(|| "the object cannot be proven".to_owned()),
            sm::Expr::Record { base, fields } => base
                .as_deref()
                .and_then(|base| {
                    self.unproven_part("its base record", base, scope, depth, &mut 1_024)
                })
                .or_else(|| {
                    fields.iter().find_map(|(key, value)| {
                        let what = format!("record field {key}");
                        self.unproven_part(&what, value, scope, depth, &mut 1_024)
                    })
                })
                .unwrap_or_else(|| "the record cannot be proven".to_owned()),
            sm::Expr::SelectRows { source, .. }
            | sm::Expr::Project { source, .. }
            | sm::Expr::Entries { source }
            | sm::Expr::MapPairs { source } => format!(
                "its source is unproven ({})",
                self.unproven_detail(source, scope, depth + 1)
            ),
            sm::Expr::ViewportMatches { .. } | sm::Expr::ViewportMedia { .. } => {
                "the viewport, colour scheme, or media feature is not proven".to_owned()
            }
            sm::Expr::ViewportWidth | sm::Expr::ViewportHeight => {
                "the viewport size is not proven".to_owned()
            }
            _ => "the expression cannot be proven from the extracted facts".to_owned(),
        }
    }

    /// Why a part of an expression is unproven, or `None` when it has a value.
    fn unproven_part(
        &mut self,
        what: &str,
        part: &sm::Expr,
        scope: &Scope,
        depth: usize,
        budget: &mut usize,
    ) -> Option<String> {
        if self.eval_expr(part, scope, None, budget).known {
            return None;
        }
        let detail = self.unproven_detail(part, scope, depth + 1);
        Some(format!("{what} is unproven ({detail})"))
    }

    pub(crate) fn unproven_expr_reason(&mut self, expr: &sm::Expr, scope: &Scope) -> String {
        let detail = self.unproven_detail(expr, scope, 0);
        format!("{} - unproven: {}", expr_label(expr), detail)
    }

    pub(crate) fn count_placeholder(&mut self, reason: &str) {
        self.report.placeholders += 1;
        *self
            .report
            .placeholders_by_reason
            .entry(reason.to_owned())
            .or_insert(0) += 1;
    }

    pub(crate) fn placeholder_with_subject(
        &mut self,
        reason: impl Into<String>,
        subject: impl Into<String>,
        location: &sm::Location,
    ) -> sm::Node {
        let reason = reason.into();
        self.count_placeholder(&reason);
        sm::Node::Placeholder(sm::Placeholder {
            id: "dui-expand-placeholder".to_owned(),
            reason,
            subject: Some(subject.into()),
            location: location.clone(),
        })
    }

    pub(crate) fn placeholder_for_expr(
        &mut self,
        reason: impl Into<String>,
        expr: &sm::Expr,
        location: &sm::Location,
    ) -> sm::Node {
        self.placeholder_with_subject(reason, placeholder_subject(expr), location)
    }

    pub(crate) fn rewrite_expr(&mut self, expr: &sm::Expr, scope: &Scope) -> sm::Expr {
        let mut budget = 262_144;
        let value = self.eval_expr(expr, scope, None, &mut budget);
        if value.known
            && let Some(json) = runtime_json(&value.value)
        {
            return sm::Expr::Literal { value: json };
        }
        sm::Expr::Opaque {
            text: expr_label(expr),
            reads: Vec::new(),
        }
    }

    pub(crate) fn literal_expr(value: &RuntimeValue) -> Option<sm::Expr> {
        runtime_json(value).map(|value| sm::Expr::Literal { value })
    }
}
