//! Owns short constructors for the model expressions the compiler produces.

use dui_core::source_model as m;

pub(super) fn literal(value: impl Into<serde_json::Value>) -> m::Expr {
    m::Expr::Literal {
        value: value.into(),
    }
}

pub(super) fn null() -> m::Expr {
    literal(serde_json::Value::Null)
}

pub(super) fn binding(name: &str) -> m::Expr {
    m::Expr::Binding {
        name: name.into(),
        path: vec![],
    }
}

pub(super) fn builtin(name: &str, arguments: Vec<m::Expr>) -> m::Expr {
    m::Expr::Builtin {
        name: name.into(),
        arguments,
    }
}

pub(super) fn binary(operator: &str, left: m::Expr, right: m::Expr) -> m::Expr {
    m::Expr::Binary {
        operator: operator.into(),
        left: Box::new(left),
        right: Box::new(right),
    }
}

pub(super) fn conditional(condition: m::Expr, consequent: m::Expr, alternate: m::Expr) -> m::Expr {
    m::Expr::Conditional {
        condition: Box::new(condition),
        consequent: Box::new(consequent),
        alternate: Box::new(alternate),
    }
}

/// `value === null || value === undefined`
pub(super) fn is_nullish(value: m::Expr) -> m::Expr {
    binary(
        "||",
        binary("===", value.clone(), null()),
        binary("===", value, m::Expr::Undefined),
    )
}

pub(super) fn index(object: m::Expr, key: m::Expr, optional: bool) -> m::Expr {
    let (object, key) = (Box::new(object), Box::new(key));
    if optional {
        m::Expr::OptionalIndex { object, key }
    } else {
        m::Expr::Index { object, key }
    }
}

/// `body` evaluated while `name` holds `value`.
pub(super) fn bound(name: &str, value: m::Expr, body: m::Expr) -> m::Expr {
    m::Expr::Call {
        callee: Box::new(m::Expr::Function {
            parameters: vec![m::BindingPattern::Identifier { name: name.into() }],
            body: Box::new(body),
        }),
        arguments: vec![value],
    }
}
