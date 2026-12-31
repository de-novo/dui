//! Builds the index of a document's elements, boxes and query containers.

use super::{
    CascadeDecisions, animation,
    context::Context,
    controls,
    elements::{ElementEntry, MeasurementElements, horizontal_axis, literal_text},
    list_markers::{marker_content_may_override, marker_style_may_affect_geometry},
    proof::{LocalProof, Taint},
    query_containers::{
        container_rule_may_affect_layout, decided_query_containers, has_container_type_evidence,
        independent_query_containers, proven_inline_size_container_type, size_containment_excluded,
    },
    style_values::{inline_size_only, keyword_is_auto, style_value},
};
use dui_core::source_model as sm;
use dui_layout::{BoxNode, BoxTree, LayoutFacts};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn collect_elements<'a>(
    node: &'a sm::Node,
    parent: Option<&str>,
    inside_svg: bool,
    ctx: &mut MeasurementElements<'a>,
) -> bool {
    // Accumulate once, including across inline boundaries. A descendant with an
    // override is checked independently, and cannot make the parent proof stronger.
    if let sm::Node::Text(text) = node {
        return text.parts.iter().any(|part| match part {
            sm::Expr::Literal {
                value: Value::String(text),
            } => text.contains('\u{ad}'),
            sm::Expr::Literal {
                value: Value::Number(_) | Value::Bool(_),
            } => false,
            _ => true,
        });
    }
    if let sm::Node::Element(element) = node {
        let xpath = element
            .props
            .get("data-dui-execution-xpath")
            .and_then(|expr| {
                if let sm::Expr::Literal { value } = expr {
                    value.as_str().map(str::to_owned)
                } else {
                    None
                }
            });
        let has_text = node.children().iter().any(|child| {
            if let sm::Node::Text(text) = child {
                literal_text(&text.parts).is_none_or(|content| !content.trim().is_empty())
            } else {
                false
            }
        });
        if let Some(parent) = parent {
            ctx.children
                .entry(parent.to_owned())
                .or_default()
                .push(element.id.clone());
        }
        let child_inside_svg = inside_svg || element.tag.eq_ignore_ascii_case("svg");
        let mut manual_hyphen_possible = false;
        for child in node.children() {
            manual_hyphen_possible |=
                collect_elements(child, Some(&element.id), child_inside_svg, ctx);
        }
        ctx.elements.insert(
            element.id.clone(),
            ElementEntry {
                element,
                parent: parent.map(str::to_owned),
                xpath,
                inside_svg,
                has_text,
                manual_hyphen_possible,
            },
        );
        manual_hyphen_possible
    } else {
        let mut possible = !matches!(node, sm::Node::Fragment(_));
        for child in node.children() {
            possible |= collect_elements(child, parent, inside_svg, ctx);
        }
        possible
    }
}

pub(super) fn collect_boxes<'a>(
    node: &'a BoxNode,
    parent: Option<&str>,
    out: &mut BTreeMap<String, &'a BoxNode>,
    parents: &mut BTreeMap<String, String>,
) {
    out.entry(node.id.clone()).or_insert(node);
    if let Some(parent) = parent {
        parents.insert(node.id.clone(), parent.to_owned());
    }
    for child in &node.children {
        collect_boxes(child, Some(&node.id), out, parents);
    }
}

