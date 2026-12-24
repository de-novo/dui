//! A length that may have several units: `10px`, or `calc(50% + 10px)`. Only its reader knows
//! what a percentage or a font-relative unit is worth, so the units stay apart until then.

use super::length::{Length, LengthExpressionNode as Node, LengthUnit};
use serde::{Deserialize, Serialize};

/// One length, or lengths of different units that add up. A sum below what the value takes
/// counts as that limit, as the result of `calc()` does (CSS Values 4 §10.12).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LengthSum {
    Length(Length),
    /// Boxed, so that the rare sum does not make every length larger.
    Sum(Box<LengthTerms>),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LengthTerms {
    pub sum: Vec<Length>,
}

impl From<Length> for LengthSum {
    fn from(length: Length) -> Self {
        Self::Length(length)
    }
}

impl LengthSum {
    pub fn px(value: f64) -> Self {
        let unit = LengthUnit::Px;
        Self::Length(Length { value, unit })
    }

    pub fn terms(&self) -> &[Length] {
        match self {
            Self::Length(length) => std::slice::from_ref(length),
            Self::Sum(terms) => &terms.sum,
        }
    }

    pub fn terms_mut(&mut self) -> &mut [Length] {
        match self {
            Self::Length(length) => std::slice::from_mut(length),
            Self::Sum(terms) => &mut terms.sum,
        }
    }

    /// The length, when there is only one.
    pub fn single(&self) -> Option<&Length> {
        match self {
            Self::Length(length) => Some(length),
            Self::Sum(_) => None,
        }
    }

    pub fn is_zero(&self) -> bool {
        self.terms().iter().all(|term| term.value == 0.0)
    }

    /// The sum of what `measure` says each part is worth. `None` when it cannot say.
    pub fn resolve(&self, mut measure: impl FnMut(&Length) -> Option<f64>) -> Option<f64> {
        let mut sum = 0.0;
        for term in self.terms() {
            sum += measure(term)?;
        }
        Some(sum)
    }

    /// The value with every number changed the same way, as by a scale.
    pub fn map(mut self, mut change: impl FnMut(f64) -> f64) -> Self {
        for term in self.terms_mut() {
            term.value = change(term.value);
        }
        self
    }

    pub fn plus(&self, other: &Self) -> Self {
        Self::of(self.terms().iter().chain(other.terms()).cloned())
    }

    /// The parts with each unit once. A part of nothing is left out unless all are; then the
    /// first one stays for its unit.
    pub fn of(parts: impl IntoIterator<Item = Length>) -> Self {
        let mut sum: Vec<Length> = Vec::new();
        for part in parts {
            match sum.iter_mut().find(|term| term.unit == part.unit) {
                Some(term) => term.value += part.value,
                None => sum.push(part),
            }
        }
        let first = sum.first().map_or(LengthUnit::Px, |term| term.unit);
        sum.retain(|term| term.value != 0.0);
        match sum.pop() {
            None => Self::Length(Length {
                value: 0.0,
                unit: first,
            }),
            Some(only) if sum.is_empty() => Self::Length(only),
            Some(last) => {
                sum.push(last);
                Self::Sum(Box::new(LengthTerms { sum }))
            }
        }
    }

    /// The sum that a calculation is, when it only adds lengths and multiplies them with
    /// numbers. `min()`, `max()`, `clamp()`, anchors and quotients of lengths are no sums.
    pub fn from_expression(expression: &Node) -> Option<Self> {
        let mut parts = Vec::new();
        collect(expression, 1.0, &mut parts)?;
        Some(Self::of(parts))
    }
}

fn collect(node: &Node, factor: f64, parts: &mut Vec<Length>) -> Option<()> {
    match node {
        Node::Dimension { value, unit } => parts.push(Length {
            value: value * factor,
            unit: *unit,
        }),
        Node::Sum { terms } => {
            for term in terms {
                collect(term, factor, parts)?;
            }
        }
        Node::Negate { value } => collect(value, -factor, parts)?,
        Node::Product { factors } => {
            let mut factor = factor;
            let mut length = None;
            for node in factors {
                match node {
                    Node::Number { value } => factor *= value,
                    Node::Invert { value } if matches!(**value, Node::Number { .. }) => {
                        factor /= number(value)?;
                    }
                    node if length.is_none() => length = Some(node),
                    _ => return None,
                }
            }
            collect(length?, factor, parts)?;
        }
        Node::Number { .. }
        | Node::Invert { .. }
        | Node::Min { .. }
        | Node::Max { .. }
        | Node::Clamp { .. }
        | Node::Round { .. }
        | Node::Anchor { .. } => return None,
    }
    Some(())
}

fn number(node: &Node) -> Option<f64> {
    if let Node::Number { value } = node {
        return Some(*value).filter(|value| *value != 0.0);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn length(value: f64, unit: LengthUnit) -> Length {
        Length { value, unit }
    }

    #[test]
    fn units_stay_apart_and_equal_ones_add_up() {
        use LengthUnit::{Em, Percent, Px};
        let sum = LengthSum::of([
            length(50.0, Percent),
            length(4.0, Px),
            length(1.0, Em),
            length(-1.0, Em),
            length(6.0, Px),
        ]);
        assert_eq!(sum.terms(), [length(50.0, Percent), length(10.0, Px)]);
        let measure = |term: &Length| match term.unit {
            Percent => Some(term.value * 2.0),
            Px => Some(term.value),
            _ => None,
        };
        assert_eq!(sum.resolve(measure), Some(110.0));
        assert_eq!(LengthSum::of([length(1.0, Em)]).resolve(measure), None);
        assert_eq!(
            LengthSum::of([length(3.0, Em), length(-3.0, Em)]),
            LengthSum::Length(length(0.0, Em))
        );
    }

    #[test]
    fn a_single_length_is_written_as_before() {
        let one = LengthSum::px(10.0);
        let plain = json!({"value": 10, "unit": "px"});
        assert_eq!(serde_json::to_value(&one).expect("json"), plain);
        let sum = one.plus(&length(50.0, LengthUnit::Percent).into());
        let both = json!({"sum": [plain, {"value": 50, "unit": "percent"}]});
        assert_eq!(serde_json::to_value(&sum).expect("json"), both);
        assert_eq!(
            serde_json::from_value::<LengthSum>(both).expect("a sum"),
            sum
        );
    }

    #[test]
    fn a_calculation_of_sums_and_products_is_a_sum() {
        let expression = |value: serde_json::Value| {
            let node: Node = serde_json::from_value(value).expect("a calculation");
            LengthSum::from_expression(&node)
        };
        let part =
            |value: f64, unit: &str| json!({"kind": "dimension", "value": value, "unit": unit});
        let number = json!({"kind": "number", "value": 2});
        let doubled = json!({"kind": "product", "factors": [number, part(3.0, "px")]});
        let minus = json!({"kind": "negate", "value": doubled});
        let half = json!({"kind": "product", "factors": [
            part(100.0, "percent"), {"kind": "invert", "value": number},
        ]});
        assert_eq!(
            expression(json!({"kind": "sum", "terms": [half, minus]})),
            Some(LengthSum::of([
                length(50.0, LengthUnit::Percent),
                length(-6.0, LengthUnit::Px)
            ]))
        );
        assert_eq!(
            expression(json!({"kind": "max", "values": [part(1.0, "px")]})),
            None
        );
    }
}
