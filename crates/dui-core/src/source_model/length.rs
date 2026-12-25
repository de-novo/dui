//! Lengths and length expressions.

use super::number::number;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LengthUnit {
    Vw,
    Vh,
    Svw,
    Svh,
    Lvw,
    Lvh,
    Dvw,
    Dvh,
    Vmin,
    Vmax,
    Cqw,
    Cqh,
    Cqi,
    Cqb,
    Cqmin,
    Cqmax,
    Px,
    Rem,
    Em,
    Ch,
    Ex,
    Cap,
    Ic,
    Lh,
    Rlh,
    /// Root-relative font units (CSS Values 4 §6.1.2): the root element's x-height,
    /// `0` advance, cap height and `水` advance.
    Rex,
    Rch,
    Rcap,
    Ric,
    Percent,
    Pt,
    Dp,
    Sp,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Length {
    #[serde(serialize_with = "number")]
    pub value: f64,
    pub unit: LengthUnit,
}

/// One node in a typed length calculation tree (CSS Values and Units 4 §10.10).
/// Leaf dimensions keep their source unit so layout can resolve viewport,
/// font-relative, container-query and percentage bases with element-specific
/// evidence. `Number` leaves are the unitless operands required by products
/// and inversions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum LengthExpressionNode {
    Dimension {
        #[serde(serialize_with = "number")]
        value: f64,
        unit: LengthUnit,
    },
    Number {
        #[serde(serialize_with = "number")]
        value: f64,
    },
    Sum {
        terms: Vec<LengthExpressionNode>,
    },
    Negate {
        value: Box<LengthExpressionNode>,
    },
    Product {
        factors: Vec<LengthExpressionNode>,
    },
    Invert {
        value: Box<LengthExpressionNode>,
    },
    Min {
        values: Vec<LengthExpressionNode>,
    },
    Max {
        values: Vec<LengthExpressionNode>,
    },
    Clamp {
        min: Box<LengthExpressionNode>,
        preferred: Box<LengthExpressionNode>,
        max: Box<LengthExpressionNode>,
    },
    /// CSS Values 4 §10.3 `round()`: the multiple of `step` next to `value`.
    Round {
        strategy: RoundStrategy,
        value: Box<LengthExpressionNode>,
        step: Box<LengthExpressionNode>,
    },
    /// CSS Anchor Positioning 1 §3.2 `anchor()` and §4.1 `anchor-size()`: an edge position or a
    /// size of an anchor box, known only after in-flow layout.
    Anchor {
        /// `true` for `anchor-size()`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        size: bool,
        /// The anchor name; absent is the default anchor of `placementAnchor`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// For `anchor()`: `top`, `right`, `bottom`, `left`, `center`, `start`, `end`,
        /// `self-start`, `self-end`, `inside`, `outside`, or a percentage such as `50%`. For
        /// `anchor-size()`: `width`, `height`, `block`, `inline`, `self-block`, `self-inline`,
        /// or empty for the axis of the property.
        side: String,
        /// The value used when no acceptable anchor exists.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fallback: Option<Box<LengthExpressionNode>>,
    },
}

/// Which of the two multiples around a value `round()` takes (CSS Values 4 §10.3).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RoundStrategy {
    Nearest,
    Up,
    Down,
    ToZero,
}

impl RoundStrategy {
    /// How far a quotient may be from a whole number and still count as it: a percentage of a
    /// box is not exact in floating point, and rounding must not lose a whole step to that.
    const EXACT: f64 = 1e-4;

    /// The multiple of `step` that stands for `value`. No number when `step` is zero.
    pub fn round(self, value: f64, step: f64) -> f64 {
        let step = step.abs();
        if step.is_infinite() && value.is_finite() {
            // §10.3.1: the only multiples are zero and the infinities.
            return match self {
                Self::Up if value > 0.0 => f64::INFINITY,
                Self::Down if value < 0.0 => f64::NEG_INFINITY,
                Self::Nearest | Self::ToZero | Self::Up | Self::Down => 0.0,
            };
        }
        let quotient = value / step;
        let near = quotient.round();
        let whole = if (quotient - near).abs() <= Self::EXACT {
            near
        } else {
            match self {
                // A value in the middle goes up, whatever its sign.
                Self::Nearest => (quotient + 0.5).floor(),
                Self::Up => quotient.ceil(),
                Self::Down => quotient.floor(),
                Self::ToZero => quotient.trunc(),
            }
        };
        whole * step
    }

    /// The keyword that CSS writes.
    pub fn css(self) -> &'static str {
        match self {
            Self::Nearest => "nearest",
            Self::Up => "up",
            Self::Down => "down",
            Self::ToZero => "to-zero",
        }
    }
}

