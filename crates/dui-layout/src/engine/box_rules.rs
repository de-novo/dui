//! What a box asks of the passes that adjust boxes after the solver has sized them: sizes in
//! steps ([`super::size_steps`]) and shares ([`super::flex_shares`]), quarter turns ([`super::quarter_turns`]) and the baseline of
//! a container ([`super::baseline_group`]).

use super::style_values::{keyword, number};
use crate::style::{ComputedStyle, LayoutEnvironment, value_length_px};
use dui_core::source_model as sm;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::engine) struct BoxRules {
    /// `widthStep` and `heightStep`: the size is a multiple of these. Zero does not round.
    pub(super) steps: [f64; 2],
    /// `flexShareRounding`: what the shares of growing children are rounded down to, in CSS
    /// pixels.
    pub(super) share_unit: Option<f64>,
    /// Absolute size percentages refer to the content box, even though insets do not.
    pub(super) absolute_content_size: bool,
    /// `layoutQuarterTurns`, from 0 to 3.
    pub(super) turns: u8,
    /// `baselineChild`: the child, or the row of a grid, whose baseline the box has.
    pub(super) baseline_child: Option<usize>,
    /// `baselineChild: none`: the box has no baseline of its own.
    pub(super) no_baseline: bool,
    /// `baselineGroupPosition`: the share of the free room above the children on one baseline.
    pub(super) room_above: f64,
}

impl BoxRules {
    /// The rules of a box, when it has any.
    pub(super) fn of(
        style: &ComputedStyle,
        env: LayoutEnvironment,
        font_size: f64,
        device_scale: f64,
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
            share_unit: (keyword(&style.values, sm::StyleProperty::FlexShareRounding)
                == Some("device-pixel")
                && device_scale.is_finite()
                && device_scale > 0.0)
                .then(|| device_scale.recip()),
            absolute_content_size: keyword(&style.values, sm::StyleProperty::Position)
                == Some("absolute")
                && keyword(&style.values, sm::StyleProperty::AbsoluteSizeBasis)
                    == Some("content-box"),
            turns: super::quarter_turns::of(&style.values),
            baseline_child: number(&style.values, sm::StyleProperty::BaselineChild)
                .filter(|child| *child >= 0.0)
                .map(|child| child as usize),
            no_baseline: keyword(&style.values, sm::StyleProperty::BaselineChild) == Some("none"),
            room_above: match keyword(&style.values, sm::StyleProperty::BaselineGroupPosition) {
                Some("center") => 0.5,
                Some("bottom") => 1.0,
                Some(_) | None => 0.0,
            },
        };
        (rules != Self::default()).then_some(rules)
    }
}
