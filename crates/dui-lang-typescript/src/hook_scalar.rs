//! Bounded scalar custom hooks whose first client value is one React `useState` initial.
//! The projection is intentionally narrow: one returned state binding whose initial value does not read inputs,
//! and no control flow. Effects are not executed; they cannot change the already created
//! first-render state value in this model.
use super::{
    derived_values::SlotReads,
    initial_media_query,
    symbols::{Files, symbol},
};
use crate::syntax::{File, children, field, first, unwrap_expr};
use dui_core::source_model as m;
use std::collections::BTreeSet;
use tree_sitter::Node as Ast;

fn react_use_state<'a>(file: &'a File, call: Ast<'a>) -> Option<Ast<'a>> {
    if call.kind() != "call_expression" {
        return None;
    }
    let function = field(call, "function")?;
    if function.kind() == "identifier"
        && file
            .bindings
            .get(file.text(function))
            .is_some_and(|(module, export)| module == "react" && export == "useState")
    {
        return Some(function);
    }
    if function.kind() == "member_expression"
        && file.name(function, "property") == Some("useState")
        && field(function, "object").is_some_and(|object| {
            file.bindings
                .get(file.text(object))
                .is_some_and(|(module, export)| {
                    module == "react" && matches!(export.as_str(), "default" | "*")
                })
        })
    {
        return Some(function);
    }
    None
}

fn array_state_name<'a>(file: &'a File, pattern: Ast<'a>) -> Option<&'a str> {
    if pattern.kind() != "array_pattern" {
        return None;
    }
    let first = children(pattern)
        .into_iter()
        .find(|child| child.kind() == "identifier")?;
    Some(file.text(first))
}

fn react_call(file: &File, node: Ast<'_>, names: &[&str]) -> bool {
    if node.kind() != "call_expression" {
        return false;
    }
    let Some(function) = field(node, "function") else {
        return false;
    };
    if function.kind() == "identifier" {
        return names.contains(&file.text(function))
            && file
                .bindings
                .get(file.text(function))
                .is_some_and(|(module, export)| {
                    module == "react" && export == file.text(function)
                });
    }
    function.kind() == "member_expression"
        && file
            .name(function, "property")
            .is_some_and(|property| names.contains(&property))
        && field(function, "object").is_some_and(|object| {
            file.bindings
                .get(file.text(object))
                .is_some_and(|(module, export)| {
                    module == "react" && matches!(export.as_str(), "default" | "*")
                })
        })
}

fn neutral_declaration(file: &File, statement: Ast<'_>) -> bool {
    children(statement).into_iter().all(|declaration| {
        if declaration.kind() != "variable_declarator" {
            return true;
        }
        let Some(value) = field(declaration, "value").map(unwrap_expr) else {
            return true;
        };
        react_call(file, value, &["useState", "useRef", "useMemo"])
            || super::render::static_literal(file, value).is_some()
    })
}

fn ref_current_write(file: &File, node: Ast<'_>, refs: &BTreeSet<String>) -> bool {
    if node.kind() != "assignment_expression" {
        return false;
    }
    let Some(left) = field(node, "left").map(unwrap_expr) else {
        return false;
    };
    left.kind() == "member_expression"
        && file.name(left, "property") == Some("current")
        && field(left, "object")
            .is_some_and(|object| object.kind() == "identifier" && refs.contains(file.text(object)))
}

fn neutral_statement(file: &File, statement: Ast<'_>, refs: &BTreeSet<String>) -> bool {
    match statement.kind() {
        "lexical_declaration" | "variable_declaration" => neutral_declaration(file, statement),
        "function_declaration" | "return_statement" => true,
        "expression_statement" => first(statement).is_some_and(|expression| {
            let expression = unwrap_expr(expression);
            react_call(file, expression, &["useEffect", "useLayoutEffect"])
                || ref_current_write(file, expression, refs)
        }),
        _ => false,
    }
}

