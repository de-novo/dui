//! Evaluates literal JavaScript values without running code.

use super::syntax_values::{find_declarator, object_key, strip_type_assertion};
use crate::{
    symbols::{Files, literal, symbol},
    syntax::{File, children, field, first, unwrap_expr},
};
use tree_sitter::Node as Ast;

/// Parse a closed literal tree. Objects may spread other closed literal objects; duplicate keys
/// follow JavaScript's last-write-wins object semantics. No calls, arithmetic or references run.
pub(crate) fn static_literal(file: &File, node: Ast<'_>) -> Option<serde_json::Value> {
    let n = unwrap_expr(node);
    if let Some(value) = literal(file, n) {
        return Some(value);
    }
    match n.kind() {
        "array" => static_array(n, |child| static_literal(file, child)),
        "object" => static_object(file, n, |child| static_literal(file, child)),
        "unary_expression" if file.name(n, "operator") == Some("-") => {
            let value = static_literal(file, field(n, "argument")?)?;
            value.as_f64().map(|v| (-v).into())
        }
        _ => None,
    }
}

fn static_array<'t>(
    n: Ast<'t>,
    eval: impl Fn(Ast<'t>) -> Option<serde_json::Value>,
) -> Option<serde_json::Value> {
    let mut out = Vec::new();
    for child in children(n) {
        if child.kind() == "spread_element" {
            out.extend(eval(first(child)?)?.as_array()?.iter().cloned());
        } else {
            out.push(eval(child)?);
        }
    }
    Some(out.into())
}

fn static_object<'t>(
    file: &File,
    n: Ast<'t>,
    eval: impl Fn(Ast<'t>) -> Option<serde_json::Value>,
) -> Option<serde_json::Value> {
    let mut out = serde_json::Map::new();
    for child in children(n) {
        match child.kind() {
            "pair" => {
                let key = field(child, "key").and_then(|key| object_key(file, key))?;
                out.insert(key, eval(field(child, "value")?)?);
            }
            "spread_element" => {
                for (key, value) in eval(first(child)?)?.as_object()? {
                    out.insert(key.clone(), value.clone());
                }
            }
            "shorthand_property_identifier" => {
                out.insert(file.text(child).to_owned(), eval(child)?);
            }
            _ => return None,
        }
    }
    Some(out.into())
}

pub(super) fn static_path(value: &serde_json::Value, path: &[String]) -> Option<serde_json::Value> {
    let mut current = value;
    for key in path {
        current = current.get(key)?;
    }
    Some(current.clone())
}

pub(super) fn truthy_json(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(value) => *value,
        serde_json::Value::Number(value) => value.as_f64().is_some_and(|v| v != 0.),
        serde_json::Value::String(value) => !value.is_empty(),
        serde_json::Value::Array(_) | serde_json::Value::Object(_) => true,
    }
}

pub(super) fn plus_json(
    left: serde_json::Value,
    right: serde_json::Value,
) -> Option<serde_json::Value> {
    if left.is_string() || right.is_string() {
        let text = |value: serde_json::Value| -> Option<String> {
            match value {
                serde_json::Value::String(value) => Some(value),
                serde_json::Value::Number(value) => Some(value.to_string()),
                serde_json::Value::Bool(value) => Some(value.to_string()),
                _ => None,
            }
        };
        return Some((text(left)? + &text(right)?).into());
    }
    Some((left.as_f64()? + right.as_f64()?).into())
}

pub(super) fn eval_static(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    depth: usize,
) -> Option<serde_json::Value> {
    if depth >= 16 {
        return None;
    }
    let n = strip_type_assertion(unwrap_expr(node));
    if let Some(value) = literal(file, n) {
        return Some(value);
    }
    let eval = |node| eval_static(files, file, node, depth + 1);
    let operand = |name| eval(field(n, name)?);
    match n.kind() {
        "array" => static_array(n, eval),
        "object" => static_object(file, n, eval),
        "identifier" | "shorthand_property_identifier" => {
            eval_name(files, file, file.text(n), depth)
        }
        "member_expression" => operand("object")?.get(file.name(n, "property")?).cloned(),
        "subscript_expression" => {
            let object = operand("object")?;
            let index = operand("index")?;
            if let Some(key) = index.as_str() {
                object.get(key).cloned()
            } else {
                object.get(index.as_u64()? as usize).cloned()
            }
        }
        "unary_expression" => {
            let value = operand("argument")?;
            match file.name(n, "operator")? {
                "!" => Some((!truthy_json(&value)).into()),
                "-" => value.as_f64().map(|value| (-value).into()),
                "+" => value.as_f64().map(|value| value.into()),
                _ => None,
            }
        }
        "binary_expression" => {
            let left = operand("left")?;
            match file.name(n, "operator")? {
                "&&" if !truthy_json(&left) => Some(left),
                "||" if truthy_json(&left) => Some(left),
                "??" if !left.is_null() => Some(left),
                "&&" | "||" | "??" => operand("right"),
                operator => eval_binary(operator, left, operand("right")?),
            }
        }
        "ternary_expression" => operand(if truthy_json(&operand("condition")?) {
            "consequence"
        } else {
            "alternative"
        }),
        _ => None,
    }
}

/// The value of an immutable module constant, declared here or imported.
fn eval_name(files: &Files, file: &File, name: &str, depth: usize) -> Option<serde_json::Value> {
    if let Some(declarator) = find_declarator(file, file.tree.root_node(), name)
        && crate::declaration_is_immutable(file, declarator, name)
        && let Some(value) = field(declarator, "value")
    {
        return eval_static(files, file, value, depth + 1);
    }
    let (target, export) = symbol(files, file, name)?;
    let declarator = find_declarator(target, target.tree.root_node(), export)?;
    if !crate::declaration_is_immutable(target, declarator, export) {
        return None;
    }
    eval_static(files, target, field(declarator, "value")?, depth + 1)
}

fn eval_binary(
    operator: &str,
    left: serde_json::Value,
    right: serde_json::Value,
) -> Option<serde_json::Value> {
    match operator {
        "+" => return plus_json(left, right),
        "===" => return Some((left == right).into()),
        "!==" => return Some((left != right).into()),
        _ => {}
    }
    let number = |value: f64| serde_json::Number::from_f64(value).map(serde_json::Value::Number);
    let (a, b) = (left.as_f64()?, right.as_f64()?);
    match operator {
        "-" => number(a - b),
        "*" => number(a * b),
        "/" => number(a / b),
        "%" => number(a % b),
        ">" => Some((a > b).into()),
        ">=" => Some((a >= b).into()),
        "<" => Some((a < b).into()),
        "<=" => Some((a <= b).into()),
        _ => None,
    }
}
