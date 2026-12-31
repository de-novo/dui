//! Answers every element of a laid out document, or states why it cannot be answered.

use super::{
    answers::{hidden_box_json, proven_box_json, rectangle_fields},
    context::Context,
    elements::MeasurementElements,
    indexing::measurement_context,
    invariance::build_invariance,
    proof::{Proof, Taint},
    rects::{VisualRect, transformed_boxes},
    svg::svg_measurement,
    visibility::visibility_evidence,
};
use dui_core::source_model as sm;
use dui_layout::{BoxNode, BoxTree, LayoutFacts, TextLineFragment};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// One laid out document and what is known about its layout and its style sheets.
pub struct MeasurementInputs<'a> {
    pub tree: &'a BoxTree,
    pub facts: &'a LayoutFacts,
    /// Painted rectangles by element id; `None` when a transform is not known.
    pub visuals: &'a BTreeMap<String, Option<VisualRect>>,
    /// Whether every text advance came from an approximate measurer.
    pub estimated_advances_only: bool,
    pub cascade: Option<&'a sm::BuiltCssCascade>,
    /// Whether an absent cascade means that the document has no style sheets.
    pub empty_cascade_complete: bool,
    /// XPaths that the application read.
    pub read_targets: &'a BTreeSet<&'a str>,
}

/// Measurement boxes keyed by settled xpath, the elements without a full answer with their
/// reasons, and layout-equivalence invariance evidence for live observer snapshot reuse
/// (#1203). `verify` states whether a wrapped text keeps its lines in a box. `content_area`
/// gives the ascent and the descent of the first font of a line whose width is no estimate.
pub fn measurement_boxes_with_invariance(
    index: MeasurementElements<'_>,
    inputs: &MeasurementInputs<'_>,
    verify: impl FnMut(&str, &BoxNode, bool) -> bool,
    content_area: impl FnMut(&TextLineFragment) -> Option<(f64, f64)>,
) -> (Map<String, Value>, Vec<Value>, Value) {
    let mut ctx = measurement_context(
        index,
        inputs.tree,
        inputs.facts,
        inputs.estimated_advances_only,
        inputs.cascade,
    );
    ctx.find_contained_texts(content_area);
    let flow_boxes = ctx.verify_scroll_flows();
    let ids = ctx
        .elements
        .iter()
        .filter_map(|(id, entry)| entry.xpath.clone().map(|xpath| (id.clone(), xpath)))
        .collect::<Vec<_>>();
    let mut measurement = Measurement {
        ctx,
        inputs,
        verify,
        flow_boxes,
        transformed: transformed_boxes(&inputs.tree.root),
        boxes: Map::new(),
        unresolved: Vec::new(),
        contained_subtrees: BTreeSet::new(),
        trace_budget: 16_384,
        id_bytes: 64 * 1024,
    };
    for (id, xpath) in ids {
        if !measurement.boxes.contains_key(&xpath) {
            measurement.answer(&id, xpath);
        }
    }
    let invariance = build_invariance(
        measurement.contained_subtrees,
        inputs.cascade,
        inputs.empty_cascade_complete,
        measurement.ctx.elements.values().map(|entry| entry.element),
    )
    .to_json();
    (measurement.boxes, measurement.unresolved, invariance)
}

struct Measurement<'a, F> {
    ctx: Context<'a>,
    inputs: &'a MeasurementInputs<'a>,
    verify: F,
    flow_boxes: BTreeSet<String>,
    transformed: BTreeSet<&'a str>,
    boxes: Map<String, Value>,
    unresolved: Vec<Value>,
    contained_subtrees: BTreeSet<String>,
    trace_budget: usize,
    id_bytes: usize,
}

