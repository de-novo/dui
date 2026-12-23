//! Evaluates the model's expressions against the values a card has now.

use super::controls::is_scalar;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) struct ProjectionContext<'a> {
    pub(super) bindings: &'a BTreeMap<String, Value>,
    pub(super) slot_presence: &'a BTreeMap<String, bool>,
    pub(super) slot_names: &'a BTreeMap<String, String>,
    pub(super) list_items: &'a BTreeMap<String, Vec<Option<Value>>>,
    pub(super) item_env: BTreeMap<String, Option<Value>>,
}

#[derive(Clone, Debug)]
pub(super) enum EvalOutcome {
    Value(Value),
    Presence(bool),
}

impl EvalOutcome {
    pub(super) fn into_branch_value(self) -> Value {
        match self {
            Self::Value(v) => v,
            Self::Presence(present) => Value::Bool(present),
        }
    }

    pub(super) fn into_scalar(self) -> Option<Value> {
        match self {
            Self::Value(v) if is_scalar(&v) => Some(v),
            Self::Value(_) | Self::Presence(_) => None,
        }
    }
}

fn traverse_path(root: &Value, path: &[String]) -> Option<Value> {
    let mut current = root;
    for (idx, segment) in path.iter().enumerate() {
        let is_last = idx + 1 == path.len();
        match current {
            Value::Object(map) => {
                current = map.get(segment)?;
            }
            Value::Array(arr) if segment == "length" && is_last => {
                return Some(json!(arr.len()));
            }
            Value::String(s) if segment == "length" && is_last => {
                return Some(json!(s.chars().count()));
            }
            Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Array(_) => {
                return None;
            }
        }
    }
    Some(current.clone())
}

fn json_values_equal(left: &Value, right: &Value) -> bool {
    if let (Some(a), Some(b)) = (left.as_f64(), right.as_f64()) {
        return a == b;
    }
    left == right
}

fn expr_path(expr: &Value) -> Vec<String> {
    expr.get("path")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn eval_expr(expr: &Value, ctx: &ProjectionContext<'_>) -> Option<EvalOutcome> {
    match expr.get("kind").and_then(Value::as_str)? {
        "literal" => expr.get("value").cloned().map(EvalOutcome::Value),
        "slot" => {
            let slot_id = expr.get("slot")?.as_str()?;
            let path = expr_path(expr);
            if let Some(root) = ctx.bindings.get(slot_id) {
                return traverse_path(root, &path).map(EvalOutcome::Value);
            }
            if path.is_empty()
                && let Some(&present) = ctx.slot_presence.get(slot_id)
            {
                return Some(EvalOutcome::Presence(present));
            }
            None
        }
        "item" => {
            let list_id = expr.get("list")?.as_str()?;
            let path = expr_path(expr);
            let root = ctx.item_env.get(list_id)?.as_ref()?;
            traverse_path(root, &path).map(EvalOutcome::Value)
        }
        "unary" => {
            let val = eval_expr(expr.get("value")?, ctx)?.into_branch_value();
            match expr.get("operator").and_then(Value::as_str)? {
                "!" => Some(EvalOutcome::Value(Value::Bool(!value_truthy(&val)))),
                _ => None,
            }
        }
        "binary" => {
            let op = expr.get("operator").and_then(Value::as_str)?;
            if op == "&&" {
                let left = eval_expr(expr.get("left")?, ctx)?.into_branch_value();
                if !value_truthy(&left) {
                    return Some(EvalOutcome::Value(left));
                }
                return eval_expr(expr.get("right")?, ctx);
            }
            if op == "||" {
                let left = eval_expr(expr.get("left")?, ctx)?.into_branch_value();
                if value_truthy(&left) {
                    return Some(EvalOutcome::Value(left));
                }
                return eval_expr(expr.get("right")?, ctx);
            }
            let left = eval_expr(expr.get("left")?, ctx)?.into_branch_value();
            let right = eval_expr(expr.get("right")?, ctx)?.into_branch_value();
            let result = match op {
                "===" | "==" => Value::Bool(json_values_equal(&left, &right)),
                "!==" | "!=" => Value::Bool(!json_values_equal(&left, &right)),
                ">" => Value::Bool(left.as_f64()? > right.as_f64()?),
                ">=" => Value::Bool(left.as_f64()? >= right.as_f64()?),
                "<" => Value::Bool(left.as_f64()? < right.as_f64()?),
                "<=" => Value::Bool(left.as_f64()? <= right.as_f64()?),
                _ => return None,
            };
            Some(EvalOutcome::Value(result))
        }
        "conditional" => {
            let cond = eval_expr(expr.get("condition")?, ctx)?.into_branch_value();
            if value_truthy(&cond) {
                eval_expr(expr.get("consequent")?, ctx)
            } else {
                eval_expr(expr.get("alternate")?, ctx)
            }
        }
        _ => None,
    }
}

pub(super) fn expr_subject(expr: &Value, ctx: &ProjectionContext<'_>) -> String {
    match expr.get("kind").and_then(Value::as_str) {
        Some("slot") => {
            let slot_id = expr.get("slot").and_then(Value::as_str).unwrap_or("slot");
            let base = ctx
                .slot_names
                .get(slot_id)
                .map(String::as_str)
                .unwrap_or(slot_id);
            let path = expr_path(expr);
            if path.is_empty() {
                base.to_owned()
            } else {
                format!("{base}.{}", path.join("."))
            }
        }
        Some("item") => {
            let path = expr_path(expr);
            if path.is_empty() {
                "item".to_owned()
            } else {
                format!("item.{}", path.join("."))
            }
        }
        Some("opaque") => expr
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("opaque")
            .to_owned(),
        _ => "unproven".to_owned(),
    }
}

fn value_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|v| v != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

pub(super) fn arm_matches(when: &Value, value: &Value) -> bool {
    if when.as_str() == Some("otherwise") {
        return true;
    }
    if let Some(expected) = when.get("equals") {
        return json_values_equal(expected, value);
    }
    if let Some(expected) = when.get("truthy").and_then(Value::as_bool) {
        return value_truthy(value) == expected;
    }
    false
}

pub(super) fn substitute_expr_values(expr: &mut Value, ctx: &ProjectionContext<'_>) {
    if matches!(
        expr.get("kind").and_then(Value::as_str),
        Some("slot" | "item")
    ) && let Some(val) = eval_expr(expr, ctx).and_then(EvalOutcome::into_scalar)
    {
        *expr = json!({"kind": "literal", "value": val});
        return;
    }
    if let Some(obj) = expr.as_object_mut() {
        for value in obj.values_mut() {
            substitute_expr_values(value, ctx);
        }
    } else if let Some(arr) = expr.as_array_mut() {
        for item in arr {
            substitute_expr_values(item, ctx);
        }
    }
}
