//! What a caller asks of an expansion and what it gets back.

use crate::cascade::report::BuiltCssCascadeReport;
use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// User and device media features selected for expansion. The default is the Chrome
/// desktop baseline used by the verification oracle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MediaEnvironment {
    /// Output device dimensions in CSS pixels, independent of the layout viewport.
    /// A static viewport alone supplies no evidence about the device.
    pub screen_size: Option<(u32, u32)>,
    pub hover: sm::MediaHover,
    pub pointer: sm::MediaPointer,
    pub prefers_reduced_motion: sm::MediaReducedMotion,
    pub prefers_contrast: sm::MediaContrast,
    pub forced_colors: sm::MediaForcedColors,
    /// Selected media preference, independent of the document's color-scheme.
    pub prefers_color_scheme: Option<sm::ColorScheme>,
}

impl Default for MediaEnvironment {
    fn default() -> Self {
        Self {
            screen_size: None,
            hover: sm::MediaHover::Hover,
            pointer: sm::MediaPointer::Fine,
            prefers_reduced_motion: sm::MediaReducedMotion::NoPreference,
            prefers_contrast: sm::MediaContrast::NoPreference,
            forced_colors: sm::MediaForcedColors::None,
            prefers_color_scheme: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub width: f64,
    pub height: Option<f64>,
    pub initial_font_size: f64,
    /// Document colour scheme proven from source before expansion. Viewport media
    /// evaluation treats its absence as unproven rather than assuming light or dark.
    pub color_scheme: Option<sm::ColorScheme>,
    /// Selectable user/device media state. It defaults to the Chrome desktop baseline.
    pub media: MediaEnvironment,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResourceAvailability {
    Loaded,
    Failed,
    Unknown,
}

impl ResourceAvailability {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "loaded" => Some(Self::Loaded),
            "failed" => Some(Self::Failed),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Loaded => "loaded",
            Self::Failed => "failed",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct InputEnvironment {
    pub language: Option<String>,
    pub language_source: sm::LanguageSource,
    pub resources: BTreeMap<String, ResourceAvailability>,
    /// Effective Chromium font-size minimums for the expansion environment. The pure
    /// expander never reads the host profile; the shell supplies either the measured
    /// browser default for the host or an explicit state override.
    pub font_minimums: Option<sm::FontSizeMinimums>,
    /// Proven scroll-indicator facts of the expansion environment. Absent means the
    /// scroll-indicator type itself is unknown.
    pub scrollbar: Option<sm::ScrollbarEnvironment>,
    /// The operating system a page is told it runs on.
    pub operating_system: Option<sm::OperatingSystem>,
    /// The safe-area insets of the screen. Absent means zero, a rectangular screen.
    pub safe_area: Option<sm::SafeAreaInsets>,
    /// The selected text of the state ([`crate::text_selection`]).
    pub text_selection: Option<sm::TextSelection>,
}

impl Default for InputEnvironment {
    fn default() -> Self {
        Self {
            language: None,
            language_source: sm::LanguageSource::Unknown,
            resources: BTreeMap::new(),
            font_minimums: None,
            scrollbar: None,
            operating_system: None,
            safe_area: None,
            text_selection: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputValues {
    pub slots: BTreeMap<String, Value>,
    pub expressions: BTreeMap<String, Value>,
    pub slot_provenance: BTreeMap<String, String>,
    pub expression_provenance: BTreeMap<String, String>,
    /// Effective source-input state selected by the shell. Static evidence that is scoped
    /// to one initial state must not apply when this is absent or different.
    pub state: Option<String>,
    /// JSON static assets keyed by lowercase sha256. The pure expander reads only these
    /// in-memory values; adapters decide how archive or project bytes enter the inputs.
    pub assets: BTreeMap<String, Value>,
    pub environment: InputEnvironment,
    pub(crate) exact_slots: BTreeMap<String, InputExactness>,
    pub(crate) exact_expressions: BTreeMap<String, InputExactness>,
}

/// Tracks which parts of a declared input came from an immutable static JSON asset.
/// Hand-written input objects stay open because reviewers may supply partial fixtures;
/// an asset is the complete file bytes and is therefore a closed object graph.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct InputExactness {
    pub(crate) exact: bool,
    pub(crate) object: BTreeMap<String, InputExactness>,
    pub(crate) array: Vec<InputExactness>,
}

impl InputExactness {
    pub(crate) fn present(&self) -> bool {
        self.exact
            || self.object.values().any(Self::present)
            || self.array.iter().any(Self::present)
    }
}

#[derive(Clone, Debug)]
pub struct ExpandOptions {
    pub component: String,
    pub values: InputValues,
    pub viewport: Option<Viewport>,
    /// Explicit operator override for the document root font size. When present it
    /// wins over the size proven from `documentStyle.root`.
    pub root_font_size: Option<f64>,
    /// Whether the input tree is the settled result of the explicit execution path.
    /// Static expansion remains the pre-runtime document state.
    pub settled_execution: bool,
    /// Layout-proven content-box inline sizes of query containers, keyed by expanded
    /// element id. These are input facts produced by the shell's bounded cascade/layout
    /// fixed point; expansion itself never asks the layout engine for them.
    pub proven_container_inline_sizes: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpandReport {
    pub component: String,
    #[serde(default)]
    pub environment: sm::ExpansionEnvironment,
    pub placeholders: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub placeholders_by_reason: BTreeMap<String, u64>,
    pub expanded_instances: u64,
    pub expanded_branches: u64,
    pub expanded_lists: u64,
    pub expanded_outlets: u64,
    pub expanded_invocations: u64,
    pub synthetic_root: bool,
    /// Refinement envelopes removed by the drawability policy. A renderer never sees
    /// a refinement in the expanded artifact, so it cannot paint an unproven value.
    pub refinement_values_removed: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unresolved_declarations_by_reason: BTreeMap<String, u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unresolved_style_entries_by_reason: BTreeMap<String, u64>,
    /// Per-instance built-CSS cascade decisions made for this expansion.
    pub built_css_cascade: BuiltCssCascadeReport,
    #[serde(default, skip_serializing_if = "dui_expand_is_zero")]
    pub document_ancestry_proofs_applied: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub document_ancestry_proofs_rejected: BTreeMap<String, u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Each expanded node with the source node it comes from, in tree order.
    #[serde(skip)]
    pub sources: Vec<(String, String)>,
}

fn dui_expand_is_zero(value: &u64) -> bool {
    *value == 0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExpandedModel {
    pub model: sm::SourceModel,
    pub report: ExpandReport,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExpandError {
    pub message: String,
}

impl std::fmt::Display for ExpandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ExpandError {}

pub(crate) fn error(message: impl Into<String>) -> ExpandError {
    ExpandError {
        message: message.into(),
    }
}
