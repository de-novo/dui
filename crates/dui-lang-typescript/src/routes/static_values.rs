//! Evaluates literals, templates, object properties and simple arrow functions.

use super::expressions::{
    MAX_STATIC_DEPTH, identifier_expression_located, member_parts, resolve_object_path,
    unwrap_static,
};
use crate::{
    symbols::{Files, literal},
    syntax::{File, children, field, first},
};
use serde_json::Value;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

#[derive(Clone, Debug, PartialEq)]
enum StaticValue {
    String(String),
    Bool(bool),
    Number(f64),
    Null,
    Undefined,
    Unknown,
}

impl StaticValue {
    fn truthy(&self) -> Option<bool> {
        match self {
            Self::String(value) => Some(!value.is_empty()),
            Self::Bool(value) => Some(*value),
            Self::Number(value) => Some(*value != 0.0),
            Self::Null | Self::Undefined => Some(false),
            Self::Unknown => None,
        }
    }

    fn js_string(&self) -> Option<String> {
        match self {
            Self::String(value) => Some(value.clone()),
            Self::Bool(value) => Some(value.to_string()),
            Self::Number(value) => {
                if value.fract() == 0.0 {
                    Some(format!("{}", *value as i64))
                } else {
                    Some(value.to_string())
                }
            }
            Self::Null => Some("null".into()),
            Self::Undefined => Some("undefined".into()),
            Self::Unknown => None,
        }
    }
}

fn static_value(value: Value) -> StaticValue {
    match value {
        Value::String(value) => StaticValue::String(value),
        Value::Bool(value) => StaticValue::Bool(value),
        Value::Number(value) => value
            .as_f64()
            .map(StaticValue::Number)
            .unwrap_or(StaticValue::Unknown),
        Value::Null => StaticValue::Null,
        _ => StaticValue::Unknown,
    }
}

fn parameter_name(file: &File, parameter: Ast<'_>) -> Option<String> {
    field(parameter, "name")
        .filter(|name| name.kind() == "identifier")
        .or_else(|| {
            children(parameter)
                .into_iter()
                .find(|child| child.kind() == "identifier")
        })
        .map(|name| file.text(name).to_owned())
}

type StaticEnv = BTreeMap<String, StaticValue>;

fn eval_function_call<'a>(
    files: &'a Files,
    file: &'a File,
    call_file: &'a File,
    function: Ast<'a>,
    arguments: Option<Ast<'a>>,
    env: &StaticEnv,
    depth: usize,
) -> StaticValue {
    if depth > MAX_STATIC_DEPTH {
        return StaticValue::Unknown;
    }
    let argument_values: Vec<StaticValue> = arguments
        .map(children)
        .unwrap_or_default()
        .into_iter()
        .map(|argument| eval_node(files, call_file, argument, env, depth + 1))
        .collect();
    let mut local = env.clone();
    let mut index = 0;
    if let Some(parameter) = field(function, "parameter")
        && let Some(name) = parameter_name(file, parameter)
    {
        local.insert(
            name,
            argument_values
                .first()
                .cloned()
                .unwrap_or(StaticValue::Undefined),
        );
    }
    if let Some(parameters) = field(function, "parameters") {
        for parameter in children(parameters).into_iter().filter(|parameter| {
            matches!(
                parameter.kind(),
                "required_parameter" | "optional_parameter"
            )
        }) {
            if let Some(name) = parameter_name(file, parameter) {
                local.insert(
                    name,
                    argument_values
                        .get(index)
                        .cloned()
                        .unwrap_or(StaticValue::Undefined),
                );
            }
            index += 1;
        }
    }
    let Some(body) = field(function, "body") else {
        return StaticValue::Unknown;
    };
    if body.kind() == "statement_block" {
        let statements = children(body);
        let returns: Vec<_> = statements
            .iter()
            .filter(|statement| statement.kind() == "return_statement")
            .collect();
        if returns.len() != 1 {
            return StaticValue::Unknown;
        }
        return first(*returns[0])
            .map(|expression| eval_node(files, file, expression, &local, depth + 1))
            .unwrap_or(StaticValue::Undefined);
    }
    eval_node(files, file, body, &local, depth + 1)
}

fn eval_call(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    env: &StaticEnv,
    depth: usize,
) -> StaticValue {
    if depth > MAX_STATIC_DEPTH {
        return StaticValue::Unknown;
    }
    let Some(function_node) = field(node, "function").map(unwrap_static) else {
        return StaticValue::Unknown;
    };
    let function = match function_node.kind() {
        "member_expression" => {
            let Some((base, parts)) = member_parts(file, function_node) else {
                return StaticValue::Unknown;
            };
            resolve_object_path(files, file, function_node, &base, &parts, depth + 1)
        }
        "identifier" => identifier_expression_located(
            files,
            file,
            function_node,
            file.text(function_node),
            depth + 1,
        ),
        _ => None,
    };
    let Some((owner, function)) = function else {
        return StaticValue::Unknown;
    };
    let function = unwrap_static(function);
    if matches!(
        function.kind(),
        "arrow_function" | "function_expression" | "function_declaration"
    ) {
        eval_function_call(
            files,
            owner,
            file,
            function,
            field(node, "arguments"),
            env,
            depth + 1,
        )
    } else {
        StaticValue::Unknown
    }
}

