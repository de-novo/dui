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

/// What a component returns, read from its statements before any of it is converted, so that a
/// body that cannot be read leaves nothing in the model.
enum Returned<'a> {
    Content(Ast<'a>),
    Early {
        exits: Vec<Exit<'a>>,
        last: Ast<'a>,
    },
    Switch {
        statement: Ast<'a>,
        value: Ast<'a>,
        cases: Vec<(Ast<'a>, Returned<'a>)>,
        fallback: Option<Box<Returned<'a>>>,
    },
}

/// An early return and the conditions that lead to it, from the outermost `if` inwards.
struct Exit<'a> {
    condition: Ast<'a>,
    inner: Vec<Ast<'a>>,
    content: Returned<'a>,
}

/// A statement that returns nothing and leaves what follows it as it is.
fn passes_through(statement: Ast<'_>) -> bool {
    matches!(
        statement.kind(),
        "lexical_declaration"
            | "variable_declaration"
            | "expression_statement"
            | "function_declaration"
    )
}

/// The early returns of an `if` without an `else`.
fn early_exits<'a>(file: &'a File, statement: Ast<'a>) -> Option<Vec<Exit<'a>>> {
    if field(statement, "alternative").is_some() {
        return None;
    }
    let condition = field(statement, "condition")?;
    let consequence = field(statement, "consequence")?;
    let returned = if consequence.kind() == "statement_block" {
        read_statements(file, children(consequence))
    } else {
        return_expression(consequence).map(Returned::Content)
    };
    if let Some(content) = returned {
        return Some(vec![Exit {
            condition,
            inner: Vec::new(),
            content,
        }]);
    }
    if consequence.kind() != "statement_block" {
        return None;
    }
    // No return ends the block, so what follows the `if` still shows when none of its own
    // conditions holds.
    let mut exits = Vec::new();
    for inner in children(consequence) {
        if inner.kind() == "if_statement" {
            if contains_return(inner) {
                exits.extend(early_exits(file, inner)?);
            }
        } else if !passes_through(inner) {
            return None;
        }
    }
    for exit in &mut exits {
        let nested = std::mem::replace(&mut exit.condition, condition);
        exit.inner.insert(0, nested);
    }
    Some(exits)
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
    exit: &Exit<'_>,
    yes: m::Node,
    otherwise: m::Node,
    id: String,
) -> m::Node {
    let location = cx.file.loc(exit.condition);
    let (on, when) = if exit.inner.is_empty() {
        let (on, when, _left, _right, _operator) = condition_shape(cx.file, exit.condition);
        (cx.expr(on), when)
    } else {
        let outer = cx.expr(unwrap_expr(exit.condition));
        let all = exit
            .inner
            .iter()
            .fold(outer, |left, condition| m::Expr::Binary {
                operator: "&&".into(),
                left: Box::new(left),
                right: Box::new(cx.expr(unwrap_expr(*condition))),
            });
        (all, m::Match::Truthy(true))
    };
    m::Node::Branch(m::Branch {
        id,
        on,
        arms: vec![
            m::Arm {
                when,
                children: vec![yes],
            },
            m::Arm {
                when: m::Match::Otherwise,
                children: vec![otherwise],
            },
        ],
        location,
    })
}

pub(crate) fn contains_return(node: Ast<'_>) -> bool {
    node.kind() == "return_statement"
        || !matches!(
            node.kind(),
            "arrow_function" | "function_expression" | "function_declaration" | "method_definition"
        ) && children(node).into_iter().any(contains_return)
}

fn read_statements<'a>(file: &'a File, statements: Vec<Ast<'a>>) -> Option<Returned<'a>> {
    let mut exits = Vec::new();
    let mut early = Vec::new();
    let mut last = None;
    for statement in statements {
        match statement.kind() {
            _ if passes_through(statement) => {}
            "return_statement" => {
                if last.is_some() {
                    return None;
                }
                last = return_expression(statement);
            }
            "if_statement" if last.is_none() => {
                if contains_return(statement) {
                    exits.extend(early_exits(file, statement)?);
                    early.push(statement);
                }
            }
            "switch_statement" if last.is_none() && exits.is_empty() => {
                return read_switch(file, statement);
            }
            _ => return None,
        }
    }
    let last = last?;
    if let Some(value) = shared_constant(file, last, &early) {
        return Some(Returned::Content(value));
    }
    Some(if exits.is_empty() {
        Returned::Content(last)
    } else {
        Returned::Early { exits, last }
    })
}

