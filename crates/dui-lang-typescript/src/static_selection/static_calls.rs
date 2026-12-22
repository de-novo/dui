//! Evaluates pure project functions on known values.

use super::{
    super::{
        symbols::{Files, literal, symbol},
        syntax::{File, children},
    },
    meta_reads::{Fold, meta_content},
    syntax_queries::{function_decl, parameter_names, unwrap_await},
};
use crate::syntax::{field, first};
use serde_json::Value;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum StaticValue {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
    Object(BTreeMap<String, StaticValue>),
    Array(Vec<StaticValue>),
}

pub(super) fn static_json(value: &Value) -> StaticValue {
    match value {
        Value::Null => StaticValue::Null,
        Value::Bool(value) => StaticValue::Bool(*value),
        Value::Number(value) => StaticValue::Number(value.as_f64().unwrap_or(f64::NAN)),
        Value::String(value) => StaticValue::Str(value.clone()),
        Value::Array(items) => StaticValue::Array(items.iter().map(static_json).collect()),
        Value::Object(fields) => StaticValue::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), static_json(value)))
                .collect(),
        ),
    }
}

fn static_truthy(value: &StaticValue) -> bool {
    match value {
        StaticValue::Undefined | StaticValue::Null => false,
        StaticValue::Bool(value) => *value,
        StaticValue::Number(value) => *value != 0.0 && !value.is_nan(),
        StaticValue::Str(value) => !value.is_empty(),
        StaticValue::Object(_) | StaticValue::Array(_) => true,
    }
}

fn static_text(value: &StaticValue) -> Option<String> {
    match value {
        StaticValue::Null => Some("null".into()),
        StaticValue::Undefined => Some("undefined".into()),
        StaticValue::Bool(value) => Some(value.to_string()),
        StaticValue::Number(value) if value.is_finite() => {
            if value.fract() == 0.0 {
                Some(format!("{}", *value as i64))
            } else {
                Some(value.to_string())
            }
        }
        StaticValue::Str(value) => Some(value.clone()),
        _ => None,
    }
}

