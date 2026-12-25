//! The computed `border-spacing` a child inherits.

use super::length::{LengthReference, container_unit, length_unit_compounds_on_inheritance};
use dui_core::source_model as sm;
use dui_core::source_model::calculation;
use sm::LengthExpressionNode as Node;

const TYPE_MISMATCH: &str =
    "Cannot resolve inherited border-spacing because the calculation types do not match";

/// A calculation result and the power of its length: 0 for a number, 1 for a length.
#[derive(Clone, Copy, Debug)]
struct MathValue {
    value: f64,
    length_power: i32,
}

impl MathValue {
    /// Two operands of one type combined into a third of that type.
    fn combine(self, other: Self, combine: impl Fn(f64, f64) -> f64) -> Result<Self, String> {
        if self.length_power != other.length_power {
            return Err(TYPE_MISMATCH.into());
        }
        Ok(Self {
            value: combine(self.value, other.value),
            ..self
        })
    }

    fn clamp(self, min: Self, max: Self) -> Result<Self, String> {
        if min.length_power != self.length_power || min.length_power != max.length_power {
            return Err(TYPE_MISMATCH.into());
        }
        Ok(Self {
            value: calculation::between(min.value, self.value, max.value),
            ..self
        })
    }
}

/// `None` when a term depends on something that is unknown here.
fn math_value(
    expression: &Node,
    lengths: &LengthReference,
    depth: usize,
) -> Result<Option<MathValue>, String> {
    if depth > 16 {
        return Err(
            "Cannot resolve inherited border-spacing because the calculation is too deep".into(),
        );
    }
    let operand = |node: &Node| math_value(node, lengths, depth + 1);
    let same_type = |operands: &[Node], combine: fn(f64, f64) -> f64| {
        fold(operands, operand, |total, next| {
            total.combine(next, combine)
        })
    };
    match expression {
        Node::Number { value } => Ok(Some(MathValue {
            value: *value,
            length_power: 0,
        })),
        Node::Dimension { value, unit } => {
            let px = lengths.px(&sm::Length {
                value: *value,
                unit: *unit,
            })?;
            Ok(px.map(|value| MathValue {
                value,
                length_power: 1,
            }))
        }
        Node::Sum { terms } => same_type(terms, |total, term| total + term),
        Node::Min { values } => same_type(values, calculation::least),
        Node::Max { values } => same_type(values, calculation::greatest),
        Node::Product { factors } => fold(factors, operand, |total, factor| {
            Ok(MathValue {
                value: total.value * factor.value,
                length_power: total.length_power + factor.length_power,
            })
        }),
        Node::Negate { value } => Ok(operand(value)?.map(|operand| MathValue {
            value: -operand.value,
            ..operand
        })),
        Node::Invert { value } => Ok(operand(value)?.map(|operand| MathValue {
            value: 1.0 / operand.value,
            length_power: -operand.length_power,
        })),
        Node::Clamp {
            min,
            preferred,
            max,
        } => {
            let Some(min) = operand(min)? else {
                return Ok(None);
            };
            let Some(preferred) = operand(preferred)? else {
                return Ok(None);
            };
            let Some(max) = operand(max)? else {
                return Ok(None);
            };
            preferred.clamp(min, max).map(Some)
        }
        Node::Round {
            strategy,
            value,
            step,
        } => {
            let (Some(value), Some(step)) = (operand(value)?, operand(step)?) else {
                return Ok(None);
            };
            value
                .combine(step, |value, step| strategy.round(value, step))
                .map(Some)
        }
        Node::Anchor { .. } => {
            Err("Cannot resolve inherited border-spacing from an anchor box".into())
        }
    }
}

fn fold(
    operands: &[Node],
    value: impl Fn(&Node) -> Result<Option<MathValue>, String>,
    combine: impl Fn(MathValue, MathValue) -> Result<MathValue, String>,
) -> Result<Option<MathValue>, String> {
    let mut total = None;
    for operand in operands {
        let Some(next) = value(operand)? else {
            return Ok(None);
        };
        total = Some(match total {
            Some(total) => combine(total, next)?,
            None => next,
        });
    }
    Ok(total)
}

fn spacing_px(expression: &Node, lengths: &LengthReference) -> Result<Option<f64>, String> {
    let Some(value) = math_value(expression, lengths, 0)? else {
        return Ok(None);
    };
    if value.length_power != 1 {
        return Err(
            "Cannot resolve inherited border-spacing because the calculation is not a length"
                .into(),
        );
    }
    Ok(Some(calculation::result_within(
        value.value,
        calculation::LENGTH_LIMIT,
    )))
}

/// CSS Values 4 §10.12 clamps a top-level calculation to the property's range at
/// computed-value time. Literal negatives are rejected during parsing; a finite negative
/// result here therefore clamps to zero.
fn spacing_dimension(px: f64) -> Node {
    Node::Dimension {
        value: px.max(0.0),
        unit: sm::LengthUnit::Px,
    }
}

fn counts_from_the_element(expression: &Node) -> bool {
    let mut local = false;
    expression.dimensions(&mut |_, unit| {
        local |= length_unit_compounds_on_inheritance(unit) || container_unit(unit);
    });
    local
}

pub(super) fn compute_border_spacing_inherited(
    horizontal: &Node,
    vertical: &Node,
    lengths: &LengthReference,
) -> Result<sm::StyleValue, String> {
    let (horizontal_px, vertical_px) = (
        spacing_px(horizontal, lengths)?,
        spacing_px(vertical, lengths)?,
    );
    if let (Some(x), Some(y)) = (horizontal_px, vertical_px) {
        if !(x as f32).is_finite() || !(y as f32).is_finite() {
            return Err(
                "Cannot resolve inherited border-spacing because a length is non-finite".into(),
            );
        }
        return Ok(sm::StyleValue::BorderSpacing {
            horizontal: spacing_dimension(x),
            vertical: spacing_dimension(y),
        });
    }
    if counts_from_the_element(horizontal) || counts_from_the_element(vertical) {
        return Err(
            "Cannot resolve inherited border-spacing because it depends on element font metrics or container units"
                .into(),
        );
    }
    // Root, viewport and platform-scale units are identical on a descendant, so an
    // unresolved environment does not change the inherited meaning of the calculation.
    Ok(sm::StyleValue::BorderSpacing {
        horizontal: horizontal.clone(),
        vertical: vertical.clone(),
    })
}
