//! The state of a container condition for one element.

use super::content_width::proven_container_content_width;
use super::establishment::{
    ContainerResolution, display_supports_inline_size_containment_proof,
    query_container_resolution, query_length_px,
};
use super::layout_evidence::proven_root_font_size;
use super::size::{
    CONTAINER_EVAL_DEPTH, CONTAINER_RESOLUTION_CACHE, container_condition_requires_size,
    container_side_decision,
};
use crate::cascade::element_ctx::ElementCascadeCtx;
use crate::cascade::element_tree::ElementTree;
use crate::cascade::evidence::{Decision, Tri, WritingProof};
use crate::cascade::report::BuiltCssUndecidedContainerRule;
use crate::cascade::rule_lookup::exact_rule_ids;
use crate::cascade::rule_state::rule_state;
use crate::cascade::writing_proof::writing_proof;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::cascade) struct ContainerConditionEvidence {
    pub(in crate::cascade) state: Tri,
    pub(in crate::cascade) reasons: Vec<String>,
    waiting_containers: BTreeSet<usize>,
}

impl ContainerConditionEvidence {
    pub(in crate::cascade) fn new(state: Tri, reasons: Vec<String>) -> Self {
        Self {
            state,
            reasons,
            waiting_containers: BTreeSet::new(),
        }
    }
}

fn container_logic_needs_width(logic: &sm::BuiltCssContainerLogic) -> bool {
    match logic {
        sm::BuiltCssContainerLogic::Width { .. } => true,
        sm::BuiltCssContainerLogic::Unsupported { .. } => false,
        sm::BuiltCssContainerLogic::Not { query } => container_logic_needs_width(query),
        sm::BuiltCssContainerLogic::And { queries }
        | sm::BuiltCssContainerLogic::Or { queries } => {
            queries.iter().any(container_logic_needs_width)
        }
    }
}

fn container_width_bounds_state(
    min_width: Option<&sm::Length>,
    min_width_exclusive: bool,
    max_width: Option<&sm::Length>,
    max_width_exclusive: bool,
    width: f64,
    root_font_size: Option<f64>,
    viewport: Option<Viewport>,
) -> (Tri, Vec<String>) {
    let mut state = Tri::Yes;
    let mut reasons = Vec::new();
    for (bound, exclusive, is_min) in [
        (min_width, min_width_exclusive, true),
        (max_width, max_width_exclusive, false),
    ] {
        let Some(length) = bound else {
            continue;
        };
        match query_length_px(length, root_font_size, viewport) {
            Some(px) => {
                let matches = if is_min {
                    if exclusive { width > px } else { width >= px }
                } else if exclusive {
                    width < px
                } else {
                    width <= px
                };
                state = state.and(if matches { Tri::Yes } else { Tri::No });
            }
            None => {
                state = state.and(Tri::Maybe);
                reasons.push("container query width unit is not compile-time evidence".into());
            }
        }
    }
    (state, reasons)
}

fn container_logic_state(
    logic: &sm::BuiltCssContainerLogic,
    width: f64,
    root_font_size: Option<f64>,
    viewport: Option<Viewport>,
) -> (Tri, Vec<String>) {
    match logic {
        sm::BuiltCssContainerLogic::Width {
            min_width,
            min_width_exclusive,
            max_width,
            max_width_exclusive,
            ..
        } => container_width_bounds_state(
            min_width.as_ref(),
            *min_width_exclusive,
            max_width.as_ref(),
            *max_width_exclusive,
            width,
            root_font_size,
            viewport,
        ),
        sm::BuiltCssContainerLogic::Unsupported { reason } => (
            Tri::Maybe,
            vec![format!("unsupported container query evidence: {reason}")],
        ),
        sm::BuiltCssContainerLogic::Not { query } => {
            let (state, reasons) = container_logic_state(query, width, root_font_size, viewport);
            (state.not(), reasons)
        }
        sm::BuiltCssContainerLogic::And { queries } => {
            let mut state = Tri::Yes;
            let mut reasons = Vec::new();
            for query in queries {
                let (next, next_reasons) =
                    container_logic_state(query, width, root_font_size, viewport);
                state = state.and(next);
                reasons.extend(next_reasons);
            }
            (state, reasons)
        }
        sm::BuiltCssContainerLogic::Or { queries } => {
            let mut state = Tri::No;
            let mut reasons = Vec::new();
            for query in queries {
                let (next, next_reasons) =
                    container_logic_state(query, width, root_font_size, viewport);
                state = state.or(next);
                reasons.extend(next_reasons);
            }
            (state, reasons)
        }
    }
}

