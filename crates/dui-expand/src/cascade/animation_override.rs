//! Whether an animation may override a property on an element.

use super::animation_values::{
    FullRank, animation_candidate_rule_ids, animation_declaration_property,
    animation_rule_ranked_values, animation_shorthand_reset_longhand, inline_animation_full_rank,
    merge_animation_names,
};
use super::cache::{ANIMATION_OVERRIDE_CACHE, uniform_shorthand_parts};
use super::custom_properties::{Substitution, substitute_vars};
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::{
    AnimationLookup, AnimationOverrideEvidence, Decision, Tri, WritingProof, unresolved_decision,
};
use super::identity::next_evaluation_scope;
use super::logical_competitors::{
    logical_competitors, logical_competitors_in, writing_independent_competitors,
};
use super::property_names::canonical_animation_property;
use super::rule_lookup::rule_index_by_id;
use super::rule_state::rule_state_uncached;
use super::writing_proof::writing_proof;
use crate::cascade::writing_mode;
use dui_core::source_model as sm;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

fn unresolved_intersection_observer_measurement(tree: &ElementTree, element: usize) -> bool {
    let record = tree.element(element);
    let measurement = record.attrs.get("data-dui-measurement");
    let reads = record.attrs.get("data-dui-measurement-reads");
    measurement.is_some_and(|value| value == "unresolved")
        && reads.is_some_and(|value| {
            value
                .split(|c: char| c == ',' || c.is_ascii_whitespace())
                .any(|part| part == "IntersectionObserver")
        })
}

fn keyframes_override_evidence(
    table: &sm::BuiltCssCascade,
    names: &BTreeSet<String>,
) -> AnimationOverrideEvidence {
    let mut properties = BTreeSet::new();
    for name in names {
        let entries = table
            .keyframes
            .iter()
            .filter(|keyframes| keyframes.name == *name)
            .collect::<Vec<_>>();
        if entries.is_empty() {
            // CSS Animations 1 §4.1: with no matching keyframes rule the animation does
            // not execute, so it overrides nothing. Absence is evidence only when the
            // cascade is complete; an unreadable sheet could still carry the rule.
            if table.unknown_sheets.is_empty() {
                continue;
            }
            return AnimationOverrideEvidence::All;
        }
        for keyframes in entries {
            if keyframes.properties_unknown {
                return AnimationOverrideEvidence::All;
            }
            properties.extend(keyframes.properties.iter().cloned());
        }
    }
    if properties.is_empty() {
        AnimationOverrideEvidence::None
    } else {
        AnimationOverrideEvidence::Properties(properties)
    }
}

/// CSS Animations 1 §4: active duration is duration times iteration count,
/// shifted by delay. A shorthand item is inert after that end only when its fill mode does
/// not retain the final or initial keyframe. `quiet_ms` is the proven minimum age of every
/// animation in the measured state: effects start only when an input the style system
/// reads changes, and the capture follows a quiet window of at least that length.
fn finished_without_effect(
    timing: &dui_css::animation::SingleAnimationTiming,
    quiet_ms: u64,
) -> bool {
    use dui_css::animation::{AnimationFillMode, AnimationIterationCount, AnimationPlayState};
    if !timing.document_timeline || timing.play_state == AnimationPlayState::Paused {
        return false;
    }
    let AnimationIterationCount::Finite(count) = timing.iteration_count else {
        return false;
    };
    let end_ms = timing.delay_ms + timing.duration_ms * count;
    end_ms <= quiet_ms as f64 + 1e-6
        && matches!(
            timing.fill_mode,
            AnimationFillMode::None | AnimationFillMode::Backwards
        )
}

