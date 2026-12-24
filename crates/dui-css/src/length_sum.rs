//! Lengths that may add several units, such as `calc(50% + 10px)`.

use dui_core::source_model::{self as m, LengthSum, LengthUnit, StyleValue as V};

/// A length or a calculation that only adds lengths. `None` for `min()`, `max()` and
/// `clamp()` of lengths whose sizes are unknown here, and for a calculation whose type is
/// not a length, such as `calc(0 + 4px)`.
pub(crate) fn length(raw: &str) -> Option<LengthSum> {
    let raw = raw.trim();
    if crate::math::math_function_value(raw) {
        let expression = crate::math::length_expression(raw).ok()?;
        if let Some(sum) = LengthSum::from_expression(&expression) {
            return Some(sum);
        }
    }
    let V::Length { value, unit } = crate::value::length(raw)? else {
        return None;
    };
    Some(LengthSum::Length(m::Length { value, unit }))
}

/// [`length`] where nothing can be negative: a single length below zero is no valid value.
pub(crate) fn length_from_zero(raw: &str) -> Option<LengthSum> {
    length(raw).filter(from_zero)
}

/// Whether a value takes the length when nothing can be negative. A sum may have negative
/// parts and is cut off where it is measured.
pub(crate) fn from_zero(length: &LengthSum) -> bool {
    length.single().is_none_or(|length| length.value >= 0.0)
}

pub(crate) fn has_percentage(length: &LengthSum) -> bool {
    (length.terms().iter()).any(|term| term.unit == LengthUnit::Percent)
}

/// The sum as a style value: one length, or the calculation of its terms.
pub(crate) fn style_value(length: m::LengthSum) -> m::StyleValue {
    if let Some(length) = length.single() {
        return m::StyleValue::Length {
            value: length.value,
            unit: length.unit,
        };
    }
    let leaf = |term: &m::Length| m::LengthExpressionNode::Dimension {
        value: term.value,
        unit: term.unit,
    };
    m::StyleValue::LengthExpression {
        expression: m::LengthExpressionNode::Sum {
            terms: length.terms().iter().map(leaf).collect(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_core::source_model::Length;

    #[test]
    fn calculations_that_add_lengths_are_kept() {
        let terms = |raw: &str| {
            let length = length(raw)?;
            let parts = length.terms().iter();
            Some(
                parts
                    .map(|Length { value, unit }| (*value, *unit))
                    .collect::<Vec<_>>(),
            )
        };
        use LengthUnit::{Em, Percent, Px};
        assert_eq!(terms("10px"), Some(vec![(10.0, Px)]));
        assert_eq!(
            terms("calc(50% - (2 * 5px))"),
            Some(vec![(50.0, Percent), (-10.0, Px)])
        );
        assert_eq!(
            terms("calc(1em + 100% / 4)"),
            Some(vec![(1.0, Em), (25.0, Percent)])
        );
        for raw in ["min(50%, 10px)", "auto", "calc(1px + 2)"] {
            assert_eq!(terms(raw), None, "{raw}");
        }
        assert_eq!(length_from_zero("-1px"), None);
        assert!(length("calc(50% + 1px)").is_some_and(|length| has_percentage(&length)));
    }
}
