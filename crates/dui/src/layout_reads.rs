//! Layout answers for DOM measurement reads during browserless execution (#943).
//!
//! The browserless worker hands application code layout values (`getBoundingClientRect`,
//! `client*`, `offset*`, `scroll*`, `ResizeObserver` entries) taken from the previous
//! round's `dui-layout` boxes. This module decides, per settled element, which of those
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
//!   earlier one. Every element whose own geometry is unknown (or that `dui-layout`
//!   leaves out of the layout) is therefore tested against the read's dependency chain;
//!   when the relation cannot be proven, the dependency is kept.
//!
//! An element (or one of its ancestors) whose `display: none` is proven has no box, so it
//! answers zeros as Chrome does. Values derived from a proven box carry further proof
//! requirements: `offsetLeft`/`offsetTop` need a proven `offsetParent`, and `scrollWidth`/
//! `scrollHeight` need proven contributing boxes and no exposed text, because text
//! advances come from an approximate measurer and decide exactly the overflow such reads
//! test.

mod animation;
mod answers;
mod box_proof;
mod containing_blocks;
mod context;
mod controls;
mod dependencies;
mod elements;
mod grid;
mod independent_sizes;
mod indexing;
mod invariance;
mod line_wrap;
mod list_markers;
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

use answers::{hidden_box_json, proven_box_json, rectangle_fields};
use dui_core::source_model as sm;
use dui_layout::{BoxNode, BoxTree, LayoutFacts};
pub(crate) use elements::MeasurementElements;
use indexing::measurement_context;
pub(crate) use indexing::measurement_elements_with_report;
pub(crate) use own_geometry::text_probe_style_proven;
use proof::{Proof, Taint};
use rects::transformed_boxes;
pub(crate) use rects::{VisualMatrix, VisualRect};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
pub(crate) use unmodeled_values::geometry_evidence;
use visibility::visibility_evidence;

/// Layout-proven query-container content-box inline sizes keyed by expanded element id.
/// This is the input fact for the shell's cascade/layout fixed point, not a measurement
/// answer exposed to application code.
pub(crate) fn proven_container_inline_sizes(
    index: MeasurementElements<'_>,
    tree: &BoxTree,
    facts: &LayoutFacts,
    estimated_advances_only: bool,
    cascade: Option<&sm::BuiltCssCascade>,
) -> BTreeMap<String, f64> {
    measurement_context(index, tree, facts, estimated_advances_only, cascade)
        .proven_container_inline_widths()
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
    read_targets: &std::collections::BTreeSet<&str>,
) -> (Map<String, Value>, Vec<Value>) {
    let (boxes, unresolved, _) = measurement_boxes_with_invariance(
        index,
        tree,
        facts,
        visuals,
        estimated_advances_only,
        cascade,
        false,
        read_targets,
        |_, _, _| false,
    );
    (boxes, unresolved)
}