/// Conservative settled-execution proof. Every potentially applying animation
/// declaration must prove that no animation effect exists at the settled document-clock
/// time. The candidate values are a superset of what can win the cascade, so the proof
/// takes the worst case of every candidate plus each longhand's initial value: the true
/// computed value is one of them. Mixed shorthand and timing longhand competition,
/// unknown sheets, inline animation evidence, an unresolved variable, an unparsed value,
/// a paused or infinite or non-document-timeline candidate, or a fill mode that retains
/// a value all keep the existing override evidence rather than guessing the winner.
fn animations_finished_without_effect(
    values: &[(String, Option<String>)],
    ctx: ElementCascadeCtx<'_>,
) -> bool {
    use dui_css::animation::{AnimationTimings, animation_shorthand_timings};
    let Some(quiet_ms) = ctx.tree.execution_quiet_ms else {
        return false;
    };
    if !ctx.table.unknown_sheets.is_empty()
        || ctx.tree.element(ctx.element).inline_possible.style
        || values.is_empty()
    {
        return false;
    }
    let mut shorthand_items = Vec::new();
    let mut has_shorthand = false;
    let mut longhands = LonghandTimings::initial();
    for (property, raw) in values {
        let Some(text) = raw
            .as_deref()
            .and_then(|raw| animation_value_text(raw, ctx))
        else {
            return false;
        };
        match property.strip_prefix("-webkit-").unwrap_or(property) {
            "animation" => {
                has_shorthand = true;
                let AnimationTimings::Items(items) = animation_shorthand_timings(&text) else {
                    return false;
                };
                shorthand_items.extend(items);
            }
            longhand => {
                if longhands.add(longhand, &text).is_none() {
                    return false;
                }
            }
        }
    }
    if has_shorthand {
        // A shorthand resets every longhand at its own cascade position while a competing
        // longhand can still win its own property. That interaction is full cascade order,
        // which this proof does not reconstruct.
        return !longhands.declared
            && shorthand_items
                .iter()
                .all(|timing| timing.name.is_none() || finished_without_effect(timing, quiet_ms));
    }
    longhands.finished_without_effect(quiet_ms)
}

/// An animation declaration's value with its custom properties resolved, when they are proven.
fn animation_value_text<'v>(raw: &'v str, ctx: ElementCascadeCtx<'_>) -> Option<Cow<'v, str>> {
    if !raw.to_ascii_lowercase().contains("var(") {
        return Some(Cow::Borrowed(raw));
    }
    match substitute_vars(raw, ctx, &mut BTreeSet::new(), 0) {
        Substitution::Value { text, .. } => Some(Cow::Owned(text)),
        Substitution::Invalid | Substitution::Unknown => None,
    }
}

/// The worst case of every candidate of the animation longhands.
struct LonghandTimings {
    /// Whether a longhand that decides about an effect is declared at all.
    declared: bool,
    names_keyframes: bool,
    duration_ms: f64,
    delay_ms: f64,
    count: f64,
    may_outlast_its_end: bool,
}

impl LonghandTimings {
    /// The initial values participate in every maximum: a candidate declaration can lose
    /// the cascade, in which case the longhand takes its initial value (duration 0s,
    /// delay 0s, iteration-count 1). Fill-mode, play-state and timeline initials are the
    /// inert defaults, so only explicit candidates can make them worse.
    fn initial() -> Self {
        Self {
            declared: false,
            names_keyframes: false,
            duration_ms: 0.0,
            delay_ms: 0.0,
            count: 1.0,
            may_outlast_its_end: false,
        }
    }

