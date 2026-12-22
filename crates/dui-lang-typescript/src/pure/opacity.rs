//! Owns whether an expression contains parts the compiler could not prove.

use dui_core::source_model as m;
use std::collections::BTreeSet;

pub(super) fn is_opaque(expr: &m::Expr) -> bool {
    matches!(expr, m::Expr::Opaque { .. })
}

fn program_statement_has_opaque(statement: &m::ProgramStatement) -> bool {
    match statement {
        m::ProgramStatement::Declare { value, .. } => value.as_ref().is_some_and(has_opaque),
        m::ProgramStatement::Assign { value, .. } => has_opaque(value),
        m::ProgramStatement::Evaluate { expression } => has_opaque(expression),
        m::ProgramStatement::If {
            condition,
            consequent,
            alternate,
        } => {
            has_opaque(condition)
                || consequent.iter().any(program_statement_has_opaque)
                || alternate.iter().any(program_statement_has_opaque)
        }
        m::ProgramStatement::ForOf { source, body, .. } => {
            has_opaque(source) || body.iter().any(program_statement_has_opaque)
        }
        m::ProgramStatement::For {
            init,
            condition,
            update,
            body,
        } => {
            init.iter().any(program_statement_has_opaque)
                || condition.as_ref().is_some_and(has_opaque)
                || update.iter().any(program_statement_has_opaque)
                || body.iter().any(program_statement_has_opaque)
        }
        m::ProgramStatement::Continue | m::ProgramStatement::Break => false,
        m::ProgramStatement::Return { value } => value.as_ref().is_some_and(has_opaque),
        m::ProgramStatement::Push { target, values } => {
            has_opaque(target) || values.iter().any(has_opaque)
        }
        m::ProgramStatement::SetAdd { target, value } => has_opaque(target) || has_opaque(value),
        m::ProgramStatement::MapSet { target, key, value } => {
            has_opaque(target) || has_opaque(key) || has_opaque(value)
        }
    }
}

pub(crate) fn has_opaque(expr: &m::Expr) -> bool {
    if is_opaque(expr) {
        return true;
    }
    match expr {
        m::Expr::Function { body, .. } => has_opaque(body),
        m::Expr::Program { statements } => statements.iter().any(program_statement_has_opaque),
        m::Expr::Call { callee, arguments } => {
            has_opaque(callee) || arguments.iter().any(has_opaque)
        }
        m::Expr::Builtin { arguments, .. } => arguments.iter().any(has_opaque),
        m::Expr::Array { items } => items.iter().any(has_opaque),
        m::Expr::Object { properties } => properties.values().any(has_opaque),
        m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
            has_opaque(object) || has_opaque(key)
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => has_opaque(condition) || has_opaque(consequent) || has_opaque(alternate),
        m::Expr::Unary { value, .. } => has_opaque(value),
        m::Expr::Binary { left, right, .. } => has_opaque(left) || has_opaque(right),
        _ => false,
    }
}

/// True when every opaque leaf is behind a lazy boundary (a conditional arm or a function
/// body). Expansion evaluates those boundaries lazily, so an untaken opaque branch stays
/// irrelevant while a taken one still resolves to unknown rather than a guessed value.
pub(crate) fn opaque_only_in_lazy_arms(expr: &m::Expr) -> bool {
    fn visit(expr: &m::Expr, lazy: bool) -> bool {
        if is_opaque(expr) {
            return lazy;
        }
        match expr {
            m::Expr::Function { body, .. } => visit(body, true),
            m::Expr::Program { statements } => statements.iter().all(|statement| match statement {
                m::ProgramStatement::Declare { value, .. } => {
                    value.as_ref().is_none_or(|value| visit(value, lazy))
                }
                m::ProgramStatement::Assign { value, .. }
                | m::ProgramStatement::Evaluate { expression: value } => visit(value, lazy),
                m::ProgramStatement::If {
                    condition,
                    consequent,
                    alternate,
                } => {
                    visit(condition, lazy)
                        && consequent.iter().all(|statement| {
                            visit(
                                &m::Expr::Program {
                                    statements: vec![statement.clone()],
                                },
                                true,
                            )
                        })
                        && alternate.iter().all(|statement| {
                            visit(
                                &m::Expr::Program {
                                    statements: vec![statement.clone()],
                                },
                                true,
                            )
                        })
                }
                m::ProgramStatement::ForOf { source, body, .. } => {
                    visit(source, lazy)
                        && body.iter().all(|statement| {
                            visit(
                                &m::Expr::Program {
                                    statements: vec![statement.clone()],
                                },
                                lazy,
                            )
                        })
                }
                m::ProgramStatement::For {
                    init,
                    condition,
                    update,
                    body,
                } => {
                    init.iter()
                        .chain(update.iter())
                        .chain(body.iter())
                        .all(|statement| {
                            visit(
                                &m::Expr::Program {
                                    statements: vec![statement.clone()],
                                },
                                lazy,
                            )
                        })
                        && condition
                            .as_ref()
                            .is_none_or(|condition| visit(condition, lazy))
                }
                m::ProgramStatement::Continue | m::ProgramStatement::Break => true,
                m::ProgramStatement::Return { value } => {
                    value.as_ref().is_none_or(|value| visit(value, lazy))
                }
                m::ProgramStatement::Push { target, values } => {
                    visit(target, lazy) && values.iter().all(|value| visit(value, lazy))
                }
                m::ProgramStatement::SetAdd { target, value } => {
                    visit(target, lazy) && visit(value, lazy)
                }
                m::ProgramStatement::MapSet { target, key, value } => {
                    visit(target, lazy) && visit(key, lazy) && visit(value, lazy)
                }
            }),
            m::Expr::Call { callee, arguments } => {
                visit(callee, lazy) && arguments.iter().all(|argument| visit(argument, lazy))
            }
            m::Expr::Builtin { arguments, .. } => {
                arguments.iter().all(|argument| visit(argument, lazy))
            }
            m::Expr::Array { items } => items.iter().all(|item| visit(item, lazy)),
            m::Expr::Object { properties } => properties.values().all(|value| visit(value, lazy)),
            m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
                visit(object, lazy) && visit(key, lazy)
            }
            m::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => visit(condition, lazy) && visit(consequent, true) && visit(alternate, true),
            m::Expr::Unary { value, .. } => visit(value, lazy),
            m::Expr::Binary { left, right, .. } => visit(left, lazy) && visit(right, lazy),
            _ => true,
        }
    }
    visit(expr, false)
}

