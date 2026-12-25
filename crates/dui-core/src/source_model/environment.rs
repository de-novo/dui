//! The environment a model was expanded in: language, fonts, scrollbars and safe area.

use serde::{Deserialize, Serialize};

/// Where the expansion language came from. The CLI shell is the only component allowed to
/// read the OS preference; the pure core receives the result as input.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LanguageSource {
    Cli,
    State,
    Os,
    #[default]
    Unknown,
}

/// The operating system whose browser a page is shown in.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OperatingSystem {
    Macos,
    Windows,
    Linux,
}

/// Reference-engine font-size minimums, in CSS pixels. Chromium stores these
/// settings as integer preferences; zero disables the corresponding minimum.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontSizeMinimums {
    pub hard_px: u32,
    pub logical_px: u32,
}

/// The kind of scroll indicator the expansion environment uses. Classic scroll
/// indicators consume layout space in a gutter; overlay scroll indicators paint over
/// the content and reserve no layout space (CSS Overflow 3 §5.2).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScrollbarType {
    Classic,
    Overlay,
}

/// Scroll-indicator facts of one expansion environment. `type` alone does not prove a
/// thickness: each classic thickness is recorded separately because `auto` and `thin`
/// are UA-defined values. Overlay scrollbars reserve no space regardless of thickness.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScrollbarEnvironment {
    #[serde(rename = "type")]
    pub kind: ScrollbarType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_thickness: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thin_thickness: Option<f64>,
}

/// The safe-area insets of the screen in CSS pixels: how far system bars, display cutouts
/// and rounded corners reach in from each physical edge of the viewport (CSS Environment
/// Variables 1 `safe-area-inset-*`, UIKit `safeAreaInsets`, Android `WindowInsets`). A
/// rectangular screen without bars has zero insets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SafeAreaInsets {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

/// Environment facts recorded in an expanded artifact.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExpansionEnvironment {
    /// The resolved BCP 47 language tag, or JSON null when no usable language exists.
    pub language: Option<String>,
    pub language_source: LanguageSource,
    /// Effective reference-engine font-size minimums used by expansion, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_minimums: Option<FontSizeMinimums>,
    /// Scroll-indicator type and classic thicknesses, when the environment proves them.
    /// Absent means the type itself is unknown; a missing classic thickness means that
    /// width value's thickness is unknown even when the type is classic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scrollbar: Option<ScrollbarEnvironment>,
    /// The operating system the page was told it runs on. Absent means it was told none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operating_system: Option<OperatingSystem>,
    /// The safe-area insets of the screen. Absent means none are known, which readers
    /// take as zero, the insets of a rectangular screen without bars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safe_area: Option<SafeAreaInsets>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EnvironmentFact {
    Language,
    Languages,
    ResourceAvailability,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorScheme {
    Light,
    Dark,
}
