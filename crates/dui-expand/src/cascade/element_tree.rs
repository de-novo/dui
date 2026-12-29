//! The flat element tree selectors are matched against, with the attribute and class evidence of
//! each element.

use super::evidence::{ClassEvidence, Tri};
use super::inline_evidence::InlinePossible;
use super::namespace::Namespace;
use super::page_gutter::PageGutter;
use crate::cascade::directionality;
use crate::options::Viewport;
use dui_core::source_model as sm;
use serde::Serialize;
use std::cell::{OnceCell, RefCell};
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
    pub(super) inline_font_size: Option<super::transform::font::InlineSize>,
    pub(super) inline_transform: super::inline::TransformInput,
    pub(super) inline_possible: InlinePossible,
    pub(super) inline_custom_properties: BTreeMap<String, String>,
    pub(super) inline_animation_declarations: Vec<(String, String, bool)>,
    pub(super) empty: Tri,
    /// The first strong character of the text an element with `dir=auto` (or a `bdi`)
    /// takes its directionality from; `None` when its directionality reads no text.
    pub(super) strong_text: Option<directionality::StrongText>,
    pub(super) inline_direction: directionality::InlineAxis,
    pub(super) inline_writing_mode: directionality::InlineAxis,
    pub(super) namespace: Namespace,
    pub(super) location: Option<sm::Location>,
    #[serde(skip)]
    pub(super) presentation_rule: Option<Rc<sm::BuiltCssRule>>,
}

impl ElementRecord {
    /// An element nothing is known about but its tag and parent.
    pub(super) fn unproven(tag: String, parent: Option<usize>) -> Self {
        Self {
            tag,
            opaque_component: false,
            classes: ClassEvidence::PartiallyKnown(BTreeSet::new()),
            attrs: BTreeMap::new(),
            unknown_attrs: BTreeSet::new(),
            attrs_open: true,
            dynamic_class: false,
            parent,
            children: Vec::new(),
            positional_unknown: false,
            children_unknown: false,
            rendered: Tri::Maybe,
            inline_display: false,
            inline_possible: InlinePossible::all(true),
            inline_custom_properties: BTreeMap::new(),
            inline_transform: Default::default(),
            inline_font_size: None,
            inline_animation_declarations: Vec::new(),
            empty: Tri::No,
            strong_text: None,
            inline_direction: directionality::InlineAxis::Absent,
            inline_writing_mode: directionality::InlineAxis::Absent,
            namespace: Default::default(),
            location: None,
            presentation_rule: None,
        }
    }

    pub(super) fn set_attributes(&mut self, facts: AttributeFacts) {
        self.classes = facts.classes;
        self.attrs = facts.attrs;
        self.unknown_attrs = facts.unknown_attrs;
        self.attrs_open = facts.open;
    }
}

/// The class list and attributes of an element. `open` attributes may hold more than these.
pub(super) struct AttributeFacts {
    pub(super) classes: ClassEvidence,
    pub(super) attrs: BTreeMap<String, String>,
    pub(super) unknown_attrs: BTreeSet<String>,
    pub(super) open: bool,
}

/// What answers depend on beside the tree and the stylesheets.
pub(super) type Environment = (Option<Viewport>, Option<sm::ColorScheme>);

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
    /// The environments that this evaluation asked about; there is rarely a second one.
    #[serde(skip)]
    pub(super) environments: RefCell<Vec<Environment>>,
    /// Layout-proven content-box inline sizes keyed by tree index. The shell supplies
    /// these facts through expansion; the cascade treats them exactly like widths it
    /// proved compile-time, and never derives them itself.
    #[serde(skip)]
    pub(super) container_inline_sizes: BTreeMap<usize, f64>,
    #[serde(skip)]
    pub(super) font_minimums: Option<sm::FontSizeMinimums>,
    /// The rem basis known before the cascade. Media queries always use
    /// the initial font, including when a caller supplies this value.
    #[serde(skip)]
    pub(super) root_font_size: Option<f64>,
    /// Proven scroll-indicator facts of the expansion environment. Overlay scrollbars
    /// prove that no gutter can consume layout space; absent facts keep that unproven.
    #[serde(skip)]
    pub(super) scrollbar: Option<sm::ScrollbarEnvironment>,
    /// The gutter that viewport lengths leave out.
    #[serde(skip)]
    pub(super) viewport_gutter: PageGutter,
    /// Style-input quiet window in milliseconds for a settled executed expansion. Static
    /// expansions and unproven clocks carry `None`, so no animation is treated as finished.
    #[serde(skip)]
    pub(super) execution_quiet_ms: Option<u64>,
    #[serde(skip)]
    pub(super) scroll_markers: ScrollMarkerFacts,
}

impl ElementTree {
    /// A number for `environment` within this evaluation. The other facts of the environment
    /// belong to the tree and stay as they are for as long as its evaluation scope.
    pub(super) fn environment_number(&self, environment: Environment) -> usize {
        let mut known = self.environments.borrow_mut();
        known
            .iter()
            .position(|other| *other == environment)
            .unwrap_or_else(|| {
                known.push(environment);
                known.len() - 1
            })
    }

    /// The viewport that the lengths of this page are resolved against.
    pub(super) fn length_viewport(&self, viewport: Option<Viewport>) -> Option<Viewport> {
        self.viewport_gutter.length_viewport(viewport)
    }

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

// Each rule belongs to one bucket. Only a directly required class, attribute or tag can
// exclude a rule here. Alternatives and negative conditions stay in the matcher.
pub(super) struct SubjectIndex {
    pub(super) open_rows: [std::cell::OnceCell<OpenClassRow>; 2],
    pub(super) unconditional: Vec<usize>,
    pub(super) by_class: BTreeMap<String, Vec<usize>>,
    /// Rules without a class, by the first attribute they require.
    pub(super) by_attribute: BTreeMap<String, Vec<usize>>,
    /// Rules without a class or an attribute, by the tag they require.
    pub(super) by_tag: BTreeMap<String, Vec<usize>>,
    /// Rules for each generated box. No other element can match them, and no
    /// other rule can match a generated box.
    pub(super) generated: BTreeMap<&'static str, Vec<usize>>,
}

/// What the tree proves about scroll marker groups and fragment targets.
#[derive(Clone, Debug, Default, Serialize)]
pub(super) struct ScrollMarkerFacts {
    /// Whether each element is a group; empty when no rule or inline style can make one.
    pub(super) groups: Vec<Tri>,
    /// The `id` values present in the tree.
    pub(super) ids: BTreeSet<String>,
    /// Whether an element may carry an `id` that is not known.
    pub(super) ids_open: bool,
}

impl ScrollMarkerFacts {
    pub(super) fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    pub(super) fn group(&self, index: usize) -> Tri {
        self.groups.get(index).copied().unwrap_or(Tri::No)
    }

    /// Whether an element with this `id` exists.
    pub(super) fn target_exists(&self, name: &str) -> Tri {
        if self.ids.contains(name) {
            Tri::Yes
        } else if self.ids_open {
            Tri::Maybe
        } else {
            Tri::No
        }
    }
}