fn encode_uri_component(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        let c = *byte as char;
        if c.is_ascii_alphanumeric()
            || matches!(c, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')')
        {
            out.push(c);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

enum Flow {
    End,
    Return(StaticValue),
    Fail,
}

fn eval_static_statements(
    files: &Files,
    file: &File,
    statements: &[Ast<'_>],
    env: &mut BTreeMap<String, StaticValue>,
    html: &str,
    depth: usize,
) -> Flow {
    if statements.len() > 40 || depth > 10 {
        return Flow::Fail;
    }
    for statement in statements {
        match statement.kind() {
            "lexical_declaration" | "variable_declaration" => {
                for declarator in children(*statement) {
                    if declarator.kind() != "variable_declarator" {
                        return Flow::Fail;
                    }
                    let Some(name) = file.name(declarator, "name") else {
                        return Flow::Fail;
                    };
                    let Some(value) = field(declarator, "value") else {
                        return Flow::Fail;
                    };
                    let Some(value) = eval_static_value(files, file, value, env, html, depth + 1)
                    else {
                        return Flow::Fail;
                    };
                    env.insert(name.to_owned(), value);
                }
            }
            "if_statement" => {
                let Some(condition) = field(*statement, "condition").and_then(|condition| {
                    eval_static_value(files, file, condition, env, html, depth + 1)
                }) else {
                    return Flow::Fail;
                };
                let branch = if static_truthy(&condition) {
                    field(*statement, "consequence")
                } else {
                    field(*statement, "alternative").and_then(|clause| first(clause))
                };
                if let Some(branch) = branch {
                    let nested = if branch.kind() == "statement_block" {
                        children(branch)
                    } else {
                        vec![branch]
                    };
                    match eval_static_statements(files, file, &nested, env, html, depth + 1) {
                        Flow::End => {}
                        flow => return flow,
                    }
                }
            }
            "return_statement" => {
                return first(*statement)
                    .and_then(|value| eval_static_value(files, file, value, env, html, depth + 1))
                    .map(Flow::Return)
                    .unwrap_or(Flow::Return(StaticValue::Undefined));
            }
            "throw_statement" => return Flow::Fail,
            "expression_statement" | "type_alias_declaration" | "interface_declaration" => {}
            _ => return Flow::Fail,
        }
    }
    Flow::End
}

fn eval_static_function(
    files: &Files,
    file: &File,
    function: Ast<'_>,
    arguments: Vec<StaticValue>,
    html: &str,
    depth: usize,
) -> Option<StaticValue> {
    if depth > 10 {
        return None;
    }
    if let Some(meta) = meta_content(file, function, html) {
        return Some(match meta {
            Fold::Str(value) => StaticValue::Str(value),
            Fold::Null => StaticValue::Null,
        });
    }
    let names = parameter_names(file, function)?;
    if arguments.len() > names.len() {
        return None;
    }
    let mut env = BTreeMap::new();
    for (index, name) in names.iter().enumerate() {
        env.insert(
            (*name).to_owned(),
            arguments
                .get(index)
                .cloned()
                .unwrap_or(StaticValue::Undefined),
        );
    }
    let body = field(function, "body")?;
    if body.kind() != "statement_block" {
        return eval_static_value(files, file, body, &env, html, depth + 1);
    }
    match eval_static_statements(files, file, &children(body), &mut env, html, depth + 1) {
        Flow::Return(value) => Some(value),
        _ => None,
    }
}

pub(super) fn eval_static_value(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    env: &BTreeMap<String, StaticValue>,
    html: &str,
    depth: usize,
) -> Option<StaticValue> {
    if depth > 16 {
        return None;
    }
    let node = unwrap_await(node);
    if let Some(value) = literal(file, node) {
        return Some(static_json(&value));
    }
    let eval = |node| eval_static_value(files, file, node, env, html, depth + 1);
    let operand = |name| eval(field(node, name)?);
    match node.kind() {
        "undefined" => Some(StaticValue::Undefined),
        "identifier" | "shorthand_property_identifier" => env.get(file.text(node)).cloned(),
        "template_string" => {
            let mut out = String::new();
            for child in children(node) {
                match child.kind() {
                    "string_fragment" | "template_chars" => out.push_str(file.text(child)),
                    "template_substitution" | "substitution" => {
                        out.push_str(&static_text(&eval(first(child)?)?)?);
                    }
                    _ => {}
                }
            }
            Some(StaticValue::Str(out))
        }
        "member_expression" | "subscript_expression" => {
            let object = operand("object")?;
            let key = if node.kind() == "member_expression" {
                file.name(node, "property")?.to_owned()
            } else {
                static_text(&operand("index")?)?
            };
            read_member(object, &key, field(node, "optional_chain").is_some())
        }
        "ternary_expression" => operand(if static_truthy(&operand("condition")?) {
            "consequence"
        } else {
            "alternative"
        }),
        "unary_expression" if file.name(node, "operator") == Some("!") => {
            let value = eval(field(node, "argument").or_else(|| first(node))?)?;
            Some(StaticValue::Bool(!static_truthy(&value)))
        }
        "binary_expression" => {
            let operator = file.name(node, "operator")?;
            let right = field(node, "right")?;
            eval_operator(operator, operand("left")?, || eval(right))
        }
        "call_expression" => {
            let function = field(node, "function")?;
            let arguments = children(field(node, "arguments")?)
                .into_iter()
                .map(eval)
                .collect::<Option<Vec<_>>>()?;
            match function.kind() {
                "member_expression" => {
                    let method = file.name(function, "property")?;
                    match (method, eval(field(function, "object")?)?) {
                        ("trim", StaticValue::Str(value)) if arguments.is_empty() => {
                            Some(StaticValue::Str(value.trim().into()))
                        }
                        _ => None,
                    }
                }
                "identifier" => {
                    let name = file.text(function);
                    if let Some(value) = call_builtin(name, &arguments) {
                        return value;
                    }
                    let (target, export) = symbol(files, file, name)?;
                    let declaration = function_decl(target, export)?;
                    eval_static_function(files, target, declaration, arguments, html, depth + 1)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn read_member(object: StaticValue, key: &str, optional: bool) -> Option<StaticValue> {
    let value = match object {
        StaticValue::Object(fields) => fields.get(key).cloned(),
        StaticValue::Array(items) => key
            .parse::<usize>()
            .ok()
            .and_then(|index| items.get(index).cloned()),
        StaticValue::Null | StaticValue::Undefined if optional => None,
        _ => return None,
    };
    Some(value.unwrap_or(StaticValue::Undefined))
}

/// `right` runs only where JavaScript would evaluate the right operand.
fn eval_operator(
    operator: &str,
    left: StaticValue,
    right: impl FnOnce() -> Option<StaticValue>,
) -> Option<StaticValue> {
    match operator {
        "&&" if !static_truthy(&left) => Some(left),
        "||" if static_truthy(&left) => Some(left),
        "??" if !matches!(left, StaticValue::Null | StaticValue::Undefined) => Some(left),
        "&&" | "||" | "??" => right(),
        "===" => Some(StaticValue::Bool(left == right()?)),
        "!==" => Some(StaticValue::Bool(left != right()?)),
        "+" => match (left, right()?) {
            (StaticValue::Number(a), StaticValue::Number(b)) => Some(StaticValue::Number(a + b)),
            (left, right)
                if matches!(left, StaticValue::Str(_)) || matches!(right, StaticValue::Str(_)) =>
            {
                Some(StaticValue::Str(
                    static_text(&left)? + &static_text(&right)?,
                ))
            }
            _ => None,
        },
        _ => None,
    }
}

/// The outcome of a call to a global function, or `None` where `name` is not one of them.
fn call_builtin(name: &str, arguments: &[StaticValue]) -> Option<Option<StaticValue>> {
    let [argument] = arguments else { return None };
    match name {
        "encodeURIComponent" => {
            Some(static_text(argument).map(|text| StaticValue::Str(encode_uri_component(&text))))
        }
        "String" => Some(static_text(argument).map(StaticValue::Str)),
        _ => None,
    }
}
