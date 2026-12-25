//! Length calculations that need the size of a box: `min(50%, 4px)` and the like
//! (CSS Values 4 §10). What needs no such size is a plain length from the start.

use crate::{LengthValue, RValue, RenderEnv, length_px};
use dui_core::source_model::{LengthExpressionNode as Node, LengthUnit};
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

/// A calculation whose lengths are pixels, but for the percentages.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Calculation {
    expression: Arc<Node>,
    /// What one of its pixels is worth where it is painted.
    scale: f32,
}

impl Calculation {
    /// The result in painted pixels where a percentage is a part of `base` painted pixels.
    pub(crate) fn against(&self, base: f32) -> Option<f32> {
        if self.scale <= 0.0 {
            return Some(0.0);
        }
        let base = f64::from(base / self.scale);
        dui_layout::px_expression(&self.expression, Some(base)).map(|px| px as f32 * self.scale)
    }

    pub(crate) fn scale(&mut self, factor: f32) {
        self.scale *= factor;
    }
}

/// The value of a `lengthExpression` or a `clamp`: a length, or the calculation when it
/// counts from the size of the box. `None` when a unit is unknown or the types do not match.
pub(crate) fn read(value: &Value, env: &RenderEnv, font_size: f32) -> Option<RValue> {
    let mut expression = match value.get("expression") {
        Some(expression) => Node::deserialize(expression).ok()?,
        None => {
            let limit = |name| dimension(value.get(name)?).map(Box::new);
            Node::Clamp {
                min: limit("min")?,
                preferred: limit("preferred")?,
                max: limit("max")?,
            }
        }
    };
    to_pixels(&mut expression, env, font_size)?;
    if let Some(px) = dui_layout::px_expression(&expression, None) {
        return Some(RValue::Length(LengthValue::Px(px as f32)));
    }
    // It has to give a length against a box at all.
    dui_layout::px_expression(&expression, Some(1.0))?;
    Some(RValue::Calculation(Calculation {
        expression: Arc::new(expression),
        scale: 1.0,
    }))
}

fn dimension(length: &Value) -> Option<Node> {
    Some(Node::Dimension {
        value: length.get("value")?.as_f64()?,
        unit: LengthUnit::deserialize(length.get("unit")?).ok()?,
    })
}

/// Turns every length but the percentages into pixels.
fn to_pixels(node: &mut Node, env: &RenderEnv, font_size: f32) -> Option<()> {
    match node {
        Node::Dimension { value, unit } => {
            if !matches!(unit, LengthUnit::Percent) {
                let length = serde_json::json!({"value": *value, "unit": *unit});
                let LengthValue::Px(px) = length_px(&length, env, font_size, 0.0)? else {
                    return None;
                };
                (*value, *unit) = (f64::from(px), LengthUnit::Px);
            }
            Some(())
        }
        Node::Number { .. } => Some(()),
        Node::Sum { terms: nodes }
        | Node::Product { factors: nodes }
        | Node::Min { values: nodes }
        | Node::Max { values: nodes } => nodes
            .iter_mut()
            .try_for_each(|node| to_pixels(node, env, font_size)),
        Node::Negate { value } | Node::Invert { value } => to_pixels(value, env, font_size),
        Node::Clamp {
            min,
            preferred,
            max,
        } => [min, preferred, max]
            .into_iter()
            .try_for_each(|node| to_pixels(node, env, font_size)),
        Node::Round { value, step, .. } => {
            to_pixels(value, env, font_size)?;
            to_pixels(step, env, font_size)
        }
        Node::Anchor { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::env;
    use serde_json::json;

    fn against(value: &Value, base: f32) -> Option<f32> {
        match read(value, &env(), 10.0)? {
            RValue::Calculation(calculation) => calculation.against(base),
            _ => None,
        }
    }

    #[test]
    fn a_calculation_counts_its_percentages_from_the_box() {
        let part = json!({"kind": "dimension", "value": 50, "unit": "percent"});
        let four = json!({"kind": "dimension", "value": 4, "unit": "dp"});
        let of = |expression: Value| json!({"kind": "lengthExpression", "expression": expression});
        let least = of(json!({"kind": "min", "values": [part, four]}));
        assert_eq!(against(&least, 100.0), Some(4.0));
        assert_eq!(against(&least, 6.0), Some(3.0));
        let sum = of(json!({"kind": "sum", "terms": [part, four]}));
        assert_eq!(against(&sum, 100.0), Some(54.0));
        let clamp = json!({"kind": "clamp",
            "min": {"value": 1, "unit": "em"},
            "preferred": {"value": 20, "unit": "percent"},
            "max": {"value": 30, "unit": "px"}});
        assert_eq!(against(&clamp, 20.0), Some(10.0));
        assert_eq!(against(&clamp, 100.0), Some(20.0));
        assert_eq!(against(&clamp, 900.0), Some(30.0));
    }

    #[test]
    fn a_calculation_without_a_percentage_is_a_length() {
        let sum = json!({"kind": "lengthExpression", "expression": {"kind": "sum", "terms": [
            {"kind": "dimension", "value": 2, "unit": "em"},
            {"kind": "dimension", "value": 4, "unit": "px"}]}});
        assert_eq!(
            read(&sum, &env(), 10.0),
            Some(RValue::Length(LengthValue::Px(24.0)))
        );
        let area = json!({"kind": "lengthExpression", "expression": {"kind": "product", "factors": [
            {"kind": "dimension", "value": 2, "unit": "px"},
            {"kind": "dimension", "value": 4, "unit": "percent"}]}});
        assert_eq!(read(&area, &env(), 10.0), None);
    }

    #[test]
    fn an_endless_radius_is_limited_by_the_box() {
        let zero = json!({"kind": "number", "value": 0});
        let endless = json!({"kind": "product", "factors": [
            {"kind": "invert", "value": zero},
            {"kind": "dimension", "value": 1, "unit": "px"}]});
        let of = |expression: Value| json!({"kind": "lengthExpression", "expression": expression});
        let limit = dui_core::source_model::calculation::LENGTH_LIMIT as f32;
        assert_eq!(
            read(&of(endless.clone()), &env(), 10.0),
            Some(RValue::Length(LengthValue::Px(limit)))
        );
        let half = json!({"kind": "dimension", "value": 50, "unit": "percent"});
        let least = of(json!({"kind": "min", "values": [endless, half]}));
        assert_eq!(against(&least, 60.0), Some(30.0));
    }

    #[test]
    fn a_painted_calculation_keeps_its_share_of_the_box() {
        let least = json!({"kind": "lengthExpression", "expression": {"kind": "min", "values": [
            {"kind": "dimension", "value": 50, "unit": "percent"},
            {"kind": "dimension", "value": 4, "unit": "px"}]}});
        let Some(RValue::Calculation(mut calculation)) = read(&least, &env(), 10.0) else {
            panic!("a calculation");
        };
        calculation.scale(2.0);
        assert_eq!(calculation.against(200.0), Some(8.0));
        assert_eq!(calculation.against(12.0), Some(6.0));
    }
}