    /// None when the value is not understood or never ends.
    fn add(&mut self, property: &str, text: &str) -> Option<()> {
        use dui_css::animation::{
            AnimationFillMode, AnimationIterationCount, AnimationPlayState, animation_delay_values,
            animation_document_timeline_values, animation_duration_values,
            animation_fill_mode_values, animation_iteration_count_values, animation_name_values,
            animation_play_state_values,
        };
        match property {
            "animation-name" => {
                self.names_keyframes |= animation_name_values(text)?.iter().any(Option::is_some);
            }
            "animation-duration" => {
                self.duration_ms = animation_duration_values(text)?
                    .into_iter()
                    .fold(self.duration_ms, f64::max);
            }
            "animation-delay" => {
                self.delay_ms = animation_delay_values(text)?
                    .into_iter()
                    .fold(self.delay_ms, f64::max);
            }
            "animation-iteration-count" => {
                for count in animation_iteration_count_values(text)? {
                    let AnimationIterationCount::Finite(count) = count else {
                        return None;
                    };
                    self.count = self.count.max(count);
                }
            }
            "animation-fill-mode" => {
                self.may_outlast_its_end |= animation_fill_mode_values(text)?.iter().any(|mode| {
                    matches!(mode, AnimationFillMode::Forwards | AnimationFillMode::Both)
                });
            }
            "animation-play-state" => {
                self.may_outlast_its_end |=
                    animation_play_state_values(text)?.contains(&AnimationPlayState::Paused);
            }
            "animation-timeline" => {
                self.may_outlast_its_end |=
                    animation_document_timeline_values(text)?.contains(&false);
            }
            // Direction, timing-function and composition change how an active effect is
            // applied, never whether an effect exists at the settled time.
            "animation-direction" | "animation-timing-function" | "animation-composition" => {
                return Some(());
            }
            // Future or unrecognized animation longhands (for example animation-range)
            // are outside this proof.
            _ => return None,
        }
        self.declared = true;
        Some(())
    }

    fn finished_without_effect(&self, quiet_ms: u64) -> bool {
        // When no candidate names a keyframes rule the computed animation-name is `none`
        // either way, so there is no animation at all.
        !self.names_keyframes
            || (!self.may_outlast_its_end
                && self.delay_ms + self.duration_ms * self.count <= quiet_ms as f64 + 1e-6)
    }
}

pub(super) fn animation_override_evidence_uncached(
    ctx: ElementCascadeCtx<'_>,
    lookup: AnimationLookup,
) -> AnimationOverrideEvidence {
    use dui_css::animation::AnimationNames;
    let rule_ids = animation_candidate_rule_ids(ctx.table, ctx.tree.table_identity);
    if rule_ids.is_empty() {
        return AnimationOverrideEvidence::None;
    }

    let use_uncertain_attributes =
        !matches!(
            lookup,
            AnimationLookup::Property {
                settled_execution: false
            }
        ) && unresolved_intersection_observer_measurement(ctx.tree, ctx.element);
    let uncertain_tree;
    let ctx = if use_uncertain_attributes {
        uncertain_tree = with_uncertain_attributes(ctx.tree, ctx.element);
        ElementCascadeCtx {
            tree: &uncertain_tree,
            ..ctx
        }
    } else {
        ctx
    };
    let Some(candidates) = AnimationCandidates::collect(ctx, &rule_ids) else {
        return AnimationOverrideEvidence::All;
    };

    let mut merged = AnimationNames::None;
    let mut timing_values = Vec::new();
    for (property, raw, rank) in &candidates.entries {
        if candidates.may_win(property, *rank) {
            timing_values.push((property.clone(), raw.clone()));
        }
        if !animation_declaration_property(property) || !candidates.may_name(property, *rank) {
            continue;
        }
        let text = raw.as_deref().and_then(|raw| {
            let substitutes = !matches!(lookup, AnimationLookup::CustomProperty);
            if substitutes || !raw.to_ascii_lowercase().contains("var(") {
                animation_value_text(raw, ctx)
            } else {
                None
            }
        });
        let parsed = text.map_or(AnimationNames::Unknown, |text| {
            dui_css::animation::animation_names(property, &text)
        });
        merged = merge_animation_names(merged, parsed);
        if merged == AnimationNames::Unknown {
            return AnimationOverrideEvidence::All;
        }
    }
    if animations_finished_without_effect(&timing_values, ctx) {
        return AnimationOverrideEvidence::None;
    }
    match merged {
        AnimationNames::None => AnimationOverrideEvidence::None,
        AnimationNames::Unknown => AnimationOverrideEvidence::All,
        AnimationNames::Names(names) => keyframes_override_evidence(ctx.table, &names),
    }
}