fn opaque_allowed_in_lazy_arm(expr: &m::Expr) -> bool {
    if is_opaque(expr) {
        return true;
    }
    match expr {
        m::Expr::Function { body, .. } => opaque_allowed_in_lazy_arm(body),
        m::Expr::Program { .. } => true,
        m::Expr::Call { callee, arguments } => {
            opaque_allowed_in_lazy_arm(callee) && arguments.iter().all(opaque_allowed_in_lazy_arm)
        }
        m::Expr::Builtin { arguments, .. } => arguments.iter().all(opaque_allowed_in_lazy_arm),
        m::Expr::Array { items } => items.iter().all(opaque_allowed_in_lazy_arm),
        m::Expr::Object { properties } => properties.values().all(opaque_allowed_in_lazy_arm),
        m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
            opaque_allowed_in_lazy_arm(object) && opaque_allowed_in_lazy_arm(key)
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            opaque_allowed_in_lazy_arm(condition)
                && opaque_allowed_in_lazy_arm(consequent)
                && opaque_allowed_in_lazy_arm(alternate)
        }
        m::Expr::Unary { value, .. } => opaque_allowed_in_lazy_arm(value),
        m::Expr::Binary { left, right, .. } => {
            opaque_allowed_in_lazy_arm(left) && opaque_allowed_in_lazy_arm(right)
        }
        _ => true,
    }
}

pub(super) fn opaque_allowed_as_recursion(expr: &m::Expr, active: &BTreeSet<String>) -> bool {
    if let m::Expr::Opaque { text, .. } = expr {
        let text = text.trim();
        return active.iter().any(|name| {
            text == name
                || text
                    .strip_prefix(name)
                    .is_some_and(|rest| rest.trim_start().starts_with('('))
        });
    }
    match expr {
        m::Expr::Function { body, .. } => opaque_allowed_as_recursion(body, active),
        m::Expr::Program { .. } => true,
        m::Expr::Call { callee, arguments } => {
            opaque_allowed_as_recursion(callee, active)
                && arguments
                    .iter()
                    .all(|a| opaque_allowed_as_recursion(a, active))
        }
        m::Expr::Builtin { arguments, .. } => arguments
            .iter()
            .all(|a| opaque_allowed_as_recursion(a, active)),
        m::Expr::Array { items } => items.iter().all(|a| opaque_allowed_as_recursion(a, active)),
        m::Expr::Object { properties } => properties
            .values()
            .all(|a| opaque_allowed_as_recursion(a, active)),
        m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
            opaque_allowed_as_recursion(object, active) && opaque_allowed_as_recursion(key, active)
        }
        m::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            opaque_allowed_as_recursion(condition, active)
                && opaque_allowed_in_lazy_arm(consequent)
                && opaque_allowed_in_lazy_arm(alternate)
        }
        m::Expr::Unary { value, .. } => opaque_allowed_as_recursion(value, active),
        m::Expr::Binary { left, right, .. } => {
            opaque_allowed_as_recursion(left, active) && opaque_allowed_as_recursion(right, active)
        }
        _ => true,
    }
}