/// Evaluate one `@container` size condition for one element. CSS Containment 3 §4.4: with
/// no eligible query container the query never matches, and otherwise every size feature
/// compares against the container's content-box measured in the axis the feature names.
pub(in crate::cascade) fn container_condition_state(
    condition: &sm::BuiltCssContainerCondition,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> ContainerConditionEvidence {
    let mut reasons = Vec::new();
    if CONTAINER_EVAL_DEPTH.with(|depth| depth.get()) >= 8 {
        return ContainerConditionEvidence::new(
            Tri::Maybe,
            vec!["container query evidence depends on nested container query evidence".into()],
        );
    }
    struct DepthGuard;
    impl DepthGuard {
        fn enter() -> Self {
            CONTAINER_EVAL_DEPTH.with(|depth| depth.set(depth.get() + 1));
            DepthGuard
        }
    }
    impl Drop for DepthGuard {
        fn drop(&mut self) {
            CONTAINER_EVAL_DEPTH.with(|depth| depth.set(depth.get() - 1));
        }
    }
    let _guard = DepthGuard::enter();
    let requires_size = container_condition_requires_size(condition);
    let resolution_key = (
        tree.evaluation_scope,
        element,
        condition.name.clone(),
        requires_size,
    );
    let resolution = if let Some(cached) =
        CONTAINER_RESOLUTION_CACHE.with(|cache| cache.borrow().get(&resolution_key).copied())
    {
        match cached {
            Tri::Yes => {
                // Cached yes cannot reconstruct which ancestor, so recompute the walk; the
                // per-property decisions are cached and make this cheap.
                query_container_resolution(
                    table,
                    tree,
                    element,
                    condition.name.as_deref(),
                    requires_size,
                    viewport,
                    color_scheme,
                )
            }
            Tri::No => ContainerResolution::Missing,
            Tri::Maybe => ContainerResolution::Unknown,
        }
    } else {
        let resolution = query_container_resolution(
            table,
            tree,
            element,
            condition.name.as_deref(),
            requires_size,
            viewport,
            color_scheme,
        );
        let tri = match resolution {
            ContainerResolution::Found(_) => Tri::Yes,
            ContainerResolution::Missing => Tri::No,
            ContainerResolution::Unknown => Tri::Maybe,
        };
        CONTAINER_RESOLUTION_CACHE.with(|cache| {
            cache.borrow_mut().insert(resolution_key, tri);
        });
        resolution
    };
    match resolution {
        ContainerResolution::Missing => ContainerConditionEvidence::new(Tri::No, reasons),
        ContainerResolution::Unknown => {
            reasons.push("eligibility of an ancestor as query container is unproven".into());
            ContainerConditionEvidence::new(Tri::Maybe, reasons)
        }
        ContainerResolution::Found(container) => {
            let mut waiting_containers = BTreeSet::new();
            // Size features measure the container's principal box. `display: none` and
            // `display: contents` do not generate one; the element still selects the
            // query, so evaluation is unknown rather than skipping to an outer container
            // (CSS Containment 3 §4.4, WPT size-container-no-principal-box).
            match container_side_decision(table, tree, container, "display", viewport, color_scheme)
            {
                Decision::Winner {
                    value: sm::StyleValue::Keyword { value },
                    ..
                } if matches!(value.as_str(), "none" | "contents") => {
                    return ContainerConditionEvidence::new(
                        Tri::Maybe,
                        vec!["query container has no principal box for a size query".into()],
                    );
                }
                Decision::Winner {
                    value: sm::StyleValue::Keyword { value },
                    ..
                } if !display_supports_inline_size_containment_proof(&value)
                    || tree.element(container).svg_namespace =>
                {
                    return ContainerConditionEvidence::new(
                        Tri::Maybe,
                        vec![
                            "inline-size containment cannot apply to the query container box"
                                .into(),
                        ],
                    );
                }
                Decision::Winner {
                    value: sm::StyleValue::Keyword { .. },
                    ..
                } => {}
                Decision::Winner { .. } | Decision::Absent | Decision::Unresolved { .. } => {
                    return ContainerConditionEvidence::new(
                        Tri::Maybe,
                        vec!["query container display is unproven".into()],
                    );
                }
            }
            let mut state = Tri::Yes;
            let needs_width = condition.min_width.is_some()
                || condition.max_width.is_some()
                || condition
                    .logic
                    .as_ref()
                    .is_some_and(container_logic_needs_width);
            if needs_width {
                let direction_rule_ids = exact_rule_ids(table, tree.table_identity, "direction")
                    .iter()
                    .cloned()
                    .collect();
                let writing_mode_rule_ids =
                    exact_rule_ids(table, tree.table_identity, "writing-mode")
                        .iter()
                        .cloned()
                        .collect();
                match writing_proof(
                    ElementCascadeCtx {
                        table,
                        tree,
                        element: container,
                        viewport,
                        color_scheme,
                    },
                    direction_rule_ids,
                    writing_mode_rule_ids,
                    true,
                ) {
                    // A horizontal container's inline size is its width in either
                    // direction (CSS Writing Modes 4 §6.1).
                    WritingProof::Proven(mode) if mode.horizontal() => {}
                    WritingProof::Proven(_) => {
                        return ContainerConditionEvidence::new(
                            Tri::Maybe,
                            vec![
                                "container query width requires a proven horizontal writing mode"
                                    .into(),
                            ],
                        );
                    }
                    WritingProof::Unknown => {
                        return ContainerConditionEvidence::new(
                            Tri::Maybe,
                            vec!["document writing mode or direction is unproven".into()],
                        );
                    }
                }
            }
            if needs_width {
                let root_font_size = proven_root_font_size(table, tree, viewport, color_scheme);
                let width = tree
                    .container_inline_sizes
                    .get(&container)
                    .copied()
                    .or_else(|| {
                        proven_container_content_width(
                            table,
                            tree,
                            container,
                            root_font_size,
                            viewport,
                            color_scheme,
                        )
                    });
                match width {
                    Some(width) => {
                        if let Some(logic) = &condition.logic {
                            let (logic_state, logic_reasons) =
                                container_logic_state(logic, width, root_font_size, viewport);
                            state = state.and(logic_state);
                            reasons.extend(logic_reasons);
                        } else {
                            let (bounds_state, bounds_reasons) = container_width_bounds_state(
                                condition.min_width.as_ref(),
                                false,
                                condition.max_width.as_ref(),
                                false,
                                width,
                                root_font_size,
                                viewport,
                            );
                            state = state.and(bounds_state);
                            reasons.extend(bounds_reasons);
                        }
                    }
                    None => {
                        state = Tri::Maybe;
                        waiting_containers.insert(container);
                        reasons.push(
                            "query container content-box inline size is not compile-time proven"
                                .into(),
                        );
                    }
                }
            }
            if condition.logic.is_none() {
                for unsupported in &condition.unsupported {
                    state = state.and(Tri::Maybe);
                    reasons.push(format!(
                        "unsupported container query evidence: {unsupported}"
                    ));
                }
            }
            ContainerConditionEvidence {
                state,
                reasons,
                waiting_containers,
            }
        }
    }
}

fn rule_can_affect_layout(rule: &sm::BuiltCssRule) -> bool {
    rule.declarations.iter().any(|declaration| {
        !dui_css::property_effects::visibility_declaration_is_paint_only(declaration)
            && dui_css::property_effects::classify(&declaration.css_property).affects_layout
    })
}

/// Record only the evidence layout needs: rules that are still possible for an element,
/// carry a container condition, and can affect geometry. Decided yes/no rules need no
/// containment guard. A rule whose selector is also unknown stays undecided, which is
/// conservative but exactly matches the layout guard's contract.
pub(in crate::cascade) fn collect_undecided_container_rules(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> BTreeMap<String, Vec<BuiltCssUndecidedContainerRule>> {
    let mut ids_by_index = vec![None; tree.elements.len()];
    for (id, index) in &tree.by_id {
        ids_by_index[*index] = Some(id.as_str());
    }
    let mut out = BTreeMap::new();
    for (element_id, element_index) in &tree.by_id {
        let mut undecided = Vec::new();
        for (rule_index, rule) in table.rules.iter().enumerate() {
            if rule.containers.is_empty() || !rule_can_affect_layout(rule) {
                continue;
            }
            let (state, reasons) = rule_state(
                rule,
                rule_index,
                table,
                tree,
                *element_index,
                viewport,
                color_scheme,
            );
            if state != Tri::Maybe {
                continue;
            }
            let mut waiting = BTreeSet::new();
            for condition in &rule.containers {
                let evidence = container_condition_state(
                    condition,
                    table,
                    tree,
                    *element_index,
                    viewport,
                    color_scheme,
                );
                waiting.extend(evidence.waiting_containers);
            }
            undecided.push(BuiltCssUndecidedContainerRule {
                rule_id: rule.id.clone(),
                reasons,
                waiting_container_ids: waiting
                    .into_iter()
                    .filter_map(|index| ids_by_index.get(index).copied().flatten())
                    .map(str::to_owned)
                    .collect(),
            });
        }
        if !undecided.is_empty() {
            out.insert(element_id.clone(), undecided);
        }
    }
    out
}
