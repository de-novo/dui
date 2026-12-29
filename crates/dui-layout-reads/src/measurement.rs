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
use dui_layout::{BoxNode, BoxTree, LayoutFacts};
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
/// (#1203). `verify` states whether a wrapped text keeps its lines in a box.
pub fn measurement_boxes_with_invariance(
    index: MeasurementElements<'_>,
    inputs: &MeasurementInputs<'_>,
    mut verify: impl FnMut(&str, &BoxNode, bool) -> bool,
) -> (Map<String, Value>, Vec<Value>, Value) {
    let mut first = Measurement::of(index, inputs, &mut verify);
    let sections = first.ctx.sections(inputs.tree);
    first.answer_all();
    for row in &mut first.unresolved {
        let id = row["xpath"].as_str().and_then(|path| first.ids.get(path));
        if let Some(why) = id.and_then(|id| sections.others.get(id))
            && let Some(reasons) = row["reasons"].as_array_mut()
        {
            reasons.push(json!(why));
        }
    }
    let invariance = build_invariance(
        first.contained_subtrees,
        inputs.cascade,
        inputs.empty_cascade_complete,
        first.ctx.elements.values().map(|entry| entry.element),
    )
    .to_json();
    let (mut boxes, unresolved) = (first.boxes, first.unresolved);
    if !sections.near.is_empty() {
        let elements = MeasurementElements::of(first.ctx);
        for (xpath, later) in boxes_after_the_first_frame(&elements, inputs, sections.near, verify)
        {
            let entry = boxes.entry(xpath).or_insert_with(|| json!({}));
            if entry["hidden"] != true && !entry["x"].is_number() {
                entry["afterFrame"] = later;
            }
        }
    }
    (boxes, unresolved, invariance)
}

/// The rectangles that are proven once the contents of the sections in `near` are laid out.
fn boxes_after_the_first_frame(
    elements: &MeasurementElements<'_>,
    inputs: &MeasurementInputs<'_>,
    mut near: BTreeSet<String>,
    mut verify: impl FnMut(&str, &BoxNode, bool) -> bool,
) -> Vec<(String, Value)> {
    // A section is near only where its own start is proven. One that is not can move the
    // sections after it, so they are asked again without it.
    while !near.is_empty() {
        let mut later = Measurement::of(elements.showing(&near), inputs, &mut verify);
        let count = near.len();
        near.retain(|id| later.ctx.proof(id) == Proof::Proven);
        if near.len() == count {
            later.answer_all();
            let rectangles = later.boxes.into_iter().filter_map(|(xpath, value)| {
                let whole = value["x"].is_number() && value["sizeOnly"] != true;
                whole.then(|| (xpath, rectangle_only(value)))
            });
            return rectangles.collect();
        }
    }
    Vec::new()
}

/// What an observer of intersections reads of a box.
fn rectangle_only(mut value: Value) -> Value {
    const READ: [&str; 13] = [
        "x",
        "y",
        "width",
        "height",
        "visualX",
        "visualY",
        "visualWidth",
        "visualHeight",
        "visualStatus",
        "visualRectRequired",
        "viewportAnchored",
        "insideScrollport",
        "inline",
    ];
    if let Some(fields) = value.as_object_mut() {
        fields.retain(|name, _| READ.contains(&name.as_str()));
    }
    value
}

struct Measurement<'a, F> {
    ctx: Context<'a>,
    /// Element ids by xpath.
    ids: BTreeMap<String, String>,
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

impl<'a, F: FnMut(&str, &BoxNode, bool) -> bool> Measurement<'a, F> {
    fn of(index: MeasurementElements<'a>, inputs: &'a MeasurementInputs<'a>, verify: F) -> Self {
        let mut ctx = measurement_context(
            index,
            inputs.tree,
            inputs.facts,
            inputs.estimated_advances_only,
            inputs.cascade,
        );
        let flow_boxes = ctx.verify_scroll_flows();
        let ids = ctx.elements.iter();
        let ids = ids.filter_map(|(id, entry)| Some((entry.xpath.clone()?, id.clone())));
        Self {
            ids: ids.collect(),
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
        }
    }

    fn answer_all(&mut self) {
        let elements = self.ctx.elements.iter();
        let ids = elements
            .filter_map(|(id, entry)| entry.xpath.clone().map(|xpath| (id.clone(), xpath)))
            .collect::<Vec<_>>();
        for (id, xpath) in ids {
            if !self.boxes.contains_key(&xpath) {
                self.answer(&id, xpath);
            }
        }
    }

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
