//! Motions between states.

use super::number::{number, optional_number};
use super::property::StyleProperty;
use super::source::Location;
use super::tree::Condition;
use super::value::StyleValue;
use serde::{Deserialize, Serialize};

/// A declared motion item. `from` and `to` are endpoints of one style property; playback
/// supplies clocks, gesture samples and scroll progress.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Motion {
    pub id: String,
    /// Existing node whose property changes.
    pub target: String,
    pub property: StyleProperty,
    pub trigger: MotionTrigger,
    pub from: StyleValue,
    pub to: StyleValue,
    #[serde(serialize_with = "number")]
    pub duration_ms: f64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_number"
    )]
    pub delay_ms: Option<f64>,
    pub easing: MotionEasing,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_number"
    )]
    pub iterations: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reduced_motion: Option<ReducedMotion>,
    pub location: Location,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum MotionTrigger {
    State { condition: Condition },
    Presence { phase: PresencePhase },
    Gesture,
    Scroll,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PresencePhase {
    Enter,
    Exit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum MotionEasing {
    #[serde(rename = "linear")]
    Linear,
    #[serde(rename = "ease")]
    Ease,
    #[serde(rename = "ease-in")]
    EaseIn,
    #[serde(rename = "ease-out")]
    EaseOut,
    #[serde(rename = "ease-in-out")]
    EaseInOut,
    #[serde(rename = "cubicBezier")]
    CubicBezier { points: [f64; 4] },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ReducedMotion {
    None,
    Replacement { value: StyleValue },
}