/// A copy of the tree in which nothing about the element's attributes is certain.
fn with_uncertain_attributes(tree: &ElementTree, element: usize) -> ElementTree {
    let mut elements = tree.elements.clone();
    let record = &mut elements[element];
    let attribute_names = record.attrs.keys().cloned().collect::<Vec<_>>();
    record.unknown_attrs.extend(attribute_names);
    record.attrs_open = true;
    ElementTree {
        subject_index: None,
        autofocus: Default::default(),
        environments: Default::default(),
        elements,
        by_id: tree.by_id.clone(),
        table_identity: tree.table_identity,
        evaluation_scope: next_evaluation_scope(),
        container_inline_sizes: tree.container_inline_sizes.clone(),
        font_minimums: tree.font_minimums,
        scrollbar: tree.scrollbar,
        execution_quiet_ms: tree.execution_quiet_ms,
        scroll_markers: tree.scroll_markers.clone(),
    }
}

/// The animation declarations that may apply to an element, with the highest rank that
/// certainly applies.
///
/// CSS Cascade 5 + CSS Animations 1 §4.9: a declaration strictly outranked by a
/// proven matching (`Tri::Yes`) rule on the same property (or by a higher-ranked
/// `animation` shorthand that resets its longhand) cannot win. `Tri::Maybe` rules
/// at or above the winning rank remain in the conservative union.
#[derive(Default)]
struct AnimationCandidates {
    entries: Vec<(String, Option<String>, FullRank)>,
    /// The best rank of `animation` and `animation-name` together.
    proven_name: Option<FullRank>,
    proven: BTreeMap<String, FullRank>,
}

impl AnimationCandidates {
    /// None when a rule of the table cannot be found.
    fn collect(ctx: ElementCascadeCtx<'_>, rule_ids: &[String]) -> Option<Self> {
        let mut out = Self::default();
        for rule_id in rule_ids {
            let rule_index = rule_index_by_id(ctx.table, ctx.tree.table_identity, rule_id)?;
            let rule = &ctx.table.rules[rule_index];
            if dui_css::rule_targets_pseudo_element(rule) {
                continue;
            }
            let values = animation_rule_ranked_values(ctx.table, rule);
            if values.is_empty() {
                continue;
            }
            let state = rule_state_uncached(rule, rule_index, ctx).0;
            if state == Tri::No {
                continue;
            }
            for (property, raw, rank) in values {
                if state == Tri::Yes {
                    out.prove(&property, rank);
                }
                out.entries.push((property, raw, rank));
            }
        }
        let inline = &ctx.tree.element(ctx.element).inline_animation_declarations;
        for (index, (property, value, important)) in inline.iter().enumerate() {
            let rank = inline_animation_full_rank(*important, index);
            out.prove(property, rank);
            out.entries
                .push((property.clone(), Some(value.clone()), rank));
        }
        Some(out)
    }

    fn prove(&mut self, property: &str, rank: FullRank) {
        let canonical = canonical_animation_property(property);
        if matches!(canonical, "animation" | "animation-name") {
            self.proven_name = self.proven_name.max(Some(rank));
        }
        let best = self.proven.entry(canonical.to_owned()).or_insert(rank);
        *best = (*best).max(rank);
    }

    fn may_name(&self, property: &str, rank: FullRank) -> bool {
        !matches!(
            canonical_animation_property(property),
            "animation" | "animation-name"
        ) || self.proven_name.is_none_or(|best| rank >= best)
    }

    fn may_win(&self, property: &str, rank: FullRank) -> bool {
        let canonical = canonical_animation_property(property);
        let shorthand = animation_shorthand_reset_longhand(canonical)
            .then(|| self.proven.get("animation"))
            .flatten();
        let floor = self.proven.get(canonical).max(shorthand);
        floor.is_none_or(|best| rank >= *best)
    }
}

