//! Font features and variation axes.

use super::number::number;
use serde::{Deserialize, Serialize};

/// One glyph-shaping feature setting. `tag` is exactly four printable ASCII bytes.
/// A zero value disables the feature; positive values enable it, with values above
/// one selecting among non-boolean feature alternatives where the font defines them.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontFeatureSetting {
    pub tag: String,
    pub value: u32,
}

/// Why a variation axis participates in the resolved axis map. The distinction is
/// resolution evidence, not a separate visual concept: explicit axis settings are
/// strict shaping requests, while font-matching and optical-size values are applied
/// only when the selected font proves the corresponding axis.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontVariationAxisOrigin {
    /// The axis value is implied by font selection properties such as weight, width or style.
    FontMatching,
    /// The axis value is implied by the optical-sizing control.
    OpticalSizing,
    /// The axis value is an explicit low-level or platform-native axis setting.
    Explicit,
}

/// One font variation axis setting. `tag` is exactly four printable ASCII bytes.
/// The value is finite and may be fractional or negative. Entries are sorted by tag
/// and a tag appears at most once in one axis map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontVariationAxis {
    pub tag: String,
    #[serde(serialize_with = "number")]
    pub value: f64,
    pub origin: FontVariationAxisOrigin,
}
