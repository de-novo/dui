//! Owns ECMAScript's operators on known values.

use super::value::{V, js_string_value, loose_equal, numeric, strict_equal, truthiness};

pub(super) fn unary<'a>(operator: &str, value: &V<'a>) -> V<'a> {
    match operator {
        "!" => truthiness(value)
            .map(|truth| V::Bool(!truth))
            .unwrap_or_else(|| V::unknown("unproven ! operand")),
        "-" => numeric(value)
            .map(|number| V::Number(-number))
            .unwrap_or_else(|| V::unknown("unproven unary - operand")),
        "+" => numeric(value)
            .map(V::Number)
            .unwrap_or_else(|| V::unknown("unproven unary + operand")),
        "typeof" => V::String(value.type_name().into()),
        "void" => V::Undefined,
        _ => V::unknown(format!("unsupported unary operator {operator}")),
    }
}

/// Applies a binary operator that evaluates both operands.
pub(super) fn binary<'a>(operator: &str, left: &V<'a>, right: &V<'a>) -> V<'a> {
    if left.is_unknown() || right.is_unknown() {
        return V::unknown(format!("unproven operand in {operator}"));
    }
    let equality = |equal: Option<bool>, unproven: &str| match equal {
        Some(equal) => V::Bool(equal != operator.starts_with('!')),
        None => V::unknown(unproven),
    };
    match operator {
        "+" => sum(left, right).unwrap_or_else(|failure| {
            V::unknown(match failure {
                SumFailure::UnprovenText => "unproven string concatenation",
                SumFailure::UnsupportedOperands => "unsupported + operands",
            })
        }),
        "-" | "*" | "/" | "%" => arithmetic(operator, left, right)
            .unwrap_or_else(|| V::unknown("unsupported numeric operands")),
        "===" | "!==" => equality(strict_equal(left, right), "unproven strict equality"),
        "==" | "!=" => equality(loose_equal(left, right), "unproven equality"),
        "<" | "<=" | ">" | ">=" => {
            let ordering = match (left, right) {
                (V::Number(a), V::Number(b)) => a.partial_cmp(b),
                (V::String(a), V::String(b)) => Some(a.cmp(b)),
                _ => None,
            };
            match ordering {
                Some(ordering) => V::Bool(match operator {
                    "<" => ordering.is_lt(),
                    "<=" => ordering.is_le(),
                    ">" => ordering.is_gt(),
                    _ => ordering.is_ge(),
                }),
                None => V::unknown("unsupported comparison operands"),
            }
        }
        "in" => match (left, right) {
            (V::String(key), V::Object(fields)) => V::Bool(fields.borrow().contains_key(key)),
            _ => V::unknown("unsupported `in` operands"),
        },
        "instanceof" => V::unknown("prototype-chain checks are host type evidence"),
        _ => V::unknown(format!("unsupported operator {operator}")),
    }
}

/// What a compound assignment such as `||=` does to its target.
pub(super) enum Assigned<'a> {
    New(V<'a>),
    /// The operator leaves the target as it is.
    Kept(V<'a>),
}

pub(super) fn compound_assignment<'a>(
    operator: &str,
    current: V<'a>,
    right: V<'a>,
) -> Assigned<'a> {
    let writes = match operator {
        "??=" => match current {
            V::Null | V::Undefined => Some(true),
            V::Unknown(_) => {
                return Assigned::New(V::unknown("unproven nullish assignment condition"));
            }
            _ => Some(false),
        },
        "||=" => truthiness(&current).map(|truth| !truth),
        "&&=" => truthiness(&current),
        _ => return Assigned::New(compound_value(operator, &current, &right)),
    };
    match writes {
        Some(true) => Assigned::New(right),
        Some(false) => Assigned::Kept(current),
        None => Assigned::New(V::unknown("unproven logical assignment condition")),
    }
}

fn compound_value<'a>(operator: &str, current: &V<'a>, right: &V<'a>) -> V<'a> {
    match operator {
        "+=" => sum(current, right).unwrap_or_else(|failure| {
            V::unknown(match failure {
                SumFailure::UnprovenText => "unproven compound string assignment",
                SumFailure::UnsupportedOperands => "unsupported compound assignment operands",
            })
        }),
        "-=" | "*=" | "/=" | "%=" => arithmetic(operator.trim_end_matches('='), current, right)
            .unwrap_or_else(|| V::unknown("unsupported compound numeric assignment")),
        _ => V::unknown(format!("unsupported assignment operator {operator}")),
    }
}

enum SumFailure {
    UnprovenText,
    UnsupportedOperands,
}

fn sum<'a>(left: &V<'a>, right: &V<'a>) -> Result<V<'a>, SumFailure> {
    if matches!(left, V::String(_)) || matches!(right, V::String(_)) {
        match (js_string_value(left), js_string_value(right)) {
            (Some(a), Some(b)) => Ok(V::String(format!("{a}{b}"))),
            _ => Err(SumFailure::UnprovenText),
        }
    } else if let (V::Number(a), V::Number(b)) = (left, right) {
        Ok(V::Number(a + b))
    } else {
        Err(SumFailure::UnsupportedOperands)
    }
}

fn arithmetic<'a>(operator: &str, left: &V<'a>, right: &V<'a>) -> Option<V<'a>> {
    let (a, b) = (numeric(left)?, numeric(right)?);
    Some(V::Number(match operator {
        "-" => a - b,
        "*" => a * b,
        "/" => a / b,
        _ => a % b,
    }))
}
