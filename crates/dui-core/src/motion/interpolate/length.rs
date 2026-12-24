//! Blending lengths, also of different units.

use crate::source_model::{Length, LengthExpressionNode as Node, LengthSum, StyleValue};

pub fn mix(a: f64, b: f64, p: f64) -> f64 {
    a + (b - a) * p
}

/// Two lengths of one unit, where zero has every unit. `None` needs a calculation.
pub(super) fn blend(a: &Length, b: &Length, p: f64) -> Option<Length> {
    let unit = if a.unit == b.unit || a.value == 0.0 {
        b.unit
    } else if b.value == 0.0 {
        a.unit
    } else {
        return None;
    };
    Some(Length {
        value: mix(a.value, b.value, p),
        unit,
    })
}

/// Two lengths of any units.
pub(super) fn sum(a: &LengthSum, b: &LengthSum, p: f64) -> LengthSum {
    if let Some(length) = (a.single().zip(b.single())).and_then(|(a, b)| blend(a, b, p)) {
        return length.into();
    }
    let part = |length: &LengthSum, weight: f64| length.clone().map(|value| value * weight);
    part(a, 1.0 - p).plus(&part(b, p))
}

/// [`sum`] of lengths that are never below zero. A sum of several units is cut off by its
/// reader, who knows its size.
pub(super) fn sum_from_zero(a: &LengthSum, b: &LengthSum, p: f64) -> LengthSum {
    match sum(a, b, p) {
        LengthSum::Length(length) => LengthSum::Length(Length {
            value: length.value.max(0.0),
            ..length
        }),
        sum @ LengthSum::Sum(_) => sum,
    }
}

pub(super) fn optional(a: &Option<LengthSum>, b: &Option<LengthSum>, p: f64) -> Option<LengthSum> {
    let zero = LengthSum::px(0.0);
    (a.is_some() || b.is_some())
        .then(|| sum(a.as_ref().unwrap_or(&zero), b.as_ref().unwrap_or(&zero), p))
}

fn leaf(length: &Length) -> Node {
    Node::Dimension {
        value: length.value,
        unit: length.unit,
    }
}

/// `(1 - p)·a + p·b` as a calculation that layout resolves.
fn weighted(a: Node, b: Node, p: f64) -> Node {
    let term = |node: Node, weight: f64| match node {
        Node::Dimension { value, unit } => Node::Dimension {
            value: value * weight,
            unit,
        },
        node => Node::Product {
            factors: vec![Node::Number { value: weight }, node],
        },
    };
    Node::Sum {
        terms: vec![term(a, 1.0 - p), term(b, p)],
    }
}

/// A style value that is a length, as a calculation.
fn node(value: &StyleValue) -> Option<Node> {
    match value {
        StyleValue::Length { value, unit } => Some(Node::Dimension {
            value: *value,
            unit: *unit,
        }),
        StyleValue::LengthExpression { expression } => Some(expression.clone()),
        StyleValue::Clamp {
            min,
            preferred,
            max,
        } => Some(Node::Clamp {
            min: Box::new(leaf(min)),
            preferred: Box::new(leaf(preferred)),
            max: Box::new(leaf(max)),
        }),
        _ => None,
    }
}

pub(super) fn blend_nodes(a: &Node, b: &Node, p: f64) -> Node {
    if let (
        Node::Dimension { value, unit },
        Node::Dimension {
            value: to,
            unit: end,
        },
    ) = (a, b)
        && let Some(length) = blend(
            &Length {
                value: *value,
                unit: *unit,
            },
            &Length {
                value: *to,
                unit: *end,
            },
            p,
        )
    {
        return leaf(&length);
    }
    weighted(a.clone(), b.clone(), p)
}

pub(super) fn blend_values(a: &StyleValue, b: &StyleValue, p: f64) -> Option<StyleValue> {
    Some(match blend_nodes(&node(a)?, &node(b)?, p) {
        Node::Dimension { value, unit } => StyleValue::Length { value, unit },
        expression => StyleValue::LengthExpression { expression },
    })
}

/// The sum of two lengths, for `add` and `accumulate`.
pub(super) fn add_values(a: &StyleValue, b: &StyleValue) -> Option<StyleValue> {
    let (a, b) = (node(a)?, node(b)?);
    if let (
        Node::Dimension { value, unit },
        Node::Dimension {
            value: more,
            unit: other,
        },
    ) = (&a, &b)
        && (unit == other || *more == 0.0)
    {
        return Some(StyleValue::Length {
            value: value + more,
            unit: *unit,
        });
    }
    Some(StyleValue::LengthExpression {
        expression: Node::Sum { terms: vec![a, b] },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_model::LengthUnit;

    fn length(value: f64, unit: LengthUnit) -> StyleValue {
        StyleValue::Length { value, unit }
    }

    #[test]
    fn one_unit_stays_a_length_and_two_become_a_calculation() {
        let px = |value| length(value, LengthUnit::Px);
        let half = |a: &StyleValue, b: &StyleValue| blend_values(a, b, 0.25).expect("lengths");
        assert_eq!(half(&px(10.0), &px(30.0)), px(15.0));
        let percent = length(50.0, LengthUnit::Percent);
        assert_eq!(half(&px(0.0), &percent), length(12.5, LengthUnit::Percent));
        let StyleValue::LengthExpression { expression } = half(&px(10.0), &percent) else {
            panic!("a calculation");
        };
        let mut terms = Vec::new();
        expression.dimensions(&mut |value, unit| terms.push((value, unit)));
        assert_eq!(terms, [(7.5, LengthUnit::Px), (12.5, LengthUnit::Percent)]);
        assert_eq!(add_values(&px(1.0), &px(2.0)), Some(px(3.0)));
    }
}
