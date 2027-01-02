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
use crate::cascade::element_ctx::{CascadePass, ElementCascadeCtx};
use crate::cascade::evidence::{Decision, Tri, WritingProof};
use crate::cascade::report::BuiltCssUndecidedContainerRule;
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

    fn undecided(reason: &str) -> Self {
        Self::new(Tri::Maybe, vec![reason.to_owned()])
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

/// The size a condition compares its lengths with.
#[derive(Clone, Copy)]
struct ContainerSize {
    width: f64,
    root_font_size: Option<f64>,
    viewport: Option<Viewport>,
}

/// A `min-width` or `max-width` a condition names.
#[derive(Clone, Copy)]
struct WidthBound<'a> {
    length: Option<&'a sm::Length>,
    exclusive: bool,
}

impl ContainerSize {
    fn within(self, min: WidthBound<'_>, max: WidthBound<'_>) -> (Tri, Vec<String>) {
        let mut state = Tri::Yes;
        let mut reasons = Vec::new();
        for (bound, is_min) in [(min, true), (max, false)] {
            let Some(length) = bound.length else {
                continue;
            };
            let Some(px) = query_length_px(length, self.root_font_size, self.viewport) else {
                state = state.and(Tri::Maybe);
                reasons.push("container query width unit is not compile-time evidence".into());
                continue;
            };
            let holds = match (is_min, bound.exclusive) {
                (true, true) => self.width > px,
                (true, false) => self.width >= px,
                (false, true) => self.width < px,
                (false, false) => self.width <= px,
            };
            state = state.and(if holds { Tri::Yes } else { Tri::No });
        }
        (state, reasons)
    }

    fn satisfies(self, logic: &sm::BuiltCssContainerLogic) -> (Tri, Vec<String>) {
        let joined = |queries: &[sm::BuiltCssContainerLogic], start, join: fn(Tri, Tri) -> Tri| {
            let mut state = start;
            let mut reasons = Vec::new();
            for query in queries {
                let (next, next_reasons) = self.satisfies(query);
                state = join(state, next);
                reasons.extend(next_reasons);
            }
            (state, reasons)
        };
        match logic {
            sm::BuiltCssContainerLogic::Width {
                min_width,
                min_width_exclusive,
                max_width,
                max_width_exclusive,
                ..
            } => self.within(
                WidthBound {
                    length: min_width.as_ref(),
                    exclusive: *min_width_exclusive,
                },
                WidthBound {
                    length: max_width.as_ref(),
                    exclusive: *max_width_exclusive,
                },
            ),
            sm::BuiltCssContainerLogic::Unsupported { reason } => (
                Tri::Maybe,
                vec![format!("unsupported container query evidence: {reason}")],
            ),
            sm::BuiltCssContainerLogic::Not { query } => {
                let (state, reasons) = self.satisfies(query);
                (state.not(), reasons)
            }
            sm::BuiltCssContainerLogic::And { queries } => joined(queries, Tri::Yes, Tri::and),
            sm::BuiltCssContainerLogic::Or { queries } => joined(queries, Tri::No, Tri::or),
        }
    }
}

/// Counts the container conditions that are being evaluated inside each other.
struct NestedEvaluation;

impl NestedEvaluation {
    fn enter() -> Option<Self> {
        CONTAINER_EVAL_DEPTH.with(|depth| {
            (depth.get() < 8).then(|| {
                depth.set(depth.get() + 1);
                Self
            })
        })
    }
}

impl Drop for NestedEvaluation {
    fn drop(&mut self) {
        CONTAINER_EVAL_DEPTH.with(|depth| depth.set(depth.get() - 1));
    }
}

impl ElementCascadeCtx<'_> {
    /// Evaluate one `@container` size condition for one element. CSS Containment 3 §4.4: with
    /// no eligible query container the query never matches, and otherwise every size feature
    /// compares against the container's content-box measured in the axis the feature names.
    pub(in crate::cascade) fn container_condition_state(
        self,
        condition: &sm::BuiltCssContainerCondition,
    ) -> ContainerConditionEvidence {
        let Some(_nested) = NestedEvaluation::enter() else {
            return ContainerConditionEvidence::undecided(
                "container query evidence depends on nested container query evidence",
            );
        };
        match cached_resolution(condition, self) {
            ContainerResolution::Missing => ContainerConditionEvidence::new(Tri::No, Vec::new()),
            ContainerResolution::Unknown => ContainerConditionEvidence::undecided(
                "eligibility of an ancestor as query container is unproven",
            ),
            ContainerResolution::Found(container) => {
                container_size_state(condition, self, container)
            }
        }
    }
}

/// The container the condition queries.
fn cached_resolution(
    condition: &sm::BuiltCssContainerCondition,
    ctx: ElementCascadeCtx<'_>,
) -> ContainerResolution {
    let requires_size = container_condition_requires_size(condition);
    let key = (
        ctx.tree.evaluation_scope,
        ctx.element,
        condition.name.clone(),
        requires_size,
    );
    let cached = CONTAINER_RESOLUTION_CACHE.with(|cache| cache.borrow().get(&key).copied());
    match cached {
        Some(Tri::No) => return ContainerResolution::Missing,
        Some(Tri::Maybe) => return ContainerResolution::Unknown,
        // Cached yes cannot reconstruct which ancestor, so recompute the walk; the
        // per-property decisions are cached and make this cheap.
        Some(Tri::Yes) | None => {}
    }
    let resolution = query_container_resolution(ctx, condition.name.as_deref(), requires_size);
    if cached.is_none() {
        let found = match resolution {
            ContainerResolution::Found(_) => Tri::Yes,
            ContainerResolution::Missing => Tri::No,
            ContainerResolution::Unknown => Tri::Maybe,
        };
        CONTAINER_RESOLUTION_CACHE.with(|cache| cache.borrow_mut().insert(key, found));
    }
    resolution
}