/// The JSX constant that the last return and every early one name. A nested block with other
/// statements could shadow the identifier.
fn shared_constant<'a>(file: &'a File, last: Ast<'a>, early: &[Ast<'a>]) -> Option<Ast<'a>> {
    if last.kind() != "identifier" {
        return None;
    }
    let value = render::enclosing_const(file, last, file.text(last))
        .filter(|value| matches!(value.kind(), "jsx_element" | "jsx_self_closing_element"))?;
    let same = early.iter().all(|statement| {
        let Some(consequence) = field(*statement, "consequence") else {
            return false;
        };
        let returned = if consequence.kind() == "statement_block" {
            match children(consequence)[..] {
                [only] => only,
                _ => return false,
            }
        } else {
            consequence
        };
        return_expression(returned).is_some_and(|expr| {
            expr.kind() == "identifier"
                && file.text(expr) == file.text(last)
                && value.end_byte() < expr.start_byte()
        })
    });
    same.then_some(value)
}

fn read_switch<'a>(file: &'a File, statement: Ast<'a>) -> Option<Returned<'a>> {
    let value = field(statement, "value")?;
    let mut cases = Vec::new();
    let mut fallback = None;
    for case in children(field(statement, "body")?) {
        if case.kind() == "switch_default" {
            fallback = Some(Box::new(read_statements(file, children(case))?));
        } else if case.kind() == "switch_case" {
            let case_value = field(case, "value")?;
            let statements = children(case)
                .into_iter()
                .filter(|child| *child != case_value)
                .collect();
            cases.push((case_value, read_statements(file, statements)?));
        }
    }
    Some(Returned::Switch {
        statement,
        value,
        cases,
        fallback,
    })
}

fn returned_node(cx: &mut render::Context<'_>, returned: &Returned<'_>, id: String) -> m::Node {
    match returned {
        Returned::Content(content) => cx.node(*content, id),
        Returned::Early { exits, last } => {
            let mut root = cx.node(*last, format!("{id}.final"));
            for (index, exit) in exits.iter().rev().enumerate() {
                let branch_id = format!("{id}.return{index}");
                let yes = returned_node(cx, &exit.content, format!("{branch_id}.content"));
                root = conditional_node(cx, exit, yes, root, branch_id);
            }
            root
        }
        Returned::Switch {
            statement,
            value,
            cases,
            fallback,
        } => {
            let discriminant = cx.expr(*value);
            let contents: Vec<_> = cases
                .iter()
                .enumerate()
                .map(|(index, (_, content))| {
                    returned_node(cx, content, format!("{id}.case{index}"))
                })
                .collect();
            let children = fallback
                .iter()
                .map(|content| returned_node(cx, content, format!("{id}.default")))
                .collect();
            let mut otherwise = m::Node::Fragment(m::Fragment {
                provides: None,
                children,
                id: format!("{id}.otherwise"),
                location: cx.file.loc(*statement),
            });
            for (index, ((case_value, _), content)) in cases.iter().zip(contents).enumerate().rev()
            {
                otherwise = m::Node::Branch(m::Branch {
                    id: format!("{id}.switch{index}"),
                    on: m::Expr::Binary {
                        operator: "===".into(),
                        left: Box::new(discriminant.clone()),
                        right: Box::new(cx.expr(*case_value)),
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
                    location: cx.file.loc(*case_value),
                });
            }
            otherwise
        }
    }
}

fn statements_root(
    cx: &mut render::Context<'_>,
    statements: Vec<Ast<'_>>,
    id: String,
) -> Option<m::Node> {
    let returned = read_statements(cx.file, statements)?;
    Some(returned_node(cx, &returned, id))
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
