//! The flat element tree selectors are matched against, with the attribute and class evidence of
//! each element.

use super::evidence::{ClassEvidence, Tri};
use super::target_current::ScrollMarkerFacts;
use crate::cascade::directionality;
use crate::options::Viewport;
use dui_core::source_model as sm;
use serde::Serialize;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Clone, Debug, Serialize)]
pub(super) struct ElementRecord {
    pub(super) tag: String,
    pub(super) opaque_component: bool,
    pub(super) classes: ClassEvidence,
    pub(super) attrs: BTreeMap<String, String>,
    pub(super) unknown_attrs: BTreeSet<String>,
    pub(super) attrs_open: bool,
    pub(super) dynamic_class: bool,
    pub(super) parent: Option<usize>,
    pub(super) children: Vec<usize>,
    pub(super) positional_unknown: bool,
    pub(super) children_unknown: bool,
    pub(super) rendered: Tri,
    pub(super) inline_display: bool,
    pub(super) inline_style_possible: bool,
    pub(super) inline_axis_possible: bool,
    pub(super) inline_animation_possible: bool,
    pub(super) inline_logical_size_possible: bool,
    pub(super) inline_container_type_possible: bool,
    pub(super) inline_container_name_possible: bool,
    pub(super) inline_custom_properties: BTreeMap<String, String>,
    pub(super) inline_animation_declarations: Vec<(String, String, bool)>,
    pub(super) empty: Tri,
    /// The first strong character of the text an element with `dir=auto` (or a `bdi`)
    /// takes its directionality from; `None` when its directionality reads no text.
    pub(super) strong_text: Option<directionality::StrongText>,
    pub(super) inline_direction: directionality::InlineAxis,
    pub(super) inline_writing_mode: directionality::InlineAxis,
    pub(super) svg_namespace: bool,
    pub(super) location: Option<sm::Location>,
    #[serde(skip)]
    pub(super) presentation_rule: Option<Rc<sm::BuiltCssRule>>,
}

#[derive(Serialize)]
pub(super) struct ElementTree {
    pub(super) elements: Vec<ElementRecord>,
    pub(super) by_id: BTreeMap<String, usize>,
    #[serde(skip)]
    pub(super) table_identity: usize,
    #[serde(skip)]
    pub(super) evaluation_scope: usize,
    #[serde(skip)]
    pub(super) subject_index: Option<SubjectIndex>,
    #[serde(skip)]
    pub(super) autofocus: OnceCell<Vec<AutofocusEvidence>>,
    /// Layout-proven content-box inline sizes keyed by tree index. The shell supplies
    /// these facts through expansion; the cascade treats them exactly like widths it
    /// proved compile-time, and never derives them itself.
    #[serde(skip)]
    pub(super) container_inline_sizes: BTreeMap<usize, f64>,
    #[serde(skip)]
    pub(super) font_minimums: Option<sm::FontSizeMinimums>,
    /// Proven scroll-indicator facts of the expansion environment. Overlay scrollbars
    /// prove that no gutter can consume layout space; absent facts keep that unproven.
    #[serde(skip)]
    pub(super) scrollbar: Option<sm::ScrollbarEnvironment>,
    /// Style-input quiet window in milliseconds for a settled executed expansion. Static
    /// expansions and unproven clocks carry `None`, so no animation is treated as finished.
    #[serde(skip)]
    pub(super) execution_quiet_ms: Option<u64>,
    #[serde(skip)]
    pub(super) scroll_markers: ScrollMarkerFacts,
}

impl ElementTree {
    pub(super) fn element(&self, index: usize) -> &ElementRecord {
        &self.elements[index]
    }
    pub(super) fn ancestors(&self, index: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut at = self.element(index).parent;
        while let Some(current) = at {
            out.push(current);
            at = self.element(current).parent;
        }
        out
    }
}

// Only trees queried for focus allocate this index. It belongs to a single
// immutable element tree, including when uncertain attributes create a new one.
pub(super) struct AutofocusEvidence {
    pub(super) target: Tri,
    pub(super) subtree: [OnceCell<Tri>; MAX_SELECTOR_DEPTH + 1],
}

pub(super) const MAX_SELECTOR_DEPTH: usize = 24;

// When none of an open class list's members are proven, a selector made
// entirely of required classes has the same evidence on every such element.
// Keep one row per attribute openness (the diagnostic reasons differ). The
// index lives only for this table and tree, never across expansion calls.
pub(super) struct OpenClassRow {
    pub(super) viewport: Option<Viewport>,
    pub(super) color_scheme: Option<sm::ColorScheme>,
    pub(super) states: Vec<Option<(Tri, Rc<Vec<String>>)>>,
}

// Each rule belongs to one bucket. Only a directly required class can
// exclude a rule here. Alternatives and negative conditions stay in the matcher.
pub(super) struct SubjectIndex {
    pub(super) open_rows: [std::cell::OnceCell<OpenClassRow>; 2],
    pub(super) unconditional: Vec<usize>,
    pub(super) by_class: BTreeMap<String, Vec<usize>>,
    /// Rules for each generated box. No other element can match them, and no
    /// other rule can match a generated box.
    pub(super) generated: BTreeMap<&'static str, Vec<usize>>,
}
