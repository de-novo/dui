//! Size features shared by container and media queries.

use crate::cascade::length::IntoLength;
use dui_core::source_model as m;

fn feature_length(raw: &str) -> Option<m::Length> {
    crate::value::length(raw).into_length()
}

/// Only absolute terms can be summed before the media environment is known.
/// In particular a point plus a pixel is definite, a point plus an em is not.
fn media_operand(raw: &str) -> Option<m::Length> {
    if !crate::math::math_function_value(raw) {
        return feature_length(raw);
    }
    let sum = crate::length_sum::length(raw)?;
    if let Some(length) = sum.single() {
        return Some(length.clone());
    }
    let value = sum.resolve(|term| {
        matches!(term.unit, m::LengthUnit::Pt | m::LengthUnit::Px)
            .then(|| crate::evaluation::media_length_px(term, 0.0))?
    })?;
    value.is_finite().then_some(m::Length {
        value,
        unit: m::LengthUnit::Px,
    })
}

/// The interval of one axis: each bound with whether it is exclusive.
#[derive(Default)]
pub(crate) struct SizeRange {
    pub(crate) min: Option<(m::Length, bool)>,
    pub(crate) max: Option<(m::Length, bool)>,
    /// A leaf named the logical `inline-size`, which needs a horizontal writing mode.
    pub(super) inline_size: bool,
}

#[derive(Clone, Copy)]
enum Comparison {
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Equal,
}

impl Comparison {
    fn parse(token: &str) -> Option<Self> {
        Some(match token {
            "<" => Self::Less,
            "<=" => Self::LessOrEqual,
            ">" => Self::Greater,
            ">=" => Self::GreaterOrEqual,
            "=" => Self::Equal,
            _ => return None,
        })
    }

    /// The same comparison with its operands exchanged.
    fn flipped(self) -> Self {
        match self {
            Self::Less => Self::Greater,
            Self::LessOrEqual => Self::GreaterOrEqual,
            Self::Greater => Self::Less,
            Self::GreaterOrEqual => Self::LessOrEqual,
            Self::Equal => Self::Equal,
        }
    }

    fn is_less(self) -> bool {
        matches!(self, Self::Less | Self::LessOrEqual)
    }

    fn is_greater(self) -> bool {
        matches!(self, Self::Greater | Self::GreaterOrEqual)
    }
}

/// Merge one bound when both use the same unit. Mixed units cannot be ordered before the
/// cascade knows the root font size and viewport, so the caller keeps the structured
/// Boolean leaves instead of inventing one tighter bound.
fn merge_bound(
    existing: &mut Option<(m::Length, bool)>,
    next: m::Length,
    exclusive: bool,
    is_tighter: impl Fn(f64, f64) -> bool,
) -> bool {
    let Some((current, current_exclusive)) = existing else {
        *existing = Some((next, exclusive));
        return true;
    };
    if current.unit != next.unit {
        return false;
    }
    if is_tighter(next.value, current.value) {
        *existing = Some((next, exclusive));
    } else if next.value == current.value {
        *current_exclusive |= exclusive;
    }
    true
}

impl SizeRange {
    pub(super) fn at_least(&mut self, length: m::Length, exclusive: bool) -> bool {
        merge_bound(&mut self.min, length, exclusive, |next, now| next > now)
    }

    pub(super) fn at_most(&mut self, length: m::Length, exclusive: bool) -> bool {
        merge_bound(&mut self.max, length, exclusive, |next, now| next < now)
    }

    fn exactly(&mut self, length: m::Length) -> bool {
        self.at_least(length.clone(), false) && self.at_most(length, false)
    }

    /// `width <comparison> length`.
    fn compare(&mut self, comparison: Comparison, length: m::Length) -> bool {
        match comparison {
            Comparison::Less => self.at_most(length, true),
            Comparison::LessOrEqual => self.at_most(length, false),
            Comparison::Greater => self.at_least(length, true),
            Comparison::GreaterOrEqual => self.at_least(length, false),
            Comparison::Equal => self.exactly(length),
        }
    }

