//! What a box asks of the passes that adjust boxes after the solver has sized them: sizes in
//! steps ([`super::size_steps`]), quarter turns ([`super::quarter_turns`]) and the baseline of
//! a container ([`super::baseline_group`]).

use super::style_values::{keyword, number};
use crate::style::{ComputedStyle, LayoutEnvironment, value_length_px};
use dui_core::source_model as sm;

/// What of a box as high as its row stands on the baseline.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Stretch {
    Content,
    /// Nothing: the content stays at the top, and the row keeps the room for the move.
    Box,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::engine) struct BoxRules {
    /// `widthStep` and `heightStep`: the size is a multiple of these. Zero does not round.
    pub(super) steps: [f64; 2],
    /// `layoutQuarterTurns`, from 0 to 3.
    pub(super) turns: u8,
    /// `baselineChild`: the child, or the row of a grid, whose baseline the box has.
    pub(super) baseline_child: Option<usize>,
    /// `baselineChild: none`: the box has no baseline of its own.
    pub(super) no_baseline: bool,
    /// `baselineStretch`: what moves in a box that is as high as its row.
    pub(super) stretch: Option<Stretch>,
    /// `baselineGroupPosition`: the share of the free room above the children on one baseline.
    pub(super) room_above: f64,
}

impl BoxRules {
    /// The rules of a box, when it has any.
    pub(super) fn of(
        style: &ComputedStyle,
        env: LayoutEnvironment,
        font_size: f64,
    ) -> Option<Self> {
        let step = |property| {
            style
                .values
                .get(&property)
                .and_then(|value| value_length_px(value, env, font_size, 0.0))
                .filter(|step| step.is_finite() && *step > 0.0)
                .unwrap_or(0.0)
        };
        let rules = Self {
            steps: [
                step(sm::StyleProperty::WidthStep),
                step(sm::StyleProperty::HeightStep),
            ],
            turns: super::quarter_turns::of(&style.values),
            baseline_child: number(&style.values, sm::StyleProperty::BaselineChild)
                .filter(|child| *child >= 0.0)
                .map(|child| child as usize),
            no_baseline: keyword(&style.values, sm::StyleProperty::BaselineChild) == Some("none"),
            stretch: match keyword(&style.values, sm::StyleProperty::BaselineStretch) {
                Some("content") => Some(Stretch::Content),
                Some("box") => Some(Stretch::Box),
                Some(_) | None => None,
            },
            room_above: match keyword(&style.values, sm::StyleProperty::BaselineGroupPosition) {
                Some("center") => 0.5,
                Some("bottom") => 1.0,
                Some(_) | None => 0.0,
            },
        };
        (rules != Self::default()).then_some(rules)
    }
}
