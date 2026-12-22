//! Owns finding component functions and reading the statements that return their root.

use super::{
    render,
    symbols::literal,
    syntax::{File, children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

pub(crate) fn return_expression(statement: Ast<'_>) -> Option<Ast<'_>> {
    if statement.kind() != "return_statement" {
        return None;
    }
    first(statement).map(unwrap_expr)
}

fn conditional_return(statement: Ast<'_>) -> Option<(Ast<'_>, Ast<'_>)> {
    if statement.kind() != "if_statement" || field(statement, "alternative").is_some() {
        return None;
    }
    let condition = field(statement, "condition")?;
    let consequence = field(statement, "consequence")?;
    if consequence.kind() == "return_statement"
        || consequence.kind() == "statement_block" && contains_return(consequence)
    {
        return Some((condition, consequence));
    }
    None
}

fn condition_shape<'a>(
    file: &'a File,
    condition: Ast<'a>,
) -> (
    Ast<'a>,
    m::Match,
    Option<Ast<'a>>,
    Option<Ast<'a>>,
    Option<&'a str>,
) {
    let condition = unwrap_expr(condition);
    if condition.kind() == "binary_expression" {
        let operator = file.name(condition, "operator");
        if matches!(operator, Some("&&" | "||")) {
            return (
                condition,
                m::Match::Truthy(true),
                field(condition, "left"),
                field(condition, "right"),
                operator,
            );
        }
        if operator == Some("===")
            && let (Some(left), Some(value)) = (
                field(condition, "left"),
                field(condition, "right").and_then(|right| literal(file, right)),
            )
        {
            return (left, m::Match::Equals(value), None, None, None);
        }
    }
    if condition.kind() == "unary_expression"
        && file.name(condition, "operator") == Some("!")
        && let Some(argument) = field(condition, "argument")
    {
        return (argument, m::Match::Truthy(false), None, None, None);
    }
    (condition, m::Match::Truthy(true), None, None, None)
}

fn conditional_node(
    cx: &mut render::Context<'_>,
    condition: Ast<'_>,
    yes: m::Node,
    otherwise: m::Node,
    id: String,
) -> m::Node {
    let location = cx.file.loc(condition);
    let (on, when, _left, _right, _operator) = condition_shape(cx.file, condition);
    let (truthy, fallback) = (yes, otherwise);
    m::Node::Branch(m::Branch {
        id,
        on: cx.expr(on),
        arms: vec![
            m::Arm {
                when,
                children: vec![truthy],
            },
            m::Arm {
                when: m::Match::Otherwise,
                children: vec![fallback],
            },
        ],
        location,
    })
}

fn consequence_node(
    cx: &mut render::Context<'_>,
    consequence: Ast<'_>,
    id: String,
) -> Option<m::Node> {
    if consequence.kind() == "return_statement" {
        return return_expression(consequence).map(|content| cx.node(content, id));
    }
    if consequence.kind() == "statement_block" {
        return statements_root(cx, children(consequence), id);
    }
    None
}

pub(crate) fn contains_return(node: Ast<'_>) -> bool {
    node.kind() == "return_statement"
        || !matches!(
            node.kind(),
            "arrow_function" | "function_expression" | "function_declaration" | "method_definition"
        ) && children(node).into_iter().any(contains_return)
}

fn statements_root(
    cx: &mut render::Context<'_>,
    statements: Vec<Ast<'_>>,
    id: String,
) -> Option<m::Node> {
    let mut conditional = Vec::new();
    let mut final_return = None;
    for statement in &statements {
        match statement.kind() {
            "lexical_declaration"
            | "variable_declaration"
            | "expression_statement"
            | "function_declaration" => {}
            "return_statement" => {
                if final_return.is_some() {
                    return None;
                }
                final_return = return_expression(*statement);
            }
            "if_statement" if final_return.is_none() => {
                if let Some(early) = conditional_return(*statement) {
                    conditional.push(early);
                } else if contains_return(*statement) {
                    return None;
                }
            }
            "switch_statement" if final_return.is_none() && conditional.is_empty() => {
                return switch_root(cx, *statement, id);
            }
            _ => return None,
        }
    }
    let final_return = final_return?;
    // Only collapse multiple returns when every arm returns the same lexical JSX
    // constant. A nested block with other statements could shadow the identifier.
    if final_return.kind() == "identifier"
        && let Some(value) =
            render::enclosing_const(cx.file, final_return, cx.file.text(final_return))
        && matches!(value.kind(), "jsx_element" | "jsx_self_closing_element")
        && conditional.iter().all(|(_, consequence)| {
            let statement = if consequence.kind() == "statement_block" {
                let body = children(*consequence);
                if body.len() != 1 {
                    return false;
                }
                body[0]
            } else {
                *consequence
            };
            return_expression(statement).is_some_and(|expr| {
                expr.kind() == "identifier"
                    && cx.file.text(expr) == cx.file.text(final_return)
                    && value.end_byte() < expr.start_byte()
            })
        })
    {
        return Some(cx.node(value, id));
    }

    let final_id = if conditional.is_empty() {
        id.clone()
    } else {
        format!("{id}.final")
    };
    let mut root = cx.node(final_return, final_id);
    for (index, (condition, consequence)) in conditional.iter().rev().enumerate() {
        let branch_id = format!("{id}.return{index}");
        let yes = consequence_node(cx, *consequence, format!("{branch_id}.content"))?;
        root = conditional_node(cx, *condition, yes, root, branch_id);
    }
    Some(root)
}

fn switch_root(cx: &mut render::Context<'_>, statement: Ast<'_>, id: String) -> Option<m::Node> {
    let value = crate::syntax::field(statement, "value")?;
    let body = crate::syntax::field(statement, "body")?;
    let discriminant = cx.expr(value);
    let mut cases = Vec::new();
    let mut fallback = Vec::new();
    for case in children(body) {
        if case.kind() == "switch_default" {
            fallback = vec![statements_root(
                cx,
                children(case),
                format!("{id}.default"),
            )?];
        } else if case.kind() == "switch_case" {
            let case_value = crate::syntax::field(case, "value")?;
            let statements = children(case)
                .into_iter()
                .filter(|child| *child != case_value)
                .collect();
            let content = statements_root(cx, statements, format!("{id}.case{}", cases.len()))?;
            cases.push((case_value, content));
        }
    }
    let mut otherwise = m::Node::Fragment(m::Fragment {
        provides: None,
        children: fallback,
        id: format!("{id}.otherwise"),
        location: cx.file.loc(statement),
    });
    let count = cases.len();
    for (index, (case_value, content)) in cases.into_iter().rev().enumerate() {
        otherwise = m::Node::Branch(m::Branch {
            id: format!("{id}.switch{}", count - index - 1),
            on: m::Expr::Binary {
                operator: "===".into(),
                left: Box::new(discriminant.clone()),
                right: Box::new(cx.expr(case_value)),
            },
            arms: vec![
                m::Arm {
                    when: m::Match::Truthy(true),
                    children: vec![content],
                },
                m::Arm {
                    when: m::Match::Otherwise,
                    children: vec![otherwise],
                },
            ],
            location: cx.file.loc(case_value),
        });
    }
    Some(otherwise)
}

pub(crate) fn component_root(cx: &mut render::Context<'_>, f: Ast<'_>, id: String) -> m::Node {
    if f.kind() == "method_definition" {
        let body = field(f, "body").filter(|body| body.kind() == "statement_block");
        return body
            .and_then(|body| statements_root(cx, children(body), id.clone()))
            .or_else(|| crate::symbols::returned(f).map(|n| cx.node(n, id.clone())))
            .unwrap_or_else(|| {
                m::Node::Placeholder(m::Placeholder {
                    id,
                    reason: "Unsupported component body".into(),
                    subject: None,
                    location: cx.file.loc(f),
                })
            });
    }
    let Some(body) = field(f, "body") else {
        return m::Node::Placeholder(m::Placeholder {
            id,
            reason: "Unsupported component body".into(),
            subject: None,
            location: cx.file.loc(f),
        });
    };
    if body.kind() != "statement_block" {
        return cx.node(unwrap_expr(body), id);
    }
    statements_root(cx, children(body), id.clone()).unwrap_or_else(|| {
        crate::symbols::returned(f)
            .map(|n| cx.node(n, id.clone()))
            .unwrap_or_else(|| {
                m::Node::Placeholder(m::Placeholder {
                    id,
                    reason: "Unsupported component body".into(),
                    subject: None,
                    location: cx.file.loc(f),
                })
            })
    })
}

pub(crate) fn component_functions_with_defaults<'a>(
    file: &'a File,
    extras: &BTreeMap<String, Vec<String>>,
) -> Vec<(String, Ast<'a>)> {
    let mut out: Vec<(String, Ast<'a>)> = file
        .functions()
        .into_iter()
        .map(|(name, function)| (name.to_owned(), function))
        .collect();
    if let Some(names) = extras.get(&file.path) {
        for name in names {
            if out.iter().any(|(known, _)| known == name) {
                continue;
            }
            if let Some(function) = file.component_declaration(name) {
                out.push((name.clone(), function));
            }
        }
    }
    out
}