    /// Parse one parenthesized size feature of a container query. Width and inline-size
    /// share the width measurement in a horizontal writing mode; the distinction stays
    /// recorded because the logical feature requires that proof.
    pub(super) fn from_feature(inner: &str) -> Option<Self> {
        let lower = inner.trim().to_ascii_lowercase();
        let mut out = Self::default();
        let known = if matches!(lower.as_str(), "width" | "inline-size") {
            out.inline_size = lower == "inline-size";
            let zero = m::Length {
                value: 0.0,
                unit: m::LengthUnit::Px,
            };
            out.at_least(zero, true)
        } else if let Some((name, value)) = lower.split_once(':') {
            out.named_feature(name.trim(), value.trim())?
        } else {
            out.range_feature(&lower, &["width", "inline-size"], feature_length)?
        };
        known.then_some(out)
    }

    fn named_feature(&mut self, name: &str, value: &str) -> Option<bool> {
        self.inline_size = matches!(name, "inline-size" | "min-inline-size" | "max-inline-size");
        if !self.inline_size && !matches!(name, "width" | "min-width" | "max-width") {
            return None;
        }
        let length = feature_length(value)?;
        Some(match name {
            "min-width" | "min-inline-size" => self.at_least(length, false),
            "max-width" | "max-inline-size" => self.at_most(length, false),
            _ => self.exactly(length),
        })
    }

    /// Media sizes use the same range grammar but have no logical inline-size.
    pub(crate) fn media(feature: &str, axis: &str) -> Option<Self> {
        let mut out = Self::default();
        let known = if let Some((name, value)) = feature.split_once(':') {
            let name = name.trim();
            let length = media_operand(value.trim())?;
            if name == axis {
                out.exactly(length)
            } else if name.strip_prefix("min-") == Some(axis) {
                out.at_least(length, false)
            } else if name.strip_prefix("max-") == Some(axis) {
                out.at_most(length, false)
            } else {
                return None;
            }
        } else {
            out.range_feature(feature, &[axis], media_operand)?
        };
        known.then_some(out)
    }

    /// Range syntax: `width <op> length`, `length <op> width` or a two-sided range.
    fn range_feature(
        &mut self,
        feature: &str,
        axes: &[&str],
        operand: fn(&str) -> Option<m::Length>,
    ) -> Option<bool> {
        let spaced = space_comparisons(feature);
        // A calc() expression is one operand even when its arithmetic needs spaces.
        let tokens = crate::value::css_components(&spaced)?;
        let is_feature = |token: &&str| axes.contains(token);
        self.inline_size = tokens.iter().find(|token| is_feature(token))? == &"inline-size";
        Some(match tokens.as_slice() {
            [name, comparison, length] if is_feature(name) => {
                self.compare(Comparison::parse(comparison)?, operand(length)?)
            }
            [length, comparison, name] if is_feature(name) => {
                self.compare(Comparison::parse(comparison)?.flipped(), operand(length)?)
            }
            [left, first, name, second, right] if is_feature(name) => {
                // Both comparisons must belong to the same less-than or greater-than
                // branch of the range grammar.
                let first = Comparison::parse(first)?;
                let second = Comparison::parse(second)?;
                if !(first.is_less() && second.is_less()
                    || first.is_greater() && second.is_greater())
                {
                    return None;
                }
                let (left, right) = (operand(left)?, operand(right)?);
                self.compare(first.flipped(), left) && self.compare(second, right)
            }
            _ => return None,
        })
    }
}

/// Pad comparison operators with spaces for tokenization, keeping two-character operators
/// together. Container range values are lengths, so `<=`/`>=` are the only multi-character
/// operators and signs inside numbers are unaffected.
fn space_comparisons(feature: &str) -> String {
    let mut spaced = String::with_capacity(feature.len() + 16);
    let mut chars = feature.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '<' | '>' | '=') {
            spaced.push(' ');
            spaced.push(c);
            if matches!(c, '<' | '>') && chars.next_if_eq(&'=').is_some() {
                spaced.push('=');
            }
            spaced.push(' ');
        } else {
            spaced.push(c);
        }
    }
    spaced
}
