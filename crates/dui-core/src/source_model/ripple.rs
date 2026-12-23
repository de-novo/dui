//! The soft circle of light that spreads from a press, with glitter in its rim.

use super::fill::FillPosition;
use super::length_sum::LengthSum;
use super::number::number;
use serde::{Deserialize, Serialize};

/// A circle whose edge is soft: it fades from full to nothing between `1 - softness / 2` and
/// `1 + softness / 2` of its radius, with no slope at both ends (`3 t² - 2 t³`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ripple {
    pub center: FillPosition,
    /// A percentage counts from the diagonal of the tile divided by √2, as in `circle()`.
    pub radius: LengthSum,
    #[serde(serialize_with = "number")]
    pub softness: f64,
    /// The color of the circle. Absent: only its glitter shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glitter: Option<RippleGlitter>,
}

/// Bright grains in the rim of a ripple. How the noise gives each grain its light is in the
/// source model document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RippleGlitter {
    pub color: String,
    /// How much of the circle's color a grain replaces where the rim is full, from 0 to 1.
    #[serde(serialize_with = "number")]
    pub strength: f64,
    /// Half the width of the rim, counted like the radius.
    pub thickness: LengthSum,
    /// The side of a grain.
    pub grain: LengthSum,
    /// Every pixel is a grain of its own, whatever `grain` says about its place in the noise.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub scattered: bool,
    /// The part of the range of the noise in which each of its four layers is lit.
    #[serde(serialize_with = "number")]
    pub density: f64,
    /// Where the noise is on its way. It starts anywhere and moves with time.
    #[serde(serialize_with = "number")]
    pub phase: f64,
}
