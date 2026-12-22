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

fn static_same(left: &StaticValue, right: &StaticValue) -> bool {
    left == right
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
    match node.kind() {
        "undefined" => Some(StaticValue::Undefined),
        "identifier" | "shorthand_property_identifier" => env.get(file.text(node)).cloned(),
        "template_string" => {
            let mut out = String::new();
            for child in children(node) {
                match child.kind() {
                    "string_fragment" | "template_chars" => out.push_str(file.text(child)),
                    "template_substitution" | "substitution" => {
                        let value = first(child).and_then(|value| {
                            eval_static_value(files, file, value, env, html, depth + 1)
                        })?;
                        out.push_str(&static_text(&value)?);
                    }
                    _ => {}
                }
            }
            Some(StaticValue::Str(out))
        }
        "member_expression" | "subscript_expression" => {
            let object = field(node, "object")
                .and_then(|object| eval_static_value(files, file, object, env, html, depth + 1))?;
            let key = if node.kind() == "member_expression" {
                file.name(node, "property")?.to_owned()
            } else {
                let key = field(node, "index")
                    .and_then(|key| eval_static_value(files, file, key, env, html, depth + 1))?;
                static_text(&key)?
            };
            match object {
                StaticValue::Object(fields) => {
                    fields.get(&key).cloned().or(Some(StaticValue::Undefined))
                }
                StaticValue::Array(items) => key
                    .parse::<usize>()
                    .ok()
                    .and_then(|index| items.get(index).cloned())
                    .or(Some(StaticValue::Undefined)),
                StaticValue::Null | StaticValue::Undefined
                    if field(node, "optional_chain").is_some() =>
                {
                    Some(StaticValue::Undefined)
                }
                _ => None,
            }
        }
        "ternary_expression" => {
            let condition = field(node, "condition").and_then(|condition| {
                eval_static_value(files, file, condition, env, html, depth + 1)
            })?;
            eval_static_value(
                files,
                file,
                field(
                    node,
                    if static_truthy(&condition) {
                        "consequence"
                    } else {
                        "alternative"
                    },
                )?,
                env,
                html,
                depth + 1,
            )
        }
        "unary_expression" if file.name(node, "operator") == Some("!") => {
            let value = field(node, "argument")
                .or_else(|| first(node))
                .and_then(|value| eval_static_value(files, file, value, env, html, depth + 1))?;
            Some(StaticValue::Bool(!static_truthy(&value)))
        }
        "binary_expression" => {
            let operator = file.name(node, "operator")?;
            let left_node = field(node, "left")?;
            let right_node = field(node, "right")?;
            let left = eval_static_value(files, file, left_node, env, html, depth + 1)?;
            match operator {
                "&&" => {
                    if static_truthy(&left) {
                        eval_static_value(files, file, right_node, env, html, depth + 1)
                    } else {
                        Some(left)
                    }
                }
                "||" => {
                    if static_truthy(&left) {
                        Some(left)
                    } else {
                        eval_static_value(files, file, right_node, env, html, depth + 1)
                    }
                }
                "??" => {
                    if matches!(left, StaticValue::Null | StaticValue::Undefined) {
                        eval_static_value(files, file, right_node, env, html, depth + 1)
                    } else {
                        Some(left)
                    }
                }
                "===" => {
                    let right = eval_static_value(files, file, right_node, env, html, depth + 1)?;
                    Some(StaticValue::Bool(static_same(&left, &right)))
                }
                "!==" => {
                    let right = eval_static_value(files, file, right_node, env, html, depth + 1)?;
                    Some(StaticValue::Bool(!static_same(&left, &right)))
                }
                "+" => {
                    let right = eval_static_value(files, file, right_node, env, html, depth + 1)?;
                    if matches!(left, StaticValue::Str(_)) || matches!(right, StaticValue::Str(_)) {
                        Some(StaticValue::Str(format!(
                            "{}{}",
                            static_text(&left)?,
                            static_text(&right)?
                        )))
                    } else if let (StaticValue::Number(a), StaticValue::Number(b)) = (&left, &right)
                    {
                        Some(StaticValue::Number(a + b))
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }
        "call_expression" => {
            let function = field(node, "function")?;
            let argument_nodes = children(field(node, "arguments")?);
            let mut arguments = Vec::new();
            for argument in &argument_nodes {
                arguments.push(eval_static_value(
                    files,
                    file,
                    *argument,
                    env,
                    html,
                    depth + 1,
                )?);
            }
            if function.kind() == "member_expression" {
                let property = file.name(function, "property")?;
                let receiver = field(function, "object").and_then(|object| {
                    eval_static_value(files, file, object, env, html, depth + 1)
                })?;
                return match (property, receiver, arguments.len()) {
                    ("trim", StaticValue::Str(value), 0) => {
                        Some(StaticValue::Str(value.trim().into()))
                    }
                    _ => None,
                };
            }
            if function.kind() != "identifier" {
                return None;
            }
            let name = file.text(function);
            if name == "encodeURIComponent" && arguments.len() == 1 {
                return Some(StaticValue::Str(encode_uri_component(&static_text(
                    &arguments[0],
                )?)));
            }
            if name == "String" && arguments.len() == 1 {
                return Some(StaticValue::Str(static_text(&arguments[0])?));
            }
            let (target, export) = symbol(files, file, name)?;
            let declaration = function_decl(target, export)?;
            eval_static_function(files, target, declaration, arguments, html, depth + 1)
        }
        _ => None,
    }
}
