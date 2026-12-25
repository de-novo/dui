//! The arithmetic of a calculation: infinities and results that are not a number
//! (CSS Values 4 §10.8 and §10.9), and the limits of what leaves it (§10.12).

use super::length::{LengthExpressionNode as Node, LengthUnit};

/// The longest length, in pixels, that a calculation gives. CSS leaves the limit open; this is
/// the one that Chrome 161 computes, and layout in single precision still adds it exactly.
pub const LENGTH_LIMIT: f64 = 33_554_432.0;

/// The largest number that a calculation gives: the limit of `z-index` in Chrome 161.
pub const NUMBER_LIMIT: f64 = 2_147_483_647.0;

/// The value of a constant that a calculation can name (CSS Values 4 §10.7), in lower case.
pub fn constant(name: &str) -> Option<f64> {
    Some(match name {
        "e" => std::f64::consts::E,
        "pi" => std::f64::consts::PI,
        "infinity" => f64::INFINITY,
        "-infinity" => f64::NEG_INFINITY,
        "nan" => f64::NAN,
        _ => return None,
    })
}

/// The result of a whole calculation: what is not a number is zero, and infinity is `limit`.
pub fn result_within(value: f64, limit: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(-limit, limit)
    }
}

/// `min()` of two values. Unlike [`f64::min`], a value that is no number decides the result.
pub fn least(left: f64, right: f64) -> f64 {
    if left.is_nan() || right.is_nan() {
        f64::NAN
    } else {
        left.min(right)
    }
}

/// `max()` of two values. Unlike [`f64::max`], a value that is no number decides the result.
pub fn greatest(left: f64, right: f64) -> f64 {
    if left.is_nan() || right.is_nan() {
        f64::NAN
    } else {
        left.max(right)
    }
}

/// `clamp()`: the minimum wins where the limits are not in order.
pub fn between(min: f64, preferred: f64, max: f64) -> f64 {
    greatest(min, least(preferred, max))
}

impl Node {
    /// A number, also one that JSON cannot write: infinity is one divided by zero, and zero
    /// times infinity is no number.
    pub fn number(value: f64) -> Self {
        let infinity = || Self::Invert {
            value: Box::new(Self::Number { value: 0.0 }),
        };
        if value.is_nan() {
            Self::Product {
                factors: vec![Self::Number { value: 0.0 }, infinity()],
            }
        } else if value == f64::INFINITY {
            infinity()
        } else if value == f64::NEG_INFINITY {
            Self::Negate {
                value: Box::new(infinity()),
            }
        } else {
            Self::Number { value }
        }
    }

    /// A length or percentage, also an infinite one.
    pub fn dimension(value: f64, unit: LengthUnit) -> Self {
        if value.is_finite() {
            return Self::Dimension { value, unit };
        }
        Self::Product {
            factors: vec![Self::number(value), Self::Dimension { value: 1.0, unit }],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_stays_within_its_limit() {
        for (value, wanted) in [
            (f64::INFINITY, LENGTH_LIMIT),
            (f64::NEG_INFINITY, -LENGTH_LIMIT),
            (f64::NAN, 0.0),
            (1e300, LENGTH_LIMIT),
            (12.5, 12.5),
        ] {
            assert_eq!(result_within(value, LENGTH_LIMIT), wanted, "{value}");
        }
    }

    #[test]
    fn what_is_no_number_decides_a_comparison() {
        assert!(least(f64::NAN, 1.0).is_nan() && least(1.0, f64::NAN).is_nan());
        assert!(greatest(f64::NAN, 1.0).is_nan() && greatest(1.0, f64::NAN).is_nan());
        assert!(between(1.0, f64::NAN, 9.0).is_nan());
        assert_eq!(between(5.0, 1.0, 2.0), 5.0);
        assert_eq!(between(1.0, f64::INFINITY, 9.0), 9.0);
    }

    #[test]
    fn every_number_can_be_written() {
        for value in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 2.0] {
            let node = Node::dimension(value, LengthUnit::Px);
            let text = serde_json::to_string(&node).expect("JSON");
            assert!(!text.contains("null"), "{value} is {text}");
            assert_eq!(serde_json::from_str::<Node>(&text).expect("a node"), node);
        }
    }
}