/// Only offer the layout engine axes with known containment semantics. The
/// engine must independently confirm that its intrinsic sizing pass succeeded.
pub fn measurement_elements<'a>(
    root: &'a sm::Node,
    cascade: Option<&sm::BuiltCssCascade>,
    decisions: Option<&CascadeDecisions<'_>>,
    execution_time: Option<&sm::ExecutionTimeEvidence>,
) -> MeasurementElements<'a> {
    use sm::StyleProperty as P;
    let mut index = MeasurementElements::default();
    collect_elements(root, None, false, &mut index);
    index.query_containers = decisions.map_or_else(
        || independent_query_containers(&index.elements, cascade),
        |decisions| decided_query_containers(&index.elements, &index.children, cascade, decisions),
    );
    // The expansion enumerates every undecided layout-affecting `@container`
    // rule and the elements it can reach. In that complete-cascade case a name does
    // not need a second layout guard: CSS Containment 3 §4.1 makes the name only a
    // query selector, while any geometry selected through that query is already the
    // rule evidence above. Without its decisions, or when sheet/query matching is
    // incomplete, the name must keep its conservative guard.
    index.container_query_effects_accounted = decisions.is_some()
        && cascade.is_some_and(|table| {
            table.unknown_sheets.is_empty()
                && !table
                    .match_limits
                    .iter()
                    .any(|limit| limit.starts_with("@container"))
        });
    for (id, entry) in &index.elements {
        let el = entry.element;
        if entry.inside_svg
            || !(inline_size_only(el) || proven_inline_size_container_type(el).is_some())
            || !matches!(style_value(el, P::Display), Some(sm::StyleValue::Keyword { value }) if value == "grid")
            || !keyword_is_auto(style_value(el, P::Width))
            || style_value(el, P::AspectRatio).is_some()
            || !horizontal_axis(&index.elements, id)
            || (has_container_type_evidence(el) && proven_inline_size_container_type(el).is_none())
            || el.unmodeled_style.iter().any(|s| {
                s.css_property.starts_with("contain-intrinsic-")
                    || (s.css_property == "contain" && !inline_size_only(el))
            })
            // The inline-size pass does not combine with these.
            || [
                P::Containment,
                P::ContentVisibility,
                P::ContainedIntrinsicWidth,
                P::ContainedIntrinsicHeight,
            ]
            .into_iter()
            .any(|property| style_value(el, property).is_some())
        {
            continue;
        }
        index.inline_containment.insert(id.clone());
    }
    index.animation_effects = index
        .elements
        .iter()
        .map(|(id, entry)| {
            (
                id.clone(),
                animation::animation_effect(entry.element, cascade, execution_time),
            )
        })
        .collect();
    if let Some(decisions) = decisions {
        index.quote_content_elements = decisions.possible_quote_content_elements.clone();
        index.quote_content_unknown = decisions.quote_content_unknown;
    } else {
        index.quote_content_unknown = true;
    }
    index
}

/// Postorder positive evidence for inherited `quotes`: whether generated quote
/// content can occur in each element subtree. Expansion supplies pseudo-element
/// evidence. A plain element `content` winner is conservative positive evidence;
/// it independently stays an unmodeled layout unknown, so precision there would
/// not unlock an additional proof.
pub(super) fn quote_content_subtree(
    elements: &BTreeMap<String, ElementEntry<'_>>,
    children: &BTreeMap<String, Vec<String>>,
    quote_content_elements: &BTreeSet<String>,
) -> BTreeMap<String, bool> {
    fn visit(
        id: &str,
        elements: &BTreeMap<String, ElementEntry<'_>>,
        children: &BTreeMap<String, Vec<String>>,
        quote_content_elements: &BTreeSet<String>,
        out: &mut BTreeMap<String, bool>,
    ) -> bool {
        if let Some(known) = out.get(id) {
            return *known;
        }
        let own = quote_content_elements.contains(id)
            || elements.get(id).is_some_and(|entry| {
                entry
                    .element
                    .unmodeled_style
                    .iter()
                    .any(|style| style.css_property == "content")
                    || entry
                        .element
                        .unresolved_style
                        .iter()
                        .any(|style| style.css_property.as_deref() == Some("content"))
            });
        let child_ids = children.get(id).cloned().unwrap_or_default();
        let child_positive = child_ids
            .iter()
            .any(|child| visit(child, elements, children, quote_content_elements, out));
        let positive = own || child_positive;
        out.insert(id.to_owned(), positive);
        positive
    }

    let mut out = BTreeMap::new();
    for id in elements.keys() {
        visit(id, elements, children, quote_content_elements, &mut out);
    }
    out
}

/// The owned part of the measurement context that both container widths and
/// script reads need. Element and box references are scoped to each borrow of
/// the page. Scroll verification may refine these proofs only after resuming.
pub struct LayoutProofs {
    marker_content_possible: bool,
    marker_style_may_affect_geometry: bool,
    placeholder_metrics_unknown: bool,
    container_query_names: Option<BTreeSet<String>>,
    size_containment_excluded: bool,
    local_proofs: BTreeMap<String, LocalProof>,
    unknowns: BTreeMap<String, (String, Taint)>,
    independent_grids: BTreeSet<String>,
    flow_rows: BTreeMap<String, usize>,
    no_effect_cache: BTreeMap<String, BTreeSet<String>>,
    quote_content_subtree: BTreeMap<String, bool>,
}