impl LengthExpressionNode {
    /// Calls `visit` with the value and unit of every dimension leaf in depth-first order.
    pub fn dimensions(&self, visit: &mut impl FnMut(f64, LengthUnit)) {
        match self {
            Self::Dimension { value, unit } => visit(*value, *unit),
            Self::Number { .. } => {}
            Self::Sum { terms } => {
                for term in terms {
                    term.dimensions(visit);
                }
            }
            Self::Negate { value } | Self::Invert { value } => value.dimensions(visit),
            Self::Product { factors } => {
                for factor in factors {
                    factor.dimensions(visit);
                }
            }
            Self::Min { values } | Self::Max { values } => {
                for value in values {
                    value.dimensions(visit);
                }
            }
            Self::Clamp {
                min,
                preferred,
                max,
            } => {
                min.dimensions(visit);
                preferred.dimensions(visit);
                max.dimensions(visit);
            }
            Self::Round { value, step, .. } => {
                value.dimensions(visit);
                step.dimensions(visit);
            }
            Self::Anchor { fallback, .. } => {
                if let Some(fallback) = fallback {
                    fallback.dimensions(visit);
                }
            }
        }
    }

    /// Visit the anchor name of each `anchor()` and `anchor-size()` the calculation reads,
    /// `None` for the default anchor. A fallback is read only when its function finds no
    /// anchor, so its anchors are not visited.
    pub fn anchor_names<'a>(&'a self, visit: &mut impl FnMut(Option<&'a str>)) {
        match self {
            Self::Anchor { name, .. } => visit(name.as_deref()),
            Self::Dimension { .. } | Self::Number { .. } => {}
            Self::Sum { terms: values }
            | Self::Product { factors: values }
            | Self::Min { values }
            | Self::Max { values } => {
                for value in values {
                    value.anchor_names(visit);
                }
            }
            Self::Negate { value } | Self::Invert { value } => value.anchor_names(visit),
            Self::Round { value, step, .. } => {
                value.anchor_names(visit);
                step.anchor_names(visit);
            }
            Self::Clamp {
                min,
                preferred,
                max,
            } => {
                min.anchor_names(visit);
                preferred.anchor_names(visit);
                max.anchor_names(visit);
            }
        }
    }

    /// Whether the calculation reads an anchor box.
    pub fn contains_anchor(&self) -> bool {
        match self {
            Self::Anchor { .. } => true,
            Self::Dimension { .. } | Self::Number { .. } => false,
            Self::Sum { terms: values }
            | Self::Product { factors: values }
            | Self::Min { values }
            | Self::Max { values } => values.iter().any(Self::contains_anchor),
            Self::Negate { value } | Self::Invert { value } => value.contains_anchor(),
            Self::Round { value, step, .. } => value.contains_anchor() || step.contains_anchor(),
            Self::Clamp {
                min,
                preferred,
                max,
            } => min.contains_anchor() || preferred.contains_anchor() || max.contains_anchor(),
        }
    }

    pub fn contains_percentage(&self) -> bool {
        let mut found = false;
        self.dimensions(&mut |_, unit| {
            found |= unit == LengthUnit::Percent;
        });
        found
    }
}

/// Whether `side` names an edge of `anchor()` (CSS Anchor Positioning 1 §3.2) or a size of
/// `anchor-size()` (§4.1).
pub fn anchor_side_valid(size: bool, side: &str) -> bool {
    if size {
        return matches!(
            side,
            "" | "width" | "height" | "block" | "inline" | "self-block" | "self-inline"
        );
    }
    matches!(
        side,
        "top"
            | "right"
            | "bottom"
            | "left"
            | "center"
            | "start"
            | "end"
            | "self-start"
            | "self-end"
            | "inside"
            | "outside"
    ) || side
        .strip_suffix('%')
        .and_then(|number| number.parse::<f64>().ok())
        .is_some_and(f64::is_finite)
}

#[cfg(test)]
mod tests {
    use super::RoundStrategy::{Down, Nearest, ToZero, Up};

    #[test]
    fn a_strategy_takes_one_of_the_multiples_around_a_value() {
        for (value, step, wanted) in [
            (38.4, 1.0, [38.0, 39.0, 38.0, 38.0]),
            (-38.4, 1.0, [-38.0, -38.0, -39.0, -38.0]),
            (25.0, 10.0, [30.0, 30.0, 20.0, 20.0]),
            (-25.0, -10.0, [-20.0, -20.0, -30.0, -20.0]),
            // A third of 300 in floating point.
            (99.999_999_999, 1.0, [100.0; 4]),
        ] {
            let found = [Nearest, Up, Down, ToZero].map(|one| one.round(value, step));
            assert_eq!(found, wanted, "{value} in steps of {step}");
        }
        assert!(Nearest.round(1.0, 0.0).is_nan());
        assert!(Nearest.round(f64::INFINITY, f64::INFINITY).is_nan());
        let endless = [Nearest, Up, Down, ToZero].map(|one| one.round(-5.0, f64::INFINITY));
        assert_eq!(endless, [0.0, 0.0, f64::NEG_INFINITY, 0.0]);
        assert_eq!(Up.round(5.0, f64::INFINITY), f64::INFINITY);
        assert_eq!(Down.round(f64::INFINITY, 5.0), f64::INFINITY);
    }
}