fn hook_body_return<'a>(file: &'a File, body: Ast<'a>) -> Option<Ast<'a>> {
    let body = unwrap_expr(body);
    if body.kind() != "statement_block" {
        return Some(body);
    }
    let statements = children(body);
    let mut refs = BTreeSet::new();
    for statement in &statements {
        if !matches!(
            statement.kind(),
            "lexical_declaration" | "variable_declaration"
        ) {
            continue;
        }
        for declaration in children(*statement) {
            if declaration.kind() != "variable_declarator" {
                continue;
            }
            let Some(pattern) = field(declaration, "name") else {
                continue;
            };
            let Some(value) = field(declaration, "value").map(unwrap_expr) else {
                continue;
            };
            if pattern.kind() == "identifier" && react_call(file, value, &["useRef"]) {
                refs.insert(file.text(pattern).to_owned());
            }
        }
    }
    if statements
        .iter()
        .any(|statement| !neutral_statement(file, *statement, &refs))
        || statements
            .iter()
            .filter(|statement| statement.kind() == "return_statement")
            .count()
            != 1
    {
        return None;
    }
    statements
        .into_iter()
        .find(|statement| statement.kind() == "return_statement")
        .and_then(first)
        .map(unwrap_expr)
}

fn hook_parameterless(function: Ast<'_>) -> bool {
    matches!(
        function.kind(),
        "arrow_function" | "function_expression" | "function_declaration"
    ) && !function
        .children(&mut function.walk())
        .any(|child| child.kind() == "async")
}

fn scalar_from_function(
    files: &Files,
    file: &File,
    function: Ast<'_>,
    depth: usize,
) -> Option<m::Expr> {
    if depth > 6 || !hook_parameterless(function) {
        return None;
    }
    let body = field(function, "body")?;
    let returned = hook_body_return(file, body)?;
    if returned.kind() == "call_expression" {
        return initial(files, file, returned, depth + 1);
    }
    if returned.kind() != "identifier" {
        return None;
    }
    let name = file.text(returned);
    let body = unwrap_expr(body);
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
            if array_state_name(file, pattern) != Some(name) {
                continue;
            }
            let call = unwrap_expr(field(declaration, "value")?);
            let callee = react_use_state(file, call)?;
            let initializer = field(call, "arguments").and_then(first)?;
            return super::render::static_literal(file, initializer)
                .map(|value| m::Expr::Literal { value })
                .or_else(|| {
                    initial_media_query::lazy_initializer(file, function, callee, initializer)
                })
                .or_else(|| {
                    initial_media_query::initializer_expression(
                        SlotReads {
                            file,
                            slots: &[],
                            props_object: None,
                        },
                        function,
                        callee,
                        initializer,
                    )
                })
                .filter(|expr| {
                    matches!(expr, m::Expr::Literal { .. })
                        || serde_json::to_string(expr)
                            .is_ok_and(|text| text.contains("\"kind\":\"viewport"))
                });
        }
    }
    None
}

/// Project the first value of a parameterless scalar state hook, without running project code.
pub(super) fn initial(files: &Files, file: &File, call: Ast<'_>, depth: usize) -> Option<m::Expr> {
    if depth > 6 {
        return None;
    }
    let callee = field(call, "function").map(unwrap_expr)?;
    if callee.kind() != "identifier" {
        return None;
    }
    let (target, export) = symbol(files, file, file.text(callee))?;
    let declaration = target
        .declarations()
        .into_iter()
        .find(|node| target.name(*node, "name") == Some(export))?;
    if declaration.kind() == "function_declaration" {
        return scalar_from_function(files, target, declaration, depth + 1);
    }
    if declaration.kind() == "variable_declarator" {
        let function = unwrap_expr(field(declaration, "value")?);
        if matches!(function.kind(), "arrow_function" | "function_expression") {
            return scalar_from_function(files, target, function, depth + 1);
        }
    }
    None
}
