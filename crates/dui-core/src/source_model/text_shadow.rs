//! The shadows of a text.

use super::length_sum::LengthSum;
use serde::{Deserialize, Serialize};

/// One shadow of the text mask. Offsets are signed and the blur radius
/// is twice the Gaussian standard deviation. Absent color means current ink.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextShadowLayer {
    pub x: LengthSum,
    pub y: LengthSum,
    pub blur: LengthSum,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

pub const MAX_TEXT_SHADOWS: usize = 32;
