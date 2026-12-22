//! Bounded element-measurement evidence. The projection records syntax facts only: a project
//! hook must visibly read element geometry, and a first-render value must be the direct React
//! `useState` initial returned by that hook. No layout or application code runs.
use super::{
    derived_values::{collect_unresolved_reads, derived_expr},
    symbols::{Files, literal, symbol},
};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

fn react_use_state(file: &File, call: Ast<'_>) -> bool {
    if call.kind() != "call_expression" {
        return false;
    }
    let Some(function) = field(call, "function") else {
        return false;
    };
    if function.kind() == "identifier" {
        return file
            .bindings
            .get(file.text(function))
            .is_some_and(|(module, export)| module == "react" && export == "useState");
    }
    function.kind() == "member_expression"
        && file.name(function, "property") == Some("useState")
        && field(function, "object").is_some_and(|object| {
            file.bindings
                .get(file.text(object))
                .is_some_and(|(module, export)| {
                    module == "react" && matches!(export.as_str(), "default" | "*")
                })
        })
}

fn measurement_primitive(file: &File, node: Ast<'_>, depth: usize) -> bool {
    if depth > 64 {
        return false;
    }
    match node.kind() {
        "new_expression" => field(node, "constructor").is_some_and(|constructor| {
            constructor.kind() == "identifier" && file.text(constructor) == "ResizeObserver"
        }),
        "call_expression" => field(node, "function").is_some_and(|function| {
            (function.kind() == "member_expression"
                && file.name(function, "property") == Some("getBoundingClientRect"))
                || children(node)
                    .into_iter()
                    .any(|child| measurement_primitive(file, child, depth + 1))
        }),
        "member_expression" => {
            matches!(
                file.name(node, "property"),
                Some(
                    "offsetWidth"
                        | "offsetHeight"
                        | "clientWidth"
                        | "clientHeight"
                        | "getBoundingClientRect"
                )
            ) || children(node)
                .into_iter()
                .any(|child| measurement_primitive(file, child, depth + 1))
        }
        "arrow_function" | "function_expression" | "function_declaration" | "method_definition" => {
            // The hook body itself is scanned by its caller; nested callbacks still count when
            // they are part of that same body, so do not stop at this boundary here.
            children(node)
                .into_iter()
                .any(|child| measurement_primitive(file, child, depth + 1))
        }
        _ => children(node)
            .into_iter()
            .any(|child| measurement_primitive(file, child, depth + 1)),
    }
}

fn declares_measurement(file: &File, function: Ast<'_>) -> bool {
    field(function, "body").is_some_and(|body| measurement_primitive(file, body, 0))
}

fn top_level_return<'a>(_file: &'a File, function: Ast<'a>) -> Option<Ast<'a>> {
    let body = unwrap_expr(field(function, "body")?);
    if body.kind() != "statement_block" {
        return Some(body);
    }
    let mut returns = Vec::new();
    for statement in children(body) {
        if statement.kind() == "return_statement" {
            returns.push(statement);
        }
    }
    if returns.len() != 1 {
        return None;
    }
    first(returns[0]).map(unwrap_expr)
}

fn first_state_initial(file: &File, function: Ast<'_>, name: &str) -> Option<m::Expr> {
    let body = unwrap_expr(field(function, "body")?);
    if body.kind() != "statement_block" {
        return None;
    }
    for statement in children(body) {
        if !matches!(
            statement.kind(),
            "lexical_declaration" | "variable_declaration"
        ) {
            continue;
        }
        for declaration in children(statement) {
            if declaration.kind() != "variable_declarator" {
                continue;
            }
            let pattern = field(declaration, "name")?;
            if pattern.kind() != "array_pattern" {
                continue;
            }
            let Some(first_name) = children(pattern)
                .into_iter()
                .find(|child| child.kind() == "identifier")
            else {
                continue;
            };
            if file.text(first_name) != name {
                continue;
            }
            let call = unwrap_expr(field(declaration, "value")?);
            if !react_use_state(file, call) {
                continue;
            }
            return match field(call, "arguments").and_then(first) {
                Some(initial) => literal(file, initial).map(|value| m::Expr::Literal { value }),
                None => Some(m::Expr::Undefined),
            };
        }
    }
    None
}

