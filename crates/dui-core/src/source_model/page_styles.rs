//! Styles that apply to a group of screens.

use super::built_css::cascade::BuiltCssUnknownSheet;
use super::font_face::FontFace;
use super::font_palette::FontPaletteValues;
use serde::{Deserialize, Serialize};

/// Local compiled sheets for HTML documents with different cascade orders.
/// Inline sources store their CSS slice plus optional source offsets, or legacy masked text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageStyles {
    pub sources: Vec<PageStyleSource>,
    pub groups: Vec<PageStyleGroup>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageStyleOffset {
    pub byte: u32,
    pub line: u32,
    pub column: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageStyleSource {
    pub file: String,
    pub css: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<PageStyleOffset>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageStyleGroup {
    pub documents: Vec<String>,
    pub order: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown_sheets: Vec<BuiltCssUnknownSheet>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font_faces: Vec<FontFace>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font_palette_values: Vec<FontPaletteValues>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub external_stylesheets: Vec<String>,
}

impl PageStyles {
    pub const MAX_BYTES: usize = 16 * 1024 * 1024;
    pub const MAX_SHEETS: usize = 256;
}