impl ElementCascadeCtx<'_> {
    pub(super) fn animation_override_evidence(
        self,
        lookup: AnimationLookup,
    ) -> Rc<AnimationOverrideEvidence> {
        let key = (
            self.tree.evaluation_scope,
            self.tree.table_identity,
            self.element,
            self.tree
                .environment_number((self.viewport, self.color_scheme)),
            lookup,
        );
        if let Some(cached) =
            ANIMATION_OVERRIDE_CACHE.with(|cache| cache.borrow().get(&key).cloned())
        {
            return cached;
        }
        let result = Rc::new(animation_override_evidence_uncached(self, lookup));
        ANIMATION_OVERRIDE_CACHE.with(|cache| {
            cache.borrow_mut().insert(key, result.clone());
        });
        result
    }
}

fn transform_family_property(css_property: &str) -> bool {
    matches!(css_property, "transform" | "translate" | "scale" | "rotate")
}

pub(crate) fn shorthand_or_logical_overlap(left: &str, right: &str) -> bool {
    shorthand_or_logical_overlap_in(left, right, None)
}

/// Whether two properties can set the same value: in `mode` when the writing mode is
/// proven, otherwise in any writing mode.
fn shorthand_or_logical_overlap_in(
    left: &str,
    right: &str,
    mode: Option<writing_mode::WritingMode>,
) -> bool {
    if left == right {
        return true;
    }
    if transform_family_property(left) && transform_family_property(right) {
        return true;
    }
    let competes = |one: &str, other: &str| match mode {
        Some(mode) => {
            writing_independent_competitors(one).is_some_and(|set| set.contains(other))
                || logical_competitors_in(one, mode).is_some_and(|set| set.contains(other))
        }
        None => logical_competitors(one).is_some_and(|set| set.contains(other)),
    };
    if competes(left, right) || competes(right, left) {
        return true;
    }
    for (shorthand, longhand) in [(left, right), (right, left)] {
        if uniform_shorthand_parts(shorthand).is_some_and(|parts| {
            parts.iter().any(|part| {
                part == longhand || competes(part, longhand) || competes(longhand, part.as_str())
            })
        }) {
            return true;
        }
    }
    false
}

pub(super) fn css_animation_may_override(
    ctx: ElementCascadeCtx<'_>,
    settled_execution: bool,
    css_property: &str,
) -> bool {
    match ctx
        .animation_override_evidence(AnimationLookup::Property { settled_execution })
        .as_ref()
    {
        AnimationOverrideEvidence::None => false,
        AnimationOverrideEvidence::All => true,
        AnimationOverrideEvidence::Properties(properties) => {
            if !properties
                .iter()
                .any(|animated| shorthand_or_logical_overlap(animated, css_property))
            {
                return false;
            }
            // A logical property reaches one physical side in a proven writing mode
            // (CSS Logical 1 §4); the union over every mode is only for an unproven one.
            let mode = match writing_proof(ctx, false) {
                WritingProof::Proven(mode) => Some(mode),
                WritingProof::Unknown => None,
            };
            properties
                .iter()
                .any(|animated| shorthand_or_logical_overlap_in(animated, css_property, mode))
        }
    }
}

/// Animation evidence that invalidates a cascade winner no matter how logical
/// properties later map: either the keyframes set is unknown, or the exact physical
/// property is explicitly animated. Logical-only animation still needs the writing
/// proof and is handled by the ordinary cascade path.
pub(super) fn css_animation_overrides_without_axis_mapping(
    ctx: ElementCascadeCtx<'_>,
    settled_execution: bool,
    css_property: &str,
) -> bool {
    match ctx
        .animation_override_evidence(AnimationLookup::Property { settled_execution })
        .as_ref()
    {
        AnimationOverrideEvidence::None => false,
        AnimationOverrideEvidence::All => true,
        AnimationOverrideEvidence::Properties(properties) => properties.contains(css_property),
    }
}

pub(super) const ANIMATION_UNCERTAINTY: &str =
    "CSS animation keyframe effects are not part of the cascade proof";

pub(super) fn animation_uncertainty_decision() -> Decision {
    let reason = ANIMATION_UNCERTAINTY.to_owned();
    unresolved_decision(reason.clone(), vec![reason])
}