impl Context<'_> {
    pub(super) fn into_layout_proofs(self) -> LayoutProofs {
        LayoutProofs {
            marker_content_possible: self.marker_content_possible,
            marker_style_may_affect_geometry: self.marker_style_may_affect_geometry,
            placeholder_metrics_unknown: self.placeholder_metrics_unknown,
            container_query_names: self.container_query_names,
            size_containment_excluded: self.size_containment_excluded,
            local_proofs: self.local_proofs,
            unknowns: self.unknowns,
            independent_grids: self.independent_grids,
            flow_rows: self.flow_rows,
            no_effect_cache: self.no_effect_cache,
            quote_content_subtree: self.quote_content_subtree,
        }
    }
}

pub(super) fn measurement_context<'a>(
    index: MeasurementElements<'a>,
    tree: &'a BoxTree,
    facts: &'a LayoutFacts,
    estimated_advances_only: bool,
    cascade: Option<&sm::BuiltCssCascade>,
) -> Context<'a> {
    let prepared = index.proofs.is_some();
    let proofs = index.proofs.unwrap_or_else(|| LayoutProofs {
        marker_content_possible: marker_content_may_override(cascade),
        marker_style_may_affect_geometry: marker_style_may_affect_geometry(cascade),
        placeholder_metrics_unknown: controls::placeholder_metrics_unknown(cascade),
        container_query_names: cascade.and_then(|table| {
            table.unknown_sheets.is_empty().then(|| {
                table
                    .rules
                    .iter()
                    .filter(|rule| container_rule_may_affect_layout(rule))
                    .flat_map(|rule| rule.containers.iter())
                    .filter_map(|condition| condition.name.clone())
                    .collect()
            })
        }),
        size_containment_excluded: size_containment_excluded(cascade),
        local_proofs: BTreeMap::new(),
        unknowns: BTreeMap::new(),
        independent_grids: BTreeSet::new(),
        flow_rows: BTreeMap::new(),
        no_effect_cache: BTreeMap::new(),
        quote_content_subtree: BTreeMap::new(),
    });
    let mut ctx = Context {
        elements: index.elements,
        children: index.children,
        ancestry: Default::default(),
        shifts: Default::default(),
        holders: Default::default(),
        boxes: BTreeMap::new(),
        box_parents: BTreeMap::new(),
        text_fits: Default::default(),
        contained_texts: Default::default(),
        facts,
        estimated_advances_only,
        marker_content_possible: proofs.marker_content_possible,
        marker_style_may_affect_geometry: proofs.marker_style_may_affect_geometry,
        placeholder_metrics_unknown: proofs.placeholder_metrics_unknown,
        animation_effects: index.animation_effects,
        quote_content_elements: index.quote_content_elements,
        quote_content_unknown: index.quote_content_unknown,
        quote_content_subtree: proofs.quote_content_subtree,
        container_query_effects_accounted: index.container_query_effects_accounted,
        container_query_names: proofs.container_query_names,
        size_containment_excluded: proofs.size_containment_excluded,
        query_containers: index.query_containers,
        local_proofs: proofs.local_proofs,
        unknowns: proofs.unknowns,
        independent_grids: proofs.independent_grids,
        flow_rows: proofs.flow_rows,
        no_effect_cache: proofs.no_effect_cache,
        proofs: BTreeMap::new(),
    };
    collect_boxes(&tree.root, None, &mut ctx.boxes, &mut ctx.box_parents);
    if prepared {
        return ctx;
    }
    if !ctx.quote_content_unknown {
        ctx.quote_content_subtree =
            quote_content_subtree(&ctx.elements, &ctx.children, &ctx.quote_content_elements);
    }
    ctx.collect_unknowns();
    if !ctx.unknowns.is_empty() {
        ctx.independent_grids = ctx
            .elements
            .keys()
            .filter(|id| ctx.independent_grid(id))
            .cloned()
            .collect();
        ctx.recheck_grid_dependents();
        ctx.flow_rows = ctx.ordered_flow_rows();
    }
    ctx
}