impl<F: FnMut(&str, &BoxNode, bool) -> bool> Measurement<'_, F> {
    fn answer(&mut self, id: &str, xpath: String) {
        if self.answer_svg(id, &xpath) || self.answer_split_inline(id, &xpath) {
            return;
        }
        match self.ctx.proof(id) {
            Proof::Hidden | Proof::NoBox => {
                self.boxes.insert(xpath, hidden_box_json());
            }
            Proof::Proven => self.answer_proven(id, xpath),
            Proof::Unproven(reason) => self.answer_unproven(id, xpath, reason),
        }
    }

    fn visual(&self, id: &str) -> Option<VisualRect> {
        self.inputs.visuals.get(id).copied().flatten()
    }

    fn answer_svg(&mut self, id: &str, xpath: &str) -> bool {
        if !self
            .ctx
            .elements
            .get(id)
            .is_some_and(|entry| entry.inside_svg)
        {
            return false;
        }
        match svg_measurement(&mut self.ctx, id, self.inputs.visuals) {
            Ok(Some(value)) => {
                self.boxes.insert(xpath.to_owned(), value);
                true
            }
            Ok(None) => false,
            Err(reason) => {
                self.unresolved
                    .push(json!({"xpath": xpath, "reasons": [reason]}));
                true
            }
        }
    }

    fn answer_split_inline(&mut self, id: &str, xpath: &str) -> bool {
        let ctx = &mut self.ctx;
        if let Some(child) = ctx.split_inline_child(id)
            && ctx.local_proof(id).taints == Taint::None
            && ctx.proof(child) == Proof::Proven
            && let Some(node) = ctx.boxes.get(child).copied()
        {
            // No fragment list, offset, scroll or resize metrics follow from the union.
            let visual = self.visual(child);
            let mut value = Value::Object(rectangle_fields(&self.ctx, child, node, visual));
            value["inline"] = json!(true);
            self.boxes.insert(xpath.to_owned(), value);
            return true;
        }
        false
    }

    fn answer_proven(&mut self, id: &str, xpath: String) {
        let Some(node) = self.ctx.boxes.get(id).copied() else {
            return;
        };
        if self.ctx.local_proof(id).taints == Taint::ScrollContents
            && let Some(entry) = self.ctx.elements.get(id)
            && self.ctx.fixed_scroll_viewport(id, entry.element, node)
        {
            self.contained_subtrees.insert(xpath.clone());
        }
        let visual = self.visual(id);
        let mut value = proven_box_json(&mut self.ctx, id, node, visual);
        // Layout boxes exclude paint transforms. A box under one answers
        // rectangle reads only from its transformed visual rectangle.
        if self.transformed.contains(id) {
            value["visualRectRequired"] = json!(true);
        }
        if id == self.inputs.tree.root.id && xpath == "/html[1]" {
            self.ctx.viewport_scroll(self.inputs.tree, &mut value);
        }
        if self.flow_boxes.contains(id) {
            value["scrollFlow"] = json!(true);
        }
        self.boxes.insert(xpath, value);
    }

    fn answer_unproven(&mut self, id: &str, xpath: String, reason: String) {
        if self.ctx.visual_only_metrics(id)
            && let Some(node) = self.ctx.boxes.get(id).copied()
        {
            let visual = self.visual(id);
            let mut value = proven_box_json(&mut self.ctx, id, node, visual);
            value["visualRectRequired"] = json!(true);
            self.boxes.insert(xpath, value);
            return;
        }
        let was_read = self.inputs.read_targets.contains(xpath.as_str());
        let mut row = json!({"xpath": xpath, "reasons": [reason]});
        if let Some(size) = self.size_only(id, was_read) {
            self.boxes.insert(xpath, size);
            row["sizeOnly"] = json!(true);
        }
        if was_read {
            self.ctx
                .trace_blockers(id, &mut row, &mut self.trace_budget, &mut self.id_bytes);
            if self.ctx.local_proof(id).taints == Taint::ScrollContents
                && let Some(evidence) = visibility_evidence(self.ctx.elements[id].element)
            {
                row["contentVisibility"] = evidence;
            }
        }
        self.unresolved.push(row);
    }

    /// The size of an element whose position is not proven.
    fn size_only(&mut self, id: &str, was_read: bool) -> Option<Value> {
        let ctx = &mut self.ctx;
        ctx.independent_size(id)
            .or_else(|| ctx.control_height_size(id))
            .or_else(|| ctx.independent_row_resize(id))
            .or_else(|| ctx.grid_client_width(id))
            .or_else(|| ctx.moved_block_size(id))
            .or_else(|| {
                was_read
                    .then(|| ctx.independent_rect_size(id, &mut self.verify))
                    .flatten()
            })
    }
}
