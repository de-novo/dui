//! The type of a math expression: which units it has.

use super::MathError;
use dui_core::source_model::{LengthExpressionNode as Node, LengthUnit};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum BaseType {
    Length,
    Percent,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct NumericType {
    powers: BTreeMap<BaseType, i32>,
    percent_hint: Option<BaseType>,
}

impl NumericType {
    fn number() -> Self {
        Self {
            powers: BTreeMap::new(),
            percent_hint: None,
        }
    }

    fn length() -> Self {
        Self {
            powers: BTreeMap::from([(BaseType::Length, 1)]),
            percent_hint: None,
        }
    }

    fn percentage_in_length_context() -> Self {
        Self {
            powers: BTreeMap::from([(BaseType::Length, 1)]),
            percent_hint: Some(BaseType::Length),
        }
    }

    fn nonzero(&self) -> impl Iterator<Item = (&BaseType, &i32)> {
        self.powers.iter().filter(|(_, power)| **power != 0)
    }

    fn same_powers(left: &Self, right: &Self) -> bool {
        left.nonzero().eq(right.nonzero())
    }

    fn apply_percent_hint(&mut self, hint: BaseType) {
        self.powers.entry(hint).or_insert(0);
        if let Some(percent) = self.powers.get(&BaseType::Percent).copied() {
            *self.powers.entry(hint).or_insert(0) += percent;
            self.powers.insert(BaseType::Percent, 0);
        }
        self.percent_hint = Some(hint);
    }

    fn add(left: &Self, right: &Self) -> Option<Self> {
        let mut left = left.clone();
        let mut right = right.clone();
        if let (Some(a), Some(b)) = (left.percent_hint, right.percent_hint)
            && a != b
        {
            return None;
        }
        if let Some(hint) = left.percent_hint.filter(|_| right.percent_hint.is_none()) {
            right.apply_percent_hint(hint);
        } else if let Some(hint) = right.percent_hint.filter(|_| left.percent_hint.is_none()) {
            left.apply_percent_hint(hint);
        }
        if Self::same_powers(&left, &right) {
            let mut powers = left.powers.clone();
            for (base, power) in right.powers {
                powers.entry(base).or_insert(power);
            }
            return Some(Self {
                powers,
                percent_hint: left.percent_hint,
            });
        }
        let left_percent = left
            .powers
            .get(&BaseType::Percent)
            .is_some_and(|power| *power != 0);
        let right_percent = right
            .powers
            .get(&BaseType::Percent)
            .is_some_and(|power| *power != 0);
        let left_other = left
            .powers
            .iter()
            .any(|(base, power)| *base != BaseType::Percent && *power != 0);
        let right_other = right
            .powers
            .iter()
            .any(|(base, power)| *base != BaseType::Percent && *power != 0);
        if (left_percent || right_percent) && (left_other || right_other) {
            for hint in [BaseType::Length] {
                let mut hinted_left = left.clone();
                let mut hinted_right = right.clone();
                hinted_left.apply_percent_hint(hint);
                hinted_right.apply_percent_hint(hint);
                if Self::same_powers(&hinted_left, &hinted_right) {
                    let mut powers = hinted_left.powers.clone();
                    for (base, power) in hinted_right.powers {
                        powers.entry(base).or_insert(power);
                    }
                    return Some(Self {
                        powers,
                        percent_hint: Some(hint),
                    });
                }
            }
        }
        None
    }

    fn multiply(left: &Self, right: &Self) -> Option<Self> {
        let mut left = left.clone();
        let mut right = right.clone();
        if let (Some(a), Some(b)) = (left.percent_hint, right.percent_hint)
            && a != b
        {
            return None;
        }
        if let Some(hint) = left.percent_hint.filter(|_| right.percent_hint.is_none()) {
            right.apply_percent_hint(hint);
        } else if let Some(hint) = right.percent_hint.filter(|_| left.percent_hint.is_none()) {
            left.apply_percent_hint(hint);
        }
        let mut powers = left.powers.clone();
        for (base, power) in right.powers {
            *powers.entry(base).or_insert(0) += power;
        }
        Some(Self {
            powers,
            percent_hint: left.percent_hint,
        })
    }

    fn invert(&self) -> Self {
        Self {
            powers: self
                .powers
                .iter()
                .map(|(base, power)| (*base, -*power))
                .collect(),
            percent_hint: self.percent_hint,
        }
    }

    pub(super) fn matches_length_percentage(&self) -> bool {
        let mut entries = self.nonzero();
        let Some((base, power)) = entries.next() else {
            return false;
        };
        entries.next().is_none()
            && *power == 1
            && matches!(base, BaseType::Length | BaseType::Percent)
    }

    pub(super) fn matches_number(&self) -> bool {
        self.nonzero().next().is_none()
    }

    pub(super) fn describe(&self) -> String {
        let mut parts = self
            .nonzero()
            .map(|(base, power)| {
                let name = match base {
                    BaseType::Length => "length",
                    BaseType::Percent => "percent",
                };
                if *power == 1 {
                    name.to_owned()
                } else {
                    format!("{name}^{power}")
                }
            })
            .collect::<Vec<_>>();
        if parts.is_empty() {
            "number".to_owned()
        } else {
            if self.percent_hint.is_some() {
                parts.push("with a percentage".to_owned());
            }
            parts.join(" * ")
        }
    }
}

fn type_error_add(left: &NumericType, right: &NumericType) -> MathError {
    MathError::new(format!(
        "CSS math type mismatch: cannot add {} to {}",
        right.describe(),
        left.describe()
    ))
}

pub(super) fn expression_type(node: &Node) -> Result<NumericType, MathError> {
    match node {
        Node::Dimension { unit, .. } => Ok(if *unit == LengthUnit::Percent {
            NumericType::percentage_in_length_context()
        } else {
            NumericType::length()
        }),
        Node::Number { .. } => Ok(NumericType::number()),
        Node::Sum { terms } => {
            let mut iter = terms.iter();
            let Some(first) = iter.next() else {
                return Err(MathError::new("CSS math sum has no terms"));
            };
            let mut result = expression_type(first)?;
            for term in iter {
                let right = expression_type(term)?;
                result = NumericType::add(&result, &right)
                    .ok_or_else(|| type_error_add(&result, &right))?;
            }
            Ok(result)
        }
        Node::Negate { value } => expression_type(value),
        Node::Product { factors } => {
            let mut iter = factors.iter();
            let Some(first) = iter.next() else {
                return Err(MathError::new("CSS math product has no factors"));
            };
            let mut result = expression_type(first)?;
            for factor in iter {
                let right = expression_type(factor)?;
                result = NumericType::multiply(&result, &right).ok_or_else(|| {
                    MathError::new(format!(
                        "CSS math type mismatch: cannot multiply {} by {}",
                        result.describe(),
                        right.describe()
                    ))
                })?;
            }
            Ok(result)
        }
        Node::Invert { value } => Ok(expression_type(value)?.invert()),
        Node::Min { values } | Node::Max { values } => {
            let mut iter = values.iter();
            let Some(first) = iter.next() else {
                return Err(MathError::new("CSS math min/max has no arguments"));
            };
            let mut result = expression_type(first)?;
            for value in iter {
                let right = expression_type(value)?;
                result = NumericType::add(&result, &right)
                    .ok_or_else(|| type_error_add(&result, &right))?;
            }
            Ok(result)
        }
        Node::Clamp {
            min,
            preferred,
            max,
        } => {
            let min_type = expression_type(min)?;
            let preferred_type = expression_type(preferred)?;
            let max_type = expression_type(max)?;
            let result = NumericType::add(&min_type, &preferred_type)
                .ok_or_else(|| type_error_add(&min_type, &preferred_type))?;
            NumericType::add(&result, &max_type).ok_or_else(|| type_error_add(&result, &max_type))
        }
        Node::Round { value, step, .. } => {
            let (value, step) = (expression_type(value)?, expression_type(step)?);
            NumericType::add(&value, &step).ok_or_else(|| type_error_add(&value, &step))
        }
        // CSS Anchor Positioning 1 §3.2 and §4.1: both functions resolve to a length.
        Node::Anchor { .. } => Ok(NumericType::length()),
    }
}
