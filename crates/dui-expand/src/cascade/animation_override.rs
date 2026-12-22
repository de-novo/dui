//! Whether an animation may override a property on an element.

use super::animation_values::{
    FullRank, animation_candidate_rule_ids, animation_declaration_property,
    animation_rule_ranked_values, animation_shorthand_reset_longhand, canonical_animation_property,
    inline_animation_full_rank, merge_animation_names,
};
use super::cache::{ANIMATION_OVERRIDE_CACHE, uniform_shorthand_parts};
use super::custom_properties::{Substitution, substitute_vars};
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::{
    AnimationLookup, AnimationOverrideEvidence, Decision, Tri, WritingProof, unresolved_decision,
};
use super::identity::{next_evaluation_scope, tree_cascade_environment_key};
use super::logical_competitors::{
    logical_competitors, logical_competitors_in, writing_independent_competitors,
};
use super::rule_lookup::{exact_rule_ids, rule_index_by_id};
use super::rule_state::rule_state_uncached;
use super::writing_proof::writing_proof;
use crate::cascade::writing_mode;
use crate::options::Viewport;
use dui_core::source_model as sm;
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
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    evaluation_tree: &ElementTree,
) -> bool {
    let Some(quiet_ms) = tree.execution_quiet_ms else {
        return false;
    };
    if !table.unknown_sheets.is_empty()
        || tree.element(element).inline_style_possible
        || values.is_empty()
    {
        return false;
    }

    let mut shorthand_items = Vec::new();
    let mut has_shorthand = false;
    let mut timing_longhand_seen = false;
    let mut any_active_name = false;
    // The initial values participate in every maximum: a candidate declaration can lose
    // the cascade, in which case the longhand takes its initial value (duration 0s,
    // delay 0s, iteration-count 1). Fill-mode, play-state and timeline initials are the
    // inert defaults, so only explicit candidates can make them worse.
    let mut max_duration_ms = 0.0f64;
    let mut max_delay_ms = 0.0f64;
    let mut max_count = 1.0f64;
    let mut fill_may_retain = false;
    let mut may_be_paused = false;
    let mut may_be_non_document = false;

    for (property, raw) in values {
        let canonical = property.strip_prefix("-webkit-").unwrap_or(property);
        let Some(raw) = raw.as_deref() else {
            return false;
        };
        let substituted = if raw.to_ascii_lowercase().contains("var(") {
            let Substitution::Value { text, .. } = substitute_vars(
                raw,
                ElementCascadeCtx {
                    table,
                    tree: evaluation_tree,
                    element,
                    viewport,
                    color_scheme,
                },
                &mut BTreeSet::new(),
                0,
            ) else {
                return false;
            };
            text
        } else {
            raw.to_owned()
        };
        match canonical {
            "animation" => {
                has_shorthand = true;
                let dui_css::animation::AnimationTimings::Items(items) =
                    dui_css::animation::animation_shorthand_timings(&substituted)
                else {
                    return false;
                };
                shorthand_items.extend(items);
            }
            "animation-name" => {
                timing_longhand_seen = true;
                let Some(names) = dui_css::animation::animation_name_values(&substituted) else {
                    return false;
                };
                if names.iter().any(Option::is_some) {
                    any_active_name = true;
                }
            }
            "animation-duration" => {
                timing_longhand_seen = true;
                let Some(durations) = dui_css::animation::animation_duration_values(&substituted)
                else {
                    return false;
                };
                for duration in durations {
                    max_duration_ms = max_duration_ms.max(duration);
                }
            }
            "animation-delay" => {
                timing_longhand_seen = true;
                let Some(delays) = dui_css::animation::animation_delay_values(&substituted) else {
                    return false;
                };
                for delay in delays {
                    max_delay_ms = max_delay_ms.max(delay);
                }
            }
            "animation-iteration-count" => {
                timing_longhand_seen = true;
                let Some(counts) =
                    dui_css::animation::animation_iteration_count_values(&substituted)
                else {
                    return false;
                };
                for count in counts {
                    match count {
                        dui_css::animation::AnimationIterationCount::Finite(count) => {
                            max_count = max_count.max(count);
                        }
                        dui_css::animation::AnimationIterationCount::Infinite => return false,
                    }
                }
            }
            "animation-fill-mode" => {
                timing_longhand_seen = true;
                let Some(modes) = dui_css::animation::animation_fill_mode_values(&substituted)
                else {
                    return false;
                };
                if modes.iter().any(|mode| {
                    matches!(
                        mode,
                        dui_css::animation::AnimationFillMode::Forwards
                            | dui_css::animation::AnimationFillMode::Both
                    )
                }) {
                    fill_may_retain = true;
                }
            }
            "animation-play-state" => {
                timing_longhand_seen = true;
                let Some(states) = dui_css::animation::animation_play_state_values(&substituted)
                else {
                    return false;
                };
                if states.contains(&dui_css::animation::AnimationPlayState::Paused) {
                    may_be_paused = true;
                }
            }
            "animation-timeline" => {
                timing_longhand_seen = true;
                let Some(document) =
                    dui_css::animation::animation_document_timeline_values(&substituted)
                else {
                    return false;
                };
                if document.iter().any(|document| !document) {
                    may_be_non_document = true;
                }
            }
            // Direction, timing-function and composition change how an active effect is
            // applied, never whether an effect exists at the settled time.
            "animation-direction" | "animation-timing-function" | "animation-composition" => {}
            // Future or unrecognized animation longhands (for example animation-range)
            // are outside this proof.
            _ => return false,
        }
    }

    if has_shorthand {
        // A shorthand resets every longhand at its own cascade position while a competing
        // longhand can still win its own property. That interaction is full cascade order,
        // which this proof does not reconstruct.
        if timing_longhand_seen {
            return false;
        }
        return shorthand_items
            .iter()
            .all(|timing| timing.name.is_none() || finished_without_effect(timing, quiet_ms));
    }

    if !any_active_name {
        // No candidate names a keyframes rule: the computed animation-name is `none`
        // either way, so there is no animation at all.
        return true;
    }
    if may_be_paused || may_be_non_document || fill_may_retain {
        return false;
    }
    let end_ms = max_delay_ms + max_duration_ms * max_count;
    end_ms <= quiet_ms as f64 + 1e-6
}

