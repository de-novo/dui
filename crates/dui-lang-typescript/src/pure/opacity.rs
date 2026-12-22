//! Owns whether an expression contains parts the compiler could not prove.

use dui_core::source_model as m;
use std::collections::BTreeSet;

pub(super) fn is_opaque(expr: &m::Expr) -> bool {
    matches!(expr, m::Expr::Opaque { .. })
}

/// Checks every opaque leaf. `accepts` is told whether the leaf is behind a lazy boundary: a
/// conditional arm or a function body.
struct LeafCheck {
    accepts: fn(lazy: bool) -> bool,
}

impl LeafCheck {
    fn expr(&self, expr: &m::Expr, lazy: bool) -> bool {
        let every =
            |mut items: std::slice::Iter<'_, m::Expr>| items.all(|item| self.expr(item, lazy));
        match expr {
            m::Expr::Opaque { .. } => (self.accepts)(lazy),
            m::Expr::Function { body, .. } => self.expr(body, true),
            m::Expr::Program { statements } => self.statements(statements, lazy),
            m::Expr::Call { callee, arguments } => {
                self.expr(callee, lazy) && every(arguments.iter())
            }
            m::Expr::Builtin { arguments, .. } => every(arguments.iter()),
            m::Expr::Array { items } => every(items.iter()),
            m::Expr::Object { properties } => {
                properties.values().all(|value| self.expr(value, lazy))
            }
            m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
                self.expr(object, lazy) && self.expr(key, lazy)
            }
            m::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                self.expr(condition, lazy)
                    && self.expr(consequent, true)
                    && self.expr(alternate, true)
            }
            m::Expr::Unary { value, .. } => self.expr(value, lazy),
            m::Expr::Binary { left, right, .. } => self.expr(left, lazy) && self.expr(right, lazy),
            _ => true,
        }
    }

    fn statements(&self, statements: &[m::ProgramStatement], lazy: bool) -> bool {
        statements
            .iter()
            .all(|statement| self.statement(statement, lazy))
    }

    fn statement(&self, statement: &m::ProgramStatement, lazy: bool) -> bool {
        let optional =
            |value: &Option<m::Expr>| value.as_ref().is_none_or(|value| self.expr(value, lazy));
        match statement {
            m::ProgramStatement::Declare { value, .. } | m::ProgramStatement::Return { value } => {
                optional(value)
            }
            m::ProgramStatement::Assign { value, .. }
            | m::ProgramStatement::Evaluate { expression: value } => self.expr(value, lazy),
            m::ProgramStatement::If {
                condition,
                consequent,
                alternate,
            } => {
                self.expr(condition, lazy)
                    && self.statements(consequent, true)
                    && self.statements(alternate, true)
            }
            m::ProgramStatement::ForOf { source, body, .. } => {
                self.expr(source, lazy) && self.statements(body, lazy)
            }
            m::ProgramStatement::For {
                init,
                condition,
                update,
                body,
            } => {
                self.statements(init, lazy)
                    && self.statements(update, lazy)
                    && self.statements(body, lazy)
                    && optional(condition)
            }
            m::ProgramStatement::Continue | m::ProgramStatement::Break => true,
            m::ProgramStatement::Push { target, values } => {
                self.expr(target, lazy) && values.iter().all(|value| self.expr(value, lazy))
            }
            m::ProgramStatement::SetAdd { target, value } => {
                self.expr(target, lazy) && self.expr(value, lazy)
            }
            m::ProgramStatement::MapSet { target, key, value } => {
                self.expr(target, lazy) && self.expr(key, lazy) && self.expr(value, lazy)
            }
        }
    }
}

pub(crate) fn has_opaque(expr: &m::Expr) -> bool {
    !LeafCheck { accepts: |_| false }.expr(expr, false)
}

/// True when every opaque leaf is behind a lazy boundary (a conditional arm or a function
/// body). Expansion evaluates those boundaries lazily, so an untaken opaque branch stays
/// irrelevant while a taken one still resolves to unknown rather than a guessed value.
pub(crate) fn opaque_only_in_lazy_arms(expr: &m::Expr) -> bool {
    LeafCheck {
        accepts: |lazy| lazy,
    }
    .expr(expr, false)
}

/// True when every opaque leaf that is evaluated eagerly names a function being compiled, so
/// it stands for the recursion that stopped at the unroll limit. Programs are not inspected:
/// `program_body` accepts none with opaque parts.
pub(super) fn opaque_allowed_as_recursion(expr: &m::Expr, active: &BTreeSet<String>) -> bool {
    let allowed = |expr: &m::Expr| opaque_allowed_as_recursion(expr, active);
    match expr {
        m::Expr::Opaque { text, .. } => {
            let text = text.trim();
            active.iter().any(|name| {
                text.strip_prefix(name.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.trim_start().starts_with('('))
            })
        }
        m::Expr::Function { body, .. } => allowed(body),
        m::Expr::Call { callee, arguments } => allowed(callee) && arguments.iter().all(allowed),
        m::Expr::Builtin { arguments, .. } => arguments.iter().all(allowed),
        m::Expr::Array { items } => items.iter().all(allowed),
        m::Expr::Object { properties } => properties.values().all(allowed),
        m::Expr::Index { object, key } | m::Expr::OptionalIndex { object, key } => {
            allowed(object) && allowed(key)
        }
        m::Expr::Conditional { condition, .. } => allowed(condition),
        m::Expr::Unary { value, .. } => allowed(value),
        m::Expr::Binary { left, right, .. } => allowed(left) && allowed(right),
        _ => true,
    }
}
