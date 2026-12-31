//! Layout answers for DOM measurement reads during browserless execution (#943).
//!
//! The browserless worker hands application code layout values (`getBoundingClientRect`,
//! `client*`, `offset*`, `scroll*`, `ResizeObserver` entries) taken from the previous
//! round's `dui-layout` boxes. This crate decides, per settled element, which of those
//! values `dui-layout` proves, and leaves everything else out so the worker answers `NaN`
//! and the screen stays `unverified (layout-read-unknown)`.
//!
//! A box is proven when `dui-layout` laid the element out with finite geometry and no
//! value that can move or size a box is unknown on it:
//! - no unresolved geometry-affecting style value (paint-only values such as colors,
//!   shadows or radii do not count, see [`dui_layout::property_affects_geometry`]);
//! - no unmodeled CSS property that the spec-derived property table says can affect
//!   layout, and no other unresolved style evidence;
//! - the element is not inside SVG content (SVG shapes have no CSS box);
//! - no ancestor has an unknown `display`, or a `display` that `dui-layout` does not lay
//!   out the children of (`contents`);
//! - no other box on which its geometry depends is unknown. Layout is not local, but it
//!   is not global either: an unknown size can move later block-flow siblings, resize
//!   auto-sized ancestors and affect descendants and items of the same flex/grid/table
//!   or inline formatting context, while a later in-flow block sibling cannot move an
//!   earlier one, and neither can a later inline box in ordinary block flow. A field of
//!   which only the width is unknown changes no other box when it is alone on its line.
//!   Every element whose own geometry is unknown (or that `dui-layout`
//!   leaves out of the layout) is therefore tested against the read's dependency chain;
//!   when the relation cannot be proven, the dependency is kept.
//!
//! An element (or one of its ancestors) whose `display: none` is proven has no box, so it
//! answers zeros as Chrome does. Values derived from a proven box carry further proof
//! requirements: `offsetLeft`/`offsetTop` need a proven `offsetParent`, and `scrollWidth`/
//! `scrollHeight` need proven contributing boxes and no exposed text, because text
//! advances can come from an approximate measurer and decide exactly the overflow such
//! reads test. Text whose advances come from the page's own fonts adds nothing when every
//! line, with the content area of its font, is inside its proven box.

mod aligned_contents;
mod ancestry;
mod animation;
mod answers;
mod box_proof;
mod contained_text;
mod containing_blocks;
mod context;
mod controls;
mod dependencies;
mod elements;
mod flow_order;
mod grid;
mod held_contents;
mod independent_sizes;
mod indexing;
mod invariance;
mod line_wrap;
mod list_markers;
mod measurement;
mod no_effect;
mod offsets;
mod own_geometry;
mod preformatted_text;
mod proof;
mod query_containers;
mod rects;
mod scroll_extent;
mod scroll_flow;
mod style_values;
mod svg;
#[cfg(test)]
mod tests;
mod unmodeled_values;
mod viewport_scroll;
mod visibility;

use dui_core::source_model as sm;
use dui_layout::{BoxTree, LayoutFacts};
pub use elements::MeasurementElements;
use indexing::measurement_context;
pub use indexing::{LayoutProofs, measurement_elements};
pub use measurement::{MeasurementInputs, measurement_boxes_with_invariance};
pub use own_geometry::text_probe_style_proven;
pub use rects::{VisualMatrix, VisualRect};
#[cfg(test)]
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
pub use unmodeled_values::geometry_evidence;

/// What the cascade of an expansion decided about the values a layout answer depends on.
pub struct CascadeDecisions<'a> {
    /// Elements that a layout-affecting container rule with an undecided match can still change.
    pub undecided_container_elements: BTreeSet<&'a str>,
    /// Elements whose generated content can contain a quote keyword.
    pub possible_quote_content_elements: &'a BTreeSet<String>,
    /// Whether the evidence was too incomplete to rule quote keywords out.
    pub quote_content_unknown: bool,
}

/// Layout-proven query-container content-box inline sizes keyed by expanded element id.
/// This is the input fact for the shell's cascade/layout fixed point, not a measurement
/// answer exposed to application code.
pub fn proven_container_inline_sizes(
    index: MeasurementElements<'_>,
    tree: &BoxTree,
    facts: &LayoutFacts,
    estimated_advances_only: bool,
    cascade: Option<&sm::BuiltCssCascade>,
) -> BTreeMap<String, f64> {
    container_sizes_and_proofs(index, tree, facts, estimated_advances_only, cascade).0
}

/// Container sizes and the proofs to hand on to reads of this very layout.
pub fn container_sizes_and_proofs(
    index: MeasurementElements<'_>,
    tree: &BoxTree,
    facts: &LayoutFacts,
    estimated_advances_only: bool,
    cascade: Option<&sm::BuiltCssCascade>,
) -> (BTreeMap<String, f64>, LayoutProofs) {
    let mut ctx = measurement_context(index, tree, facts, estimated_advances_only, cascade);
    let sizes = ctx.proven_container_inline_widths();
    (sizes, ctx.into_layout_proofs())
}

/// Measurement boxes keyed by settled xpath for every element whose layout answers are
/// proven (or proven hidden), plus the unproven elements with their reason.
#[cfg(test)]
pub(crate) fn measurement_boxes(
    index: MeasurementElements<'_>,
    tree: &BoxTree,
    facts: &LayoutFacts,
    visuals: &BTreeMap<String, Option<VisualRect>>,
    estimated_advances_only: bool,
    cascade: Option<&sm::BuiltCssCascade>,
    read_targets: &BTreeSet<&str>,
) -> (Map<String, Value>, Vec<Value>) {
    let (boxes, unresolved, _) = measurement_boxes_with_invariance(
        index,
        &MeasurementInputs {
            tree,
            facts,
            visuals,
            estimated_advances_only,
            cascade,
            empty_cascade_complete: false,
            read_targets,
        },
        |_, _, _| false,
        |_| None,
    );
    (boxes, unresolved)
}
