//! Recognizes project functions that reduce to one returned expression or a switch.

use super::syntax_values::parameter_binding;
use crate::{
    symbols::literal,
    syntax::{File, children, field, first, unwrap_expr},
};
use tree_sitter::Node as Ast;

type ProjectFunctionParam = (String, bool, bool);

/// The body of a single-expression project function. A statement body must contain exactly
/// one return statement; this is a substitution boundary, not general control-flow evaluation.
pub(super) fn project_function_parts<'a>(
    file: &'a File,
    name: &str,
) -> Option<(Vec<ProjectFunctionParam>, Ast<'a>)> {
    let function = file.declarations().into_iter().find_map(|declaration| {
        if file.name(declaration, "name") != Some(name) {
            return None;
        }
        match declaration.kind() {
            "function_declaration" | "function_expression" | "arrow_function" => Some(declaration),
            "variable_declarator" => {
                let value = unwrap_expr(field(declaration, "value")?);
                matches!(value.kind(), "arrow_function" | "function_expression").then_some(value)
            }
            _ => None,
        }
    })?;
    let parameters = children(field(function, "parameters")?)
        .into_iter()
        .map(|parameter| parameter_binding(file, parameter))
        .collect::<Option<Vec<_>>>()?;
    let body = field(function, "body")?;
    let expression = if body.kind() == "statement_block" {
        let statements = children(body);
        let [statement] = statements.as_slice() else {
            return None;
        };
        (statement.kind() == "return_statement").then(|| first(*statement))??
    } else {
        body
    };
    Some((parameters, unwrap_expr(expression)))
}

pub(super) struct SwitchFunctionParts<'a> {
    pub(super) parameters: Vec<(String, bool, bool)>,
    pub(super) discriminant: Ast<'a>,
    pub(super) cases: Vec<(serde_json::Value, Ast<'a>)>,
    pub(super) default: Option<Ast<'a>>,
}

fn single_return_expression(statement: Ast<'_>) -> Option<Ast<'_>> {
    if statement.kind() == "return_statement" {
        return first(statement).map(unwrap_expr);
    }
    if statement.kind() == "statement_block" {
        let statements = children(statement);
        let [statement] = statements.as_slice() else {
            return None;
        };
        return single_return_expression(*statement);
    }
    None
}

/// A function whose whole body is one exhaustive-by-source switch of single-return
/// cases. This is still a substitution boundary: no loops, mutation, or fallthrough.
pub(super) fn project_switch_function_parts<'a>(
    file: &'a File,
    name: &str,
) -> Option<SwitchFunctionParts<'a>> {
    let function = file.declarations().into_iter().find_map(|declaration| {
        if file.name(declaration, "name") != Some(name) {
            return None;
        }
        match declaration.kind() {
            "function_declaration" | "function_expression" | "arrow_function" => Some(declaration),
            "variable_declarator" => {
                let value = unwrap_expr(field(declaration, "value")?);
                matches!(value.kind(), "arrow_function" | "function_expression").then_some(value)
            }
            _ => None,
        }
    })?;
    let parameters = children(field(function, "parameters")?)
        .into_iter()
        .map(|parameter| parameter_binding(file, parameter))
        .collect::<Option<Vec<_>>>()?;
    let body = children(field(function, "body")?);
    let [statement] = body.as_slice() else {
        return None;
    };
    if statement.kind() != "switch_statement" {
        return None;
    }
    let discriminant = field(*statement, "value").map(unwrap_expr)?;
    let mut cases = Vec::new();
    let mut default = None;
    for clause in children(field(*statement, "body")?) {
        match clause.kind() {
            "switch_case" => {
                let value = literal(file, field(clause, "value")?)?;
                let returned = single_return_expression(field(clause, "body")?)?;
                cases.push((value, returned));
            }
            "switch_default" => {
                if default.is_some() {
                    return None;
                }
                default = Some(single_return_expression(field(clause, "body")?)?);
            }
            _ => return None,
        }
    }
    if cases.is_empty() {
        return None;
    }
    Some(SwitchFunctionParts {
        parameters,
        discriminant,
        cases,
        default,
    })
}

pub(super) fn is_rest_input_reference(file: &File, node: Ast<'_>, input: &str) -> bool {
    let node = unwrap_expr(node);
    if matches!(node.kind(), "identifier" | "shorthand_property_identifier") {
        return file.text(node) == input;
    }
    node.kind() == "spread_element"
        && first(node).is_some_and(|inner| {
            let inner = unwrap_expr(inner);
            matches!(inner.kind(), "identifier" | "shorthand_property_identifier")
                && file.text(inner) == input
        })
}
