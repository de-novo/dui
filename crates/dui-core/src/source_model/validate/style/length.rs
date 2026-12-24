//! Lengths, length expressions, grid tracks and slice edges.

use crate::source_model::length::{Length, LengthExpressionNode, LengthUnit};
use crate::source_model::validate::check::Check;
use crate::source_model::value::{GridTrack, NineSliceAmount, NineSliceEdges, NineSliceKeyword};

impl<'a> Check<'a> {
    pub(in crate::source_model::validate) fn length_expression(
        &mut self,
        pointer: &str,
        expression: &LengthExpressionNode,
    ) {
        use LengthExpressionNode as Node;
        match expression {
            Node::Dimension { value, .. } | Node::Number { value } => {
                if !value.is_finite() {
                    self.error(format!("{pointer}/value"), "must be a finite number");
                }
            }
            Node::Sum { terms } => {
                if terms.is_empty() {
                    self.error(format!("{pointer}/terms"), "must list at least one term");
                }
                for (index, term) in terms.iter().enumerate() {
                    self.length_expression(&format!("{pointer}/terms/{index}"), term);
                }
            }
            Node::Negate { value } | Node::Invert { value } => {
                self.length_expression(&format!("{pointer}/value"), value);
            }
            Node::Product { factors } => {
                if factors.is_empty() {
                    self.error(
                        format!("{pointer}/factors"),
                        "must list at least one factor",
                    );
                }
                for (index, factor) in factors.iter().enumerate() {
                    self.length_expression(&format!("{pointer}/factors/{index}"), factor);
                }
            }
            Node::Min { values } | Node::Max { values } => {
                if values.is_empty() {
                    self.error(format!("{pointer}/values"), "must list at least one value");
                }
                for (index, value) in values.iter().enumerate() {
                    self.length_expression(&format!("{pointer}/values/{index}"), value);
                }
            }
            Node::Clamp {
                min,
                preferred,
                max,
            } => {
                self.length_expression(&format!("{pointer}/min"), min);
                self.length_expression(&format!("{pointer}/preferred"), preferred);
                self.length_expression(&format!("{pointer}/max"), max);
            }
            Node::Round { value, step, .. } => {
                self.length_expression(&format!("{pointer}/value"), value);
                self.length_expression(&format!("{pointer}/step"), step);
            }
            Node::Anchor {
                size,
                name,
                side,
                fallback,
            } => {
                if name.as_ref().is_some_and(|name| !name.starts_with("--")) {
                    self.error(format!("{pointer}/name"), "must be a dashed identifier");
                }
                if !crate::source_model::anchor_side_valid(*size, side) {
                    self.error(format!("{pointer}/side"), format!("unknown side {side:?}"));
                }
                if let Some(fallback) = fallback {
                    self.length_expression(&format!("{pointer}/fallback"), fallback);
                }
            }
        }
    }

    pub(in crate::source_model::validate) fn grid_track(
        &mut self,
        pointer: &str,
        track: &GridTrack,
    ) {
        match track {
            GridTrack::Length(length) => self.length_sum(pointer, length, false),
            GridTrack::Fraction(fraction) => {
                if !fraction.fr.is_finite() {
                    self.error(format!("{pointer}/fr"), "must be a finite number");
                }
            }
            GridTrack::Keyword(_) => {}
            GridTrack::MinMax(minmax) => {
                self.grid_track(&format!("{pointer}/min"), &minmax.min);
                self.grid_track(&format!("{pointer}/max"), &minmax.max);
            }
        }
    }

    /// The four amounts of a nine-slice cut, width or outset (CSS Backgrounds 3 §5.2-§5.4):
    /// no amount is negative, a slice length is a percentage, and only a width may be `auto`.
    pub(super) fn nine_slice_edges(
        &mut self,
        pointer: &str,
        edges: &NineSliceEdges,
        percent: bool,
        auto: bool,
        slice: bool,
    ) {
        for (side, amount) in ["top", "right", "bottom", "left"].iter().zip(edges.iter()) {
            let at = format!("{pointer}/{side}");
            match amount {
                NineSliceAmount::Number(value) => {
                    if !value.is_finite() || *value < 0.0 {
                        self.error(at, "must be a finite nonnegative number");
                    }
                }
                NineSliceAmount::Length(length) => {
                    self.length_sum(&at, length, true);
                    let is_percent = |term: &Length| term.unit == LengthUnit::Percent;
                    if slice && !length.terms().iter().all(is_percent) {
                        self.error(at, "a slice length must be a percentage");
                    } else if !percent && length.terms().iter().any(is_percent) {
                        self.error(at, "must not be a percentage");
                    }
                }
                NineSliceAmount::Keyword(NineSliceKeyword::Auto) => {
                    if !auto {
                        self.error(at, "only a width may be auto");
                    }
                }
            }
        }
    }
}