pub(super) fn animation_override_evidence_uncached(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    lookup: AnimationLookup,
) -> AnimationOverrideEvidence {
    let rule_ids = animation_candidate_rule_ids(table, tree.table_identity);
    if rule_ids.is_empty() {
        return AnimationOverrideEvidence::None;
    }

    let use_uncertain_attributes = !matches!(
        lookup,
        AnimationLookup::Property {
            settled_execution: false
        }
    ) && unresolved_intersection_observer_measurement(tree, element);
    let uncertain_tree;
    let (evaluation_table, evaluation_tree) = if use_uncertain_attributes {
        let mut elements = tree.elements.clone();
        let record = &mut elements[element];
        let attribute_names = record.attrs.keys().cloned().collect::<Vec<_>>();
        record.unknown_attrs.extend(attribute_names);
        record.attrs_open = true;
        uncertain_tree = ElementTree {
            subject_index: None,
            autofocus: Default::default(),
            elements,
            by_id: tree.by_id.clone(),
            table_identity: tree.table_identity,
            evaluation_scope: next_evaluation_scope(),
            container_inline_sizes: tree.container_inline_sizes.clone(),
            font_minimums: tree.font_minimums,
            scrollbar: tree.scrollbar,
            execution_quiet_ms: tree.execution_quiet_ms,
        };
        (table, &uncertain_tree)
    } else {
        (table, tree)
    };

    let mut ranked_entries: Vec<(bool, String, Option<String>, FullRank)> = Vec::new();
    let mut best_yes_name_rank: Option<FullRank> = None;
    let mut best_yes_lane_rank: BTreeMap<String, FullRank> = BTreeMap::new();
    for rule_id in rule_ids.iter() {
        let Some(rule_index) = rule_index_by_id(table, tree.table_identity, rule_id) else {
            return AnimationOverrideEvidence::All;
        };
        let rule = &evaluation_table.rules[rule_index];
        if dui_css::rule_targets_pseudo_element(rule) {
            continue;
        }
        let values = animation_rule_ranked_values(evaluation_table, rule);
        if values.is_empty() {
            continue;
        }
        let state = rule_state_uncached(
            rule,
            rule_index,
            evaluation_table,
            evaluation_tree,
            element,
            viewport,
            color_scheme,
        )
        .0;
        if state == Tri::No {
            continue;
        }
        let definitely_matches = state == Tri::Yes;
        for (property, raw, full_rank) in values {
            if definitely_matches {
                let canonical = canonical_animation_property(&property);
                if matches!(canonical, "animation" | "animation-name")
                    && best_yes_name_rank.is_none_or(|best| full_rank > best)
                {
                    best_yes_name_rank = Some(full_rank);
                }
                let entry = best_yes_lane_rank
                    .entry(canonical.to_owned())
                    .or_insert(full_rank);
                if full_rank > *entry {
                    *entry = full_rank;
                }
            }
            ranked_entries.push((definitely_matches, property, raw, full_rank));
        }
    }
    for (index, (property, value, important)) in tree
        .element(element)
        .inline_animation_declarations
        .iter()
        .enumerate()
    {
        let full_rank = inline_animation_full_rank(*important, index);
        let canonical = canonical_animation_property(property);
        if matches!(canonical, "animation" | "animation-name")
            && best_yes_name_rank.is_none_or(|best| full_rank > best)
        {
            best_yes_name_rank = Some(full_rank);
        }
        let entry = best_yes_lane_rank
            .entry(canonical.to_owned())
            .or_insert(full_rank);
        if full_rank > *entry {
            *entry = full_rank;
        }
        ranked_entries.push((true, property.clone(), Some(value.clone()), full_rank));
    }

    let best_yes_shorthand_rank = best_yes_lane_rank.get("animation").copied();
    let mut merged = dui_css::animation::AnimationNames::None;
    let mut timing_values = Vec::new();
    for (_, property, raw, full_rank) in ranked_entries {
        let canonical = canonical_animation_property(&property);
        // CSS Cascade 5 + CSS Animations 1 §4.9: a declaration strictly outranked by a
        // proven matching (`Tri::Yes`) rule on the same property (or by a higher-ranked
        // `animation` shorthand that resets its longhand) cannot win. `Tri::Maybe` rules
        // at or above the winning rank remain in the conservative union.
        let superseded_name = matches!(canonical, "animation" | "animation-name")
            && best_yes_name_rank.is_some_and(|best| full_rank < best);
        let lane_floor = best_yes_lane_rank.get(canonical).copied();
        let shorthand_floor = animation_shorthand_reset_longhand(canonical)
            .then_some(best_yes_shorthand_rank)
            .flatten();
        let effective_floor = match (lane_floor, shorthand_floor) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        let superseded_lane = effective_floor.is_some_and(|best| full_rank < best);
        if !superseded_lane {
            timing_values.push((property.clone(), raw.clone()));
        }
        if !animation_declaration_property(&property) || superseded_name {
            continue;
        }
        let parsed = raw.map_or(dui_css::animation::AnimationNames::Unknown, |raw| {
            let substituted = if raw.to_ascii_lowercase().contains("var(") {
                if matches!(lookup, AnimationLookup::CustomProperty) {
                    return dui_css::animation::AnimationNames::Unknown;
                }
                match substitute_vars(
                    &raw,
                    ElementCascadeCtx {
                        table: evaluation_table,
                        tree: evaluation_tree,
                        element,
                        viewport,
                        color_scheme,
                    },
                    &mut BTreeSet::new(),
                    0,
                ) {
                    Substitution::Value { text, .. } => text,
                    Substitution::Invalid | Substitution::Unknown => {
                        return dui_css::animation::AnimationNames::Unknown;
                    }
                }
            } else {
                raw
            };
            dui_css::animation::animation_names(&property, &substituted)
        });
        merged = merge_animation_names(merged, parsed);
        if merged == dui_css::animation::AnimationNames::Unknown {
            return AnimationOverrideEvidence::All;
        }
    }
    if animations_finished_without_effect(
        &timing_values,
        table,
        tree,
        element,
        viewport,
        color_scheme,
        evaluation_tree,
    ) {
        return AnimationOverrideEvidence::None;
    }
    match merged {
        dui_css::animation::AnimationNames::None => AnimationOverrideEvidence::None,
        dui_css::animation::AnimationNames::Unknown => AnimationOverrideEvidence::All,
        dui_css::animation::AnimationNames::Names(names) => {
            keyframes_override_evidence(table, &names)
        }
    }
}