fn function_declaration<'a>(
    files: &'a Files,
    file: &'a File,
    callee: Ast<'a>,
) -> Option<(&'a File, Ast<'a>)> {
    if callee.kind() != "identifier" {
        return None;
    }
    let (target, export) = symbol(files, file, file.text(callee))?;
    target.declarations().into_iter().find_map(|node| {
        if target.name(node, "name") != Some(export) {
            return None;
        }
        match node.kind() {
            "function_declaration" => Some((target, node)),
            "variable_declarator" => {
                let value = unwrap_expr(field(node, "value")?);
                matches!(value.kind(), "arrow_function" | "function_expression")
                    .then_some((target, value))
            }
            _ => None,
        }
    })
}

/// First-render evidence for a project hook that visibly reads element geometry.
fn measurement_hook(
    files: &Files,
    file: &File,
    call: Ast<'_>,
    depth: usize,
) -> Option<Option<m::Expr>> {
    if depth > 4 || call.kind() != "call_expression" {
        return None;
    }
    let callee = field(call, "function").map(unwrap_expr)?;
    let (target, function) = function_declaration(files, file, callee)?;
    if !declares_measurement(target, function) {
        return None;
    }
    let returned = top_level_return(target, function)?;
    if returned.kind() == "call_expression" {
        return measurement_hook(files, target, returned, depth + 1);
    }
    if returned.kind() != "identifier" {
        return None;
    }
    Some(first_state_initial(target, function, target.text(returned)))
}

fn expr_json(expr: &m::Expr) -> Option<Value> {
    match expr {
        m::Expr::Literal { value } => Some(value.clone()),
        m::Expr::Undefined => None,
        _ => None,
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn eval_first_render(
    file: &File,
    node: Ast<'_>,
    env: &BTreeMap<String, Value>,
    depth: usize,
) -> Option<Value> {
    if depth > 24 {
        return None;
    }
    let node = unwrap_expr(node);
    if let Some(value) = literal(file, node) {
        return Some(value);
    }
    match node.kind() {
        "undefined" => Some(Value::Null),
        "identifier" | "shorthand_property_identifier" => env.get(file.text(node)).cloned(),
        "unary_expression" if file.name(node, "operator") == Some("!") => {
            Some(Value::Bool(!truthy(&eval_first_render(
                file,
                field(node, "argument")?,
                env,
                depth + 1,
            )?)))
        }
        "binary_expression" => {
            let operator = file.name(node, "operator")?;
            let left = field(node, "left")?;
            let right = field(node, "right")?;
            match operator {
                "&&" => {
                    let left = eval_first_render(file, left, env, depth + 1)?;
                    if !truthy(&left) {
                        Some(left)
                    } else {
                        eval_first_render(file, right, env, depth + 1)
                    }
                }
                "||" => {
                    let left = eval_first_render(file, left, env, depth + 1)?;
                    if truthy(&left) {
                        Some(left)
                    } else {
                        eval_first_render(file, right, env, depth + 1)
                    }
                }
                "??" => {
                    let left = eval_first_render(file, left, env, depth + 1)?;
                    if left != Value::Null {
                        Some(left)
                    } else {
                        eval_first_render(file, right, env, depth + 1)
                    }
                }
                "===" | "!==" => {
                    let left = eval_first_render(file, left, env, depth + 1)?;
                    let right = eval_first_render(file, right, env, depth + 1)?;
                    // Undefined is represented as null in this deliberately tiny proof slice:
                    // it is only used for nullable measurement initials, never as a general JS evaluator.
                    let same = left == right;
                    Some(Value::Bool(if operator == "===" { same } else { !same }))
                }
                ">" | ">=" | "<" | "<=" => {
                    let left = eval_first_render(file, left, env, depth + 1)?.as_f64()?;
                    let right = eval_first_render(file, right, env, depth + 1)?.as_f64()?;
                    Some(Value::Bool(match operator {
                        ">" => left > right,
                        ">=" => left >= right,
                        "<" => left < right,
                        _ => left <= right,
                    }))
                }
                _ => None,
            }
        }
        "ternary_expression" => {
            let condition = eval_first_render(file, field(node, "condition")?, env, depth + 1)?;
            eval_first_render(
                file,
                field(
                    node,
                    if truthy(&condition) {
                        "consequence"
                    } else {
                        "alternative"
                    },
                )?,
                env,
                depth + 1,
            )
        }
        _ => None,
    }
}

fn measurement_dependencies(
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    node: Ast<'_>,
) -> BTreeSet<String> {
    let mut reads = Vec::new();
    collect_unresolved_reads(file, slots, props_object, node, &mut reads, 0);
    let ids: BTreeSet<&str> = slots.iter().map(|slot| slot.id.as_str()).collect();
    let mut out = BTreeSet::new();
    fn visit(expr: &m::Expr, ids: &BTreeSet<&str>, out: &mut BTreeSet<String>) {
        match expr {
            m::Expr::Slot { slot, .. } if ids.contains(slot.as_str()) => {
                out.insert(slot.clone());
            }
            m::Expr::Array { items } => items.iter().for_each(|item| visit(item, ids, out)),
            m::Expr::Object { properties } => {
                properties.values().for_each(|value| visit(value, ids, out))
            }
            m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
                visit(object, ids, out);
                visit(key, ids, out);
            }
            m::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                visit(condition, ids, out);
                visit(consequent, ids, out);
                visit(alternate, ids, out);
            }
            m::Expr::Unary { value, .. } => visit(value, ids, out),
            m::Expr::Binary { left, right, .. } => {
                visit(left, ids, out);
                visit(right, ids, out);
            }
            m::Expr::Opaque { reads, .. } => reads.iter().for_each(|read| visit(read, ids, out)),
            _ => {}
        }
    }
    for read in &reads {
        visit(read, &ids, &mut out);
    }
    out
}