fn eval_member(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    env: &StaticEnv,
    depth: usize,
) -> StaticValue {
    if depth > MAX_STATIC_DEPTH {
        return StaticValue::Unknown;
    }
    let Some((base, parts)) = member_parts(file, node) else {
        return StaticValue::Unknown;
    };
    resolve_object_path(files, file, node, &base, &parts, depth + 1)
        .map(|(owner, expression)| eval_node(files, owner, expression, env, depth + 1))
        .unwrap_or(StaticValue::Unknown)
}

fn eval_identifier(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    env: &StaticEnv,
    depth: usize,
) -> StaticValue {
    let name = file.text(node);
    if let Some(value) = env.get(name) {
        return value.clone();
    }
    if depth > MAX_STATIC_DEPTH {
        return StaticValue::Unknown;
    }
    identifier_expression_located(files, file, node, name, depth + 1)
        .map(|(owner, expression)| eval_node(files, owner, expression, env, depth + 1))
        .unwrap_or(StaticValue::Unknown)
}

fn eval_template(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    env: &StaticEnv,
    depth: usize,
) -> StaticValue {
    if depth > MAX_STATIC_DEPTH {
        return StaticValue::Unknown;
    }
    let mut out = String::new();
    for child in children(node) {
        match child.kind() {
            "string_fragment" => out.push_str(file.text(child)),
            "template_substitution" => {
                let Some(expression) = first(child) else {
                    return StaticValue::Unknown;
                };
                let value = eval_node(files, file, expression, env, depth + 1);
                let Some(text) = value.js_string() else {
                    return StaticValue::Unknown;
                };
                out.push_str(&text);
            }
            "escape_sequence" => return StaticValue::Unknown,
            _ => {}
        }
    }
    StaticValue::String(out)
}

fn eval_node(
    files: &Files,
    file: &File,
    node: Ast<'_>,
    env: &StaticEnv,
    depth: usize,
) -> StaticValue {
    if depth > MAX_STATIC_DEPTH {
        return StaticValue::Unknown;
    }
    let node = unwrap_static(node);
    if let Some(value) = literal(file, node) {
        return static_value(value);
    }
    match node.kind() {
        "identifier" => eval_identifier(files, file, node, env, depth + 1),
        "member_expression" => eval_member(files, file, node, env, depth + 1),
        "call_expression" => eval_call(files, file, node, env, depth + 1),
        "template_string" => eval_template(files, file, node, env, depth + 1),
        "ternary_expression" => {
            let Some(condition) = field(node, "condition") else {
                return StaticValue::Unknown;
            };
            let Some(truthy) = eval_node(files, file, condition, env, depth + 1).truthy() else {
                return StaticValue::Unknown;
            };
            let branch = if truthy {
                field(node, "consequence")
            } else {
                field(node, "alternative")
            };
            branch
                .map(|branch| eval_node(files, file, branch, env, depth + 1))
                .unwrap_or(StaticValue::Unknown)
        }
        "binary_expression" if file.name(node, "operator") == Some("+") => {
            let (Some(left), Some(right)) = (field(node, "left"), field(node, "right")) else {
                return StaticValue::Unknown;
            };
            let left = eval_node(files, file, left, env, depth + 1);
            let right = eval_node(files, file, right, env, depth + 1);
            match (left, right) {
                (StaticValue::String(left), StaticValue::String(right)) => {
                    StaticValue::String(left + &right)
                }
                (StaticValue::Number(left), StaticValue::Number(right)) => {
                    StaticValue::Number(left + right)
                }
                (left, right) => match (left.js_string(), right.js_string()) {
                    (Some(left), Some(right)) => StaticValue::String(left + &right),
                    _ => StaticValue::Unknown,
                },
            }
        }
        _ => StaticValue::Unknown,
    }
}

pub(crate) fn static_string(files: &Files, file: &File, node: Ast<'_>) -> Option<String> {
    match eval_node(files, file, node, &StaticEnv::new(), 0) {
        StaticValue::String(value) => Some(value),
        _ => None,
    }
}

pub(super) fn string_literal(file: &File, node: Ast<'_>) -> Option<String> {
    match literal(file, unwrap_static(node)) {
        Some(Value::String(value)) => Some(value),
        _ => None,
    }
}
