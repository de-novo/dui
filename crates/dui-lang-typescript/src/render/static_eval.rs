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
    if let Some(value) = crate::symbols::literal(file, n) {
        return Some(value);
    }
    match n.kind() {
        "array" => {
            let mut out = Vec::new();
            for child in children(n) {
                if child.kind() == "spread_element" {
                    let value = static_literal(file, first(child)?)?;
                    out.extend(value.as_array()?.iter().cloned());
                } else {
                    out.push(static_literal(file, child)?);
                }
            }
            Some(out.into())
        }
        "object" => {
            let mut out = serde_json::Map::new();
            for child in children(n) {
                match child.kind() {
                    "pair" => {
                        let key = field(child, "key").and_then(|key| object_key(file, key))?;
                        let value = field(child, "value").and_then(|v| static_literal(file, v))?;
                        out.insert(key, value);
                    }
                    "spread_element" => {
                        let value = static_literal(file, first(child)?)?;
                        for (key, value) in value.as_object()? {
                            out.insert(key.clone(), value.clone());
                        }
                    }
                    "shorthand_property_identifier" => return None,
                    _ => return None,
                }
            }
            Some(out.into())
        }
        "unary_expression" if file.name(n, "operator") == Some("-") => {
            let value = static_literal(file, field(n, "argument")?)?;
            value.as_f64().map(|v| (-v).into())
        }
        _ => None,
    }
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

fn static_number(value: &serde_json::Value) -> Option<f64> {
    value.as_f64()
}

fn static_bool(value: &serde_json::Value) -> bool {
    truthy_json(value)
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
    match n.kind() {
        "array" => {
            let mut out = Vec::new();
            for child in children(n) {
                if child.kind() == "spread_element" {
                    let value = eval_static(files, file, first(child)?, depth + 1)?;
                    out.extend(value.as_array()?.iter().cloned());
                } else {
                    out.push(eval_static(files, file, child, depth + 1)?);
                }
            }
            Some(out.into())
        }
        "object" => {
            let mut out = serde_json::Map::new();
            for child in children(n) {
                match child.kind() {
                    "pair" => {
                        let key = field(child, "key").and_then(|key| object_key(file, key))?;
                        let value = eval_static(files, file, field(child, "value")?, depth + 1)?;
                        out.insert(key, value);
                    }
                    "spread_element" => {
                        let value = eval_static(files, file, first(child)?, depth + 1)?;
                        for (key, value) in value.as_object()? {
                            out.insert(key.clone(), value.clone());
                        }
                    }
                    "shorthand_property_identifier" => {
                        let key = file.text(child).to_owned();
                        let value = eval_static(files, file, child, depth + 1)?;
                        out.insert(key, value);
                    }
                    _ => return None,
                }
            }
            Some(out.into())
        }
        "identifier" | "shorthand_property_identifier" => {
            let name = file.text(n);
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
        "member_expression" => {
            let object = eval_static(files, file, field(n, "object")?, depth + 1)?;
            let property = file.name(n, "property")?;
            object.get(property).cloned()
        }
        "subscript_expression" => {
            let object = eval_static(files, file, field(n, "object")?, depth + 1)?;
            let index = eval_static(files, file, field(n, "index")?, depth + 1)?;
            if let Some(key) = index.as_str() {
                object.get(key).cloned()
            } else if let Some(index) = index.as_u64() {
                object.get(index as usize).cloned()
            } else {
                None
            }
        }
        "unary_expression" => {
            let value = eval_static(files, file, field(n, "argument")?, depth + 1)?;
            match file.name(n, "operator")? {
                "!" => Some((!static_bool(&value)).into()),
                "-" => static_number(&value).map(|value| (-value).into()),
                "+" => static_number(&value).map(|value| value.into()),
                _ => None,
            }
        }
        "binary_expression" => {
            let left = eval_static(files, file, field(n, "left")?, depth + 1)?;
            let operator = file.name(n, "operator")?;
            if operator == "&&" {
                return if static_bool(&left) {
                    eval_static(files, file, field(n, "right")?, depth + 1)
                } else {
                    Some(left)
                };
            }
            if operator == "||" {
                return if static_bool(&left) {
                    Some(left)
                } else {
                    eval_static(files, file, field(n, "right")?, depth + 1)
                };
            }
            if operator == "??" {
                return if left.is_null() {
                    eval_static(files, file, field(n, "right")?, depth + 1)
                } else {
                    Some(left)
                };
            }
            let right = eval_static(files, file, field(n, "right")?, depth + 1)?;
            match operator {
                "+" => plus_json(left, right),
                "-" | "*" | "/" | "%" => {
                    let a = static_number(&left)?;
                    let b = static_number(&right)?;
                    let value = match operator {
                        "-" => a - b,
                        "*" => a * b,
                        "/" => a / b,
                        _ => a % b,
                    };
                    serde_json::Number::from_f64(value).map(serde_json::Value::Number)
                }
                "===" => Some((left == right).into()),
                "!==" => Some((left != right).into()),
                ">" | ">=" | "<" | "<=" => {
                    let a = static_number(&left)?;
                    let b = static_number(&right)?;
                    Some(
                        (match operator {
                            ">" => a > b,
                            ">=" => a >= b,
                            "<" => a < b,
                            _ => a <= b,
                        })
                        .into(),
                    )
                }
                _ => None,
            }
        }
        "ternary_expression" => {
            let condition = eval_static(files, file, field(n, "condition")?, depth + 1)?;
            eval_static(
                files,
                file,
                field(
                    n,
                    if static_bool(&condition) {
                        "consequence"
                    } else {
                        "alternative"
                    },
                )?,
                depth + 1,
            )
        }
        _ => None,
    }
}
