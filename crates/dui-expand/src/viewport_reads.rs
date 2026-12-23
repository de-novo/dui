//! Which expressions read the viewport.

use dui_core::source_model as sm;

pub(crate) fn expr_has_viewport_read(expr: &sm::Expr) -> bool {
    match expr {
        sm::Expr::ViewportMatches { .. }
        | sm::Expr::ViewportMedia { .. }
        | sm::Expr::ViewportWidth
        | sm::Expr::ViewportHeight => true,
        sm::Expr::Array { items } => items.iter().any(expr_has_viewport_read),
        sm::Expr::Object { properties } => properties.values().any(expr_has_viewport_read),
        sm::Expr::Index { object, key } | sm::Expr::OptionalIndex { object, key } => {
            expr_has_viewport_read(object) || expr_has_viewport_read(key)
        }
        sm::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            expr_has_viewport_read(condition)
                || expr_has_viewport_read(consequent)
                || expr_has_viewport_read(alternate)
        }
        sm::Expr::Unary { value, .. } => expr_has_viewport_read(value),
        sm::Expr::Binary { left, right, .. } => {
            expr_has_viewport_read(left) || expr_has_viewport_read(right)
        }
        sm::Expr::Opaque { reads, .. } => reads.iter().any(expr_has_viewport_read),
        sm::Expr::Record { base, fields } => {
            base.as_deref().is_some_and(expr_has_viewport_read)
                || fields.values().any(expr_has_viewport_read)
        }
        sm::Expr::Project { source, body, .. } => {
            expr_has_viewport_read(source) || expr_has_viewport_read(body)
        }
        sm::Expr::SelectRows { source, equals, .. } => {
            expr_has_viewport_read(source) || expr_has_viewport_read(equals)
        }
        sm::Expr::Entries { source } | sm::Expr::MapPairs { source } => {
            expr_has_viewport_read(source)
        }
        sm::Expr::Function { body, .. } => expr_has_viewport_read(body),
        sm::Expr::Program { statements } => statements.iter().any(|statement| match statement {
            sm::ProgramStatement::Declare { value, .. } => {
                value.as_ref().is_some_and(expr_has_viewport_read)
            }
            sm::ProgramStatement::Assign { value, .. } => expr_has_viewport_read(value),
            sm::ProgramStatement::Evaluate { expression } => expr_has_viewport_read(expression),
            sm::ProgramStatement::If {
                condition,
                consequent,
                alternate,
            } => {
                expr_has_viewport_read(condition)
                    || consequent.iter().any(|statement| {
                        expr_has_viewport_read(&sm::Expr::Program {
                            statements: vec![statement.clone()],
                        })
                    })
                    || alternate.iter().any(|statement| {
                        expr_has_viewport_read(&sm::Expr::Program {
                            statements: vec![statement.clone()],
                        })
                    })
            }
            sm::ProgramStatement::ForOf { source, body, .. } => {
                expr_has_viewport_read(source)
                    || body.iter().any(|statement| {
                        expr_has_viewport_read(&sm::Expr::Program {
                            statements: vec![statement.clone()],
                        })
                    })
            }
            sm::ProgramStatement::For {
                init,
                condition,
                update,
                body,
            } => {
                init.iter().any(|statement| {
                    expr_has_viewport_read(&sm::Expr::Program {
                        statements: vec![statement.clone()],
                    })
                }) || condition.as_ref().is_some_and(expr_has_viewport_read)
                    || update.iter().chain(body.iter()).any(|statement| {
                        expr_has_viewport_read(&sm::Expr::Program {
                            statements: vec![statement.clone()],
                        })
                    })
            }
            sm::ProgramStatement::Continue | sm::ProgramStatement::Break => false,
            sm::ProgramStatement::Return { value } => {
                value.as_ref().is_some_and(expr_has_viewport_read)
            }
            sm::ProgramStatement::Push { target, values } => {
                expr_has_viewport_read(target) || values.iter().any(expr_has_viewport_read)
            }
            sm::ProgramStatement::SetAdd { target, value } => {
                expr_has_viewport_read(target) || expr_has_viewport_read(value)
            }
            sm::ProgramStatement::MapSet { target, key, value } => {
                expr_has_viewport_read(target)
                    || expr_has_viewport_read(key)
                    || expr_has_viewport_read(value)
            }
        }),
        sm::Expr::Call { callee, arguments } => {
            expr_has_viewport_read(callee) || arguments.iter().any(expr_has_viewport_read)
        }
        sm::Expr::Builtin { arguments, .. } => arguments.iter().any(expr_has_viewport_read),
        _ => false,
    }
}