fn container_size_state(
    condition: &sm::BuiltCssContainerCondition,
    ctx: ElementCascadeCtx<'_>,
    container: usize,
) -> ContainerConditionEvidence {
    if let Some(reason) = unmeasurable_box(ctx.at(container)) {
        return ContainerConditionEvidence::undecided(reason);
    }
    let needs_width = condition.min_width.is_some()
        || condition.max_width.is_some()
        || condition
            .logic
            .as_ref()
            .is_some_and(container_logic_needs_width);
    let mut evidence = if needs_width {
        match writing_proof(ctx.at(container), true) {
            // A horizontal container's inline size is its width in either
            // direction (CSS Writing Modes 4 §6.1).
            WritingProof::Proven(mode) if mode.horizontal() => {
                container_width_state(condition, ctx, container)
            }
            WritingProof::Proven(_) => {
                return ContainerConditionEvidence::undecided(
                    "container query width requires a proven horizontal writing mode",
                );
            }
            WritingProof::Unknown => {
                return ContainerConditionEvidence::undecided(
                    "document writing mode or direction is unproven",
                );
            }
        }
    } else {
        ContainerConditionEvidence::new(Tri::Yes, Vec::new())
    };
    if condition.logic.is_none() {
        for unsupported in &condition.unsupported {
            evidence.state = evidence.state.and(Tri::Maybe);
            evidence.reasons.push(format!(
                "unsupported container query evidence: {unsupported}"
            ));
        }
    }
    evidence
}

/// Why the container has no principal box a size query can measure. `display: none` and
/// `display: contents` do not generate one; the element still selects the query, so
/// evaluation is unknown rather than skipping to an outer container
/// (CSS Containment 3 §4.4, WPT size-container-no-principal-box).
fn unmeasurable_box(container: ElementCascadeCtx<'_>) -> Option<&'static str> {
    let Decision::Winner {
        value: sm::StyleValue::Keyword { value: display },
        ..
    } = container_side_decision(container, "display")
    else {
        return Some("query container display is unproven");
    };
    if matches!(display.as_str(), "none" | "contents") {
        return Some("query container has no principal box for a size query");
    }
    let contains_size = display_supports_inline_size_containment_proof(&display)
        && !container.tree.element(container.element).namespace.is_svg();
    (!contains_size).then_some("inline-size containment cannot apply to the query container box")
}

/// The reason of a value that waits for the width of a query container.
pub const UNPROVEN_CONTAINER_WIDTH: &str =
    "query container content-box inline size is not compile-time proven";

fn container_width_state(
    condition: &sm::BuiltCssContainerCondition,
    ctx: ElementCascadeCtx<'_>,
    container: usize,
) -> ContainerConditionEvidence {
    let root_font_size = proven_root_font_size(ctx.table, ctx.tree, ctx.viewport, ctx.color_scheme);
    let measured = ctx.tree.container_inline_sizes.get(&container).copied();
    let Some(width) =
        measured.or_else(|| proven_container_content_width(ctx.at(container), root_font_size))
    else {
        let mut waiting = ContainerConditionEvidence::undecided(UNPROVEN_CONTAINER_WIDTH);
        waiting.waiting_containers.insert(container);
        return waiting;
    };
    let size = ContainerSize {
        width,
        root_font_size,
        viewport: ctx.tree.length_viewport(ctx.viewport),
    };
    let inclusive = |length| WidthBound {
        length,
        exclusive: false,
    };
    let (state, reasons) = match &condition.logic {
        Some(logic) => size.satisfies(logic),
        None => size.within(
            inclusive(condition.min_width.as_ref()),
            inclusive(condition.max_width.as_ref()),
        ),
    };
    ContainerConditionEvidence::new(state, reasons)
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
    pass: CascadePass<'_>,
) -> BTreeMap<String, Vec<BuiltCssUndecidedContainerRule>> {
    let tree = pass.tree;
    let mut ids_by_index = vec![None; tree.elements.len()];
    for (id, index) in &tree.by_id {
        ids_by_index[*index] = Some(id.as_str());
    }
    let mut out = BTreeMap::new();
    for (element_id, element_index) in &tree.by_id {
        let mut undecided = Vec::new();
        let ctx = pass.at(*element_index);
        for (rule_index, rule) in pass.table.rules.iter().enumerate() {
            if rule.containers.is_empty() || !rule_can_affect_layout(rule) {
                continue;
            }
            let (state, reasons) = rule_state(rule, rule_index, ctx);
            if state != Tri::Maybe {
                continue;
            }
            let mut waiting = BTreeSet::new();
            for condition in &rule.containers {
                let evidence = ctx.container_condition_state(condition);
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