pub(super) fn animation_override_evidence(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    lookup: AnimationLookup,
) -> Rc<AnimationOverrideEvidence> {
    let key = (
        tree.evaluation_scope,
        tree.table_identity,
        element,
        tree_cascade_environment_key(tree, viewport, color_scheme),
        lookup,
    );
    if let Some(cached) = ANIMATION_OVERRIDE_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let result = Rc::new(animation_override_evidence_uncached(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        lookup,
    ));
    ANIMATION_OVERRIDE_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, result.clone());
    });
    result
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
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
    css_property: &str,
) -> bool {
    match animation_override_evidence(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        AnimationLookup::Property { settled_execution },
    )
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
            let proof = writing_proof(
                ElementCascadeCtx {
                    table,
                    tree,
                    element,
                    viewport,
                    color_scheme,
                },
                exact_rule_ids(table, tree.table_identity, "direction")
                    .iter()
                    .cloned()
                    .collect(),
                exact_rule_ids(table, tree.table_identity, "writing-mode")
                    .iter()
                    .cloned()
                    .collect(),
                false,
            );
            let mode = match proof {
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
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    settled_execution: bool,
    css_property: &str,
) -> bool {
    match animation_override_evidence(
        table,
        tree,
        element,
        viewport,
        color_scheme,
        AnimationLookup::Property { settled_execution },
    )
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