/// Measurement boxes plus layout-equivalence invariance evidence for live observer
/// snapshot reuse (#1203).
#[allow(clippy::too_many_arguments)]
pub(crate) fn measurement_boxes_with_invariance(
    index: MeasurementElements<'_>,
    tree: &BoxTree,
    facts: &LayoutFacts,
    visuals: &BTreeMap<String, Option<VisualRect>>,
    estimated_advances_only: bool,
    cascade: Option<&sm::BuiltCssCascade>,
    empty_cascade_complete: bool,
    read_targets: &std::collections::BTreeSet<&str>,
    mut verify: impl FnMut(&str, &BoxNode, bool) -> bool,
) -> (Map<String, Value>, Vec<Value>, Value) {
    let mut ctx = measurement_context(index, tree, facts, estimated_advances_only, cascade);
    let flow_boxes = ctx.verify_scroll_flows();
    let transformed = transformed_boxes(&tree.root);
    let ids = ctx
        .elements
        .iter()
        .filter_map(|(id, entry)| entry.xpath.clone().map(|xpath| (id.clone(), xpath)))
        .collect::<Vec<_>>();
    let mut boxes = Map::new();
    let mut unresolved = Vec::new();
    let mut contained_subtrees = BTreeSet::new();
    let mut trace_budget = 16_384usize;
    let mut id_bytes = 64 * 1024;
    for (id, xpath) in ids {
        if boxes.contains_key(&xpath) {
            continue;
        }
        let inside_svg = ctx.elements.get(&id).is_some_and(|entry| entry.inside_svg);
        if inside_svg {
            match svg::svg_measurement(&mut ctx, &id, visuals) {
                Ok(Some(value)) => {
                    boxes.insert(xpath, value);
                    continue;
                }
                Ok(None) => {}
                Err(reason) => {
                    unresolved.push(json!({"xpath": xpath, "reasons": [reason]}));
                    continue;
                }
            }
        }
        if let Some(child) = ctx.split_inline_child(&id)
            && ctx.local_proof(&id).taints == Taint::None
            && ctx.proof(child) == Proof::Proven
            && let Some(node) = ctx.boxes.get(child).copied()
        {
            let visual = visuals.get(child).copied().flatten();
            // No fragment list, offset, scroll or resize metrics follow from the union.
            let mut value = Value::Object(rectangle_fields(&ctx, child, node, visual));
            value["inline"] = json!(true);
            boxes.insert(xpath, value);
            continue;
        }
        match ctx.proof(&id) {
            Proof::Hidden | Proof::NoBox => {
                boxes.insert(xpath, hidden_box_json());
            }
            Proof::Proven => {
                let Some(node) = ctx.boxes.get(&id).copied() else {
                    continue;
                };
                if ctx.local_proof(&id).taints == Taint::ScrollContents
                    && let Some(entry) = ctx.elements.get(&id)
                    && ctx.fixed_scroll_viewport(&id, entry.element, node)
                {
                    contained_subtrees.insert(xpath.clone());
                }
                let visual = visuals.get(&id).copied().flatten();
                let mut value = proven_box_json(&mut ctx, &id, node, visual);
                // Layout boxes exclude paint transforms. A box under one answers
                // rectangle reads only from its transformed visual rectangle.
                if transformed.contains(id.as_str()) {
                    value["visualRectRequired"] = json!(true);
                }
                if id == tree.root.id && xpath == "/html[1]" {
                    ctx.viewport_scroll(tree, &mut value);
                }
                if flow_boxes.contains(&id) {
                    value["scrollFlow"] = json!(true);
                }
                boxes.insert(xpath, value);
            }
            Proof::Unproven(reason) => {
                if ctx.visual_only_metrics(&id)
                    && let Some(node) = ctx.boxes.get(&id).copied()
                {
                    let visual = visuals.get(&id).copied().flatten();
                    let mut value = proven_box_json(&mut ctx, &id, node, visual);
                    value["visualRectRequired"] = json!(true);
                    boxes.insert(xpath, value);
                    continue;
                }
                let mut row = json!({"xpath": xpath, "reasons": [reason]});
                if let Some(size) = ctx
                    .independent_size(&id)
                    .or_else(|| ctx.control_height_size(&id))
                    .or_else(|| ctx.independent_row_resize(&id))
                    .or_else(|| ctx.grid_client_width(&id))
                    .or_else(|| {
                        if read_targets.contains(xpath.as_str()) {
                            ctx.independent_rect_size(&id, &mut verify)
                        } else {
                            None
                        }
                    })
                {
                    boxes.insert(xpath.clone(), size);
                    row["sizeOnly"] = json!(true);
                }
                if read_targets.contains(xpath.as_str()) {
                    ctx.trace_blockers(&id, &mut row, &mut trace_budget, &mut id_bytes);
                    if ctx.local_proof(&id).taints == Taint::ScrollContents
                        && let Some(evidence) = visibility_evidence(ctx.elements[&id].element)
                    {
                        row["contentVisibility"] = evidence;
                    }
                }
                unresolved.push(row);
            }
        }
    }
    let invariance = invariance::build_invariance(
        contained_subtrees,
        cascade,
        empty_cascade_complete,
        ctx.elements.values().map(|entry| entry.element),
    )
    .to_json();
    (boxes, unresolved, invariance)
}