/// Compute additive measurement evidence for one initializer. `slots` are the earlier slots in
/// the same component, so dependencies are lexical and deterministic.
pub(super) fn evidence(
    files: &Files,
    file: &File,
    slots: &[m::Slot],
    props_object: Option<&str>,
    node: Ast<'_>,
) -> Option<m::Measurement> {
    let direct_hook = measurement_hook(files, file, node, 0);
    let direct_syntax = measurement_primitive(file, node, 0);
    let reads = measurement_dependencies(file, slots, props_object, node);
    let measured_reads: Vec<String> = reads
        .iter()
        .filter(|id| {
            slots
                .iter()
                .any(|slot| slot.id == **id && slot.measurement.is_some())
        })
        .cloned()
        .collect();
    if direct_hook.is_none() && !direct_syntax && measured_reads.is_empty() {
        return None;
    }
    let mut env = BTreeMap::new();
    for slot in slots {
        if let Some(first_render) = slot
            .measurement
            .as_ref()
            .and_then(|measurement| measurement.first_render.as_ref())
            .and_then(expr_json)
        {
            env.insert(slot.name.clone(), first_render);
        }
    }
    let first_render = direct_hook
        .clone()
        .flatten()
        .or_else(|| eval_first_render(file, node, &env, 0).map(|value| m::Expr::Literal { value }));
    // `dependsOn` is measurement lineage, not a complete read closure. Non-measured inputs
    // still appear in the lowered expression itself, but only measured slots participate in
    // finite-domain control selection.
    let depends_on = measured_reads;
    Some(m::Measurement {
        kind: m::MeasurementKind::Element,
        depends_on,
        first_render,
    })
}

