//! The named color font palettes a document declares.

use super::source::Location;
use serde::{Deserialize, Serialize};

/// One `@font-palette-values` rule (CSS Fonts 4 §9.1): a named palette of a font family.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontPaletteValues {
    /// The rule's dashed name, such as `--brand`.
    pub name: String,
    /// The `font-family` descriptor as source text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_palette: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub override_colors: Option<String>,
    /// `override-colors` resolved: each palette entry and its colour. Empty when the
    /// descriptor is absent or invalid.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<PaletteOverride>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stylesheet: Option<String>,
    pub location: Location,
}

/// One entry of `override-colors`: a palette entry index and its colour, `#rrggbb` or
/// `#rrggbbaa`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaletteOverride {
    pub index: u32,
    pub color: String,
}