fn return_expression(statement: Ast<'_>) -> Option<Ast<'_>> {
    (statement.kind() == "return_statement")
        .then(|| first(statement).map(unwrap_expr))
        .flatten()
}

fn pure_expr(
    file: &File,
    node: Ast<'_>,
    env: &BTreeMap<String, m::Expr>,
    depth: usize,
) -> Option<m::Expr> {
    if depth > 24 {
        return None;
    }
    let node = unwrap_expr(node);
    if let Some(value) = literal(file, node) {
        return Some(m::Expr::Literal { value });
    }
    match node.kind() {
        "undefined" => Some(m::Expr::Undefined),
        "identifier" | "shorthand_property_identifier" => env.get(file.text(node)).cloned(),
        "unary_expression" if file.name(node, "operator") == Some("!") => Some(m::Expr::Unary {
            operator: "!".into(),
            value: Box::new(pure_expr(file, field(node, "argument")?, env, depth + 1)?),
        }),
        "binary_expression" => {
            let operator = file.name(node, "operator")?;
            if !matches!(
                operator,
                "&&" | "||" | "??" | "===" | "!==" | ">" | ">=" | "<" | "<="
            ) {
                return None;
            }
            Some(m::Expr::Binary {
                operator: operator.into(),
                left: Box::new(pure_expr(file, field(node, "left")?, env, depth + 1)?),
                right: Box::new(pure_expr(file, field(node, "right")?, env, depth + 1)?),
            })
        }
        "ternary_expression" => Some(m::Expr::Conditional {
            condition: Box::new(pure_expr(file, field(node, "condition")?, env, depth + 1)?),
            consequent: Box::new(pure_expr(
                file,
                field(node, "consequence")?,
                env,
                depth + 1,
            )?),
            alternate: Box::new(pure_expr(
                file,
                field(node, "alternative")?,
                env,
                depth + 1,
            )?),
        }),
        _ => None,
    }
}

fn returned_expression_from_block<'a>(
    _file: &'a File,
    node: Ast<'a>,
    depth: usize,
) -> Option<Ast<'a>> {
    if depth > 8 {
        return None;
    }
    if let Some(expr) = return_expression(node) {
        return Some(expr);
    }
    if node.kind() != "statement_block" {
        return None;
    }
    let statements = children(node);
    if statements.len() != 1 {
        return None;
    }
    return_expression(statements[0])
}

fn pure_function_body(
    file: &File,
    function: Ast<'_>,
    env: &BTreeMap<String, m::Expr>,
    depth: usize,
) -> Option<m::Expr> {
    if depth > 6 {
        return None;
    }
    let body = unwrap_expr(field(function, "body")?);
    if body.kind() != "statement_block" {
        return pure_expr(file, body, env, depth + 1);
    }
    let statements = children(body);
    let mut final_return = None;
    let mut guards = Vec::new();
    for statement in statements {
        match statement.kind() {
            "return_statement" => {
                if final_return.is_some() {
                    return None;
                }
                final_return = return_expression(statement);
            }
            "if_statement"
                if final_return.is_none() && field(statement, "alternative").is_none() =>
            {
                let consequence = field(statement, "consequence")?;
                let returned = returned_expression_from_block(file, consequence, depth + 1)?;
                guards.push((field(statement, "condition")?, returned));
            }
            "function_declaration" => {}
            _ => return None,
        }
    }
    let mut expr = pure_expr(file, final_return?, env, depth + 1)?;
    for (condition, returned) in guards.into_iter().rev() {
        expr = m::Expr::Conditional {
            condition: Box::new(pure_expr(file, condition, env, depth + 1)?),
            consequent: Box::new(pure_expr(file, returned, env, depth + 1)?),
            alternate: Box::new(expr),
        };
    }
    Some(expr)
}

/// Lower a bounded pure project function in a measurement-derived chain. This is deliberately
/// narrower than JavaScript evaluation: identifier parameters, literals, logical/equality
/// operators, ternaries, and guard returns only. It exists so a finite measured value can flow
/// through source-declared derivations such as a tab-bar slot helper.
pub(super) fn measurement_call_expr(
    files: &Files,
    file: &File,
    call: Ast<'_>,
    slots: &[m::Slot],
    props_object: Option<&str>,
) -> Option<m::Expr> {
    if call.kind() != "call_expression" {
        return None;
    }
    let dependencies = measurement_dependencies(file, slots, props_object, call);
    if !dependencies.iter().any(|id| {
        slots
            .iter()
            .any(|slot| slot.id == *id && slot.measurement.is_some())
    }) {
        return None;
    }
    let callee = field(call, "function").map(unwrap_expr)?;
    let (target, function) = function_declaration(files, file, callee)?;
    let parameters = children(field(function, "parameters")?)
        .into_iter()
        .map(|parameter| {
            let pattern = field(parameter, "pattern").unwrap_or(parameter);
            (pattern.kind() == "identifier").then(|| target.text(pattern).to_owned())
        })
        .collect::<Option<Vec<_>>>()?;
    let arguments = children(field(call, "arguments")?);
    if parameters.len() != arguments.len() {
        return None;
    }
    let mut env = BTreeMap::new();
    for (parameter, argument) in parameters.into_iter().zip(arguments) {
        env.insert(
            parameter,
            derived_expr(file, slots, props_object, argument, 0)?,
        );
    }
    pure_function_body(target, function, &env, 0)
}
