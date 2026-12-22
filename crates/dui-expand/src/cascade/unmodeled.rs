//! Winning declarations of properties the model has no field for.

use super::animation_values::{
    FullRank, animation_declaration_property, animation_entry_names_are_none,
    animation_shorthand_reset_longhand, animation_timing_declaration_property,
    animation_winner_full_rank, canonical_animation_property, inline_animation_full_rank,
    substituted_animation_value,
};
use super::cache::{INFERRED_RULE_IDS_CACHE, uniform_shorthand_parts};
use super::decide_simple::decide_simple;
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::{CandidateRuleIds, Decision};
use super::identity::intern_candidate_rule_ids;
use super::logical_competitors::logical_competitors;
use super::property_names::model_properties_for_css_property;
use super::value_text::custom_declaration_raw_text;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

// Keyframe overrides on modeled declarations do not cover an animation
// of an otherwise absent property. Retain the animation declaration for
// layout consumers even when no base declaration had a winner.
pub(crate) fn is_handled_css_property(css_property: &str) -> bool {
    !model_properties_for_css_property(css_property).is_empty()
        || logical_competitors(css_property).is_some()
        || uniform_shorthand_parts(css_property).is_some()
        || matches!(
            css_property,
            "background-position"
                | "background-position-x"
                | "background-position-y"
                | "background-repeat"
                | "font-feature-settings"
                | "font-kerning"
                | "font-optical-sizing"
                | "font-stretch"
                | "font-variant"
                | "font-variant-alternates"
                | "font-variant-caps"
                | "font-variant-east-asian"
                | "font-variant-emoji"
                | "font-variant-ligatures"
                | "font-variant-numeric"
                | "font-variant-position"
                | "font-variation-settings"
                | "font-width"
                | "background-origin"
                | "background-size"
                | "background-clip"
                | "background-blend-mode"
                | "grid-gap"
                | "grid-row-gap"
                | "grid-column-gap"
        )
        || dui_css::border_image::longhand(css_property)
        || dui_css::mask_border::longhand(css_property)
}

/// Whether the layout already accounts for a CSS property: the model holds it, and it is not
/// one of the simple styles the shared layout does not apply yet.
pub(super) fn is_layout_applied_css_property(css_property: &str) -> bool {
    is_handled_css_property(css_property)
        && !dui_css::simple::property(css_property).is_some_and(sm::layout_pending)
}

pub(super) fn unmodeled_css_properties(table: &sm::BuiltCssCascade) -> Vec<String> {
    author_css_properties(table, is_handled_css_property)
}

/// The longhands author rules declare, without those `known` covers.
pub(super) fn author_css_properties(
    table: &sm::BuiltCssCascade,
    known: fn(&str) -> bool,
) -> Vec<String> {
    let mut out = BTreeSet::new();
    for rule in &table.rules {
        if dui_css::rule_targets_pseudo_element(rule) {
            continue;
        }
        for declaration in &rule.declarations {
            if declaration.from.syntax == sm::StyleSyntax::UserAgent {
                continue;
            }
            for longhand in declaration
                .longhands
                .iter()
                .chain(declaration.omitted_longhand_resets.iter())
            {
                let prop = longhand.css_property.as_str();
                if prop.is_empty() || prop.starts_with("--") || known(prop) {
                    continue;
                }
                out.insert(prop.to_owned());
            }
        }
    }
    out.into_iter().collect()
}

pub(super) fn unmodeled_candidate_rule_ids(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    css_property: &str,
) -> Rc<CandidateRuleIds> {
    let key = (table_id, format!("unmodeled:{css_property}"));
    if let Some(cached) = INFERRED_RULE_IDS_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let ids: Vec<String> = table
        .rules
        .iter()
        .filter(|rule| !dui_css::rule_targets_pseudo_element(rule))
        .filter(|rule| {
            rule.declarations.iter().any(|declaration| {
                declaration.from.syntax != sm::StyleSyntax::UserAgent
                    && declaration
                        .longhands
                        .iter()
                        .chain(declaration.omitted_longhand_resets.iter())
                        .any(|longhand| longhand.css_property == css_property)
            })
        })
        .map(|rule| rule.id.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let ids = intern_candidate_rule_ids(table_id, ids);
    INFERRED_RULE_IDS_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, ids.clone());
    });
    ids
}

// A registered length can only be consumed after validating its computed
// type. Limit this path to whole spacing components with no inheritance,
// where the consumer and declaration share the same font environment.
// Do not cache the candidate as a general custom-property token stream.
pub(super) type UnmodeledPropertyEntry = (String, Rc<CandidateRuleIds>, Rc<BTreeSet<String>>);

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_unmodeled_decisions(
    node: &sm::Node,
    table: &sm::BuiltCssCascade,
    unmodeled_properties: &[UnmodeledPropertyEntry],
    tree: &ElementTree,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
    unmodeled_decisions: &mut BTreeMap<String, Vec<sm::UnmodeledStyle>>,
    unresolved_decisions: &mut BTreeMap<String, Vec<sm::UnresolvedStyle>>,
) {
    if let sm::Node::Element(element) = node
        && let Some(element_index) = tree.by_id.get(&element.id).copied()
    {
        let mut winners = Vec::new();
        let mut animation_winners: Vec<(sm::UnmodeledStyle, Option<FullRank>)> = Vec::new();
        let mut unresolved_animation_lanes: BTreeSet<String> = BTreeSet::new();
        let mut unresolved = Vec::new();
        for (css_property, rule_ids, properties) in unmodeled_properties {
            let decision = decide_simple(
                ElementCascadeCtx {
                    table,
                    tree,
                    element: element_index,
                    viewport,
                    color_scheme,
                },
                rule_ids,
                properties,
                None,
                None,
                Some(rule_ids.identity),
            );
            let canonical_anim = canonical_animation_property(css_property);
            let is_animation_prop =
                canonical_anim == "animation" || canonical_anim.starts_with("animation-");
            match decision {
                Decision::Winner { from, rule_id, .. }
                    if from.syntax != sm::StyleSyntax::UserAgent =>
                {
                    let effect = dui_css::property_effects::classify(css_property);
                    let substituted_value = if animation_timing_declaration_property(css_property)
                        || crate::motion::is_list_property(css_property)
                    {
                        substituted_animation_value(
                            &from.text,
                            ElementCascadeCtx {
                                table,
                                tree,
                                element: element_index,
                                viewport,
                                color_scheme,
                            },
                        )
                    } else {
                        None
                    };
                    let style = sm::UnmodeledStyle {
                        substituted_value,
                        css_property: css_property.clone(),
                        syntax: from.syntax,
                        text: from.text,
                        affects_paint: effect.affects_paint,
                        affects_layout: effect.affects_layout,
                        location: from.location,
                    };
                    if is_animation_prop {
                        let full_rank = animation_winner_full_rank(
                            table,
                            tree.table_identity,
                            &rule_id,
                            css_property,
                        );
                        animation_winners.push((style, full_rank));
                    } else {
                        winners.push(style);
                    }
                }
                Decision::Unresolved {
                    reason,
                    winner_from,
                    ..
                } => {
                    if is_animation_prop {
                        unresolved_animation_lanes.insert(canonical_anim.to_owned());
                    }
                    let (syntax, text, location) = winner_from
                        .map(|from| (from.syntax, from.text, from.location))
                        .unwrap_or_else(|| {
                            (
                                sm::StyleSyntax::Stylesheet,
                                format!("{css_property}: unproven cascade winner"),
                                element.location.clone(),
                            )
                        });
                    unresolved.push(sm::UnresolvedStyle {
                        css_property: Some(css_property.clone()),
                        syntax,
                        text,
                        reason,
                        location,
                    });
                }
                _ => {}
            }
        }
        // Resolve CSS Cascade 5 + WHATWG Compat §3.4 + CSS Animations 1 §4.9 dominance
        // among stylesheet animation winners so superseded rules (e.g. beaten by a higher
        // `animation: none`, `animation-name: none`, `animation` shorthand, or later
        // unprefixed alias) do not leak stale layout blockers.
        if !animation_winners.is_empty() {
            let mut best_by_lane: BTreeMap<String, FullRank> = BTreeMap::new();
            for (style, full_rank) in &animation_winners {
                let canonical = canonical_animation_property(&style.css_property);
                if let Some(full_rank) = *full_rank
                    && !unresolved_animation_lanes.contains(canonical)
                {
                    let slot = best_by_lane
                        .entry(canonical.to_owned())
                        .or_insert(full_rank);
                    if full_rank > *slot {
                        *slot = full_rank;
                    }
                }
            }
            let inline_animation = &tree.element(element_index).inline_animation_declarations;
            for (index, (property, _, important)) in inline_animation.iter().enumerate() {
                let canonical = canonical_animation_property(property);
                if !unresolved_animation_lanes.contains(canonical) {
                    let full_rank = inline_animation_full_rank(*important, index);
                    let slot = best_by_lane
                        .entry(canonical.to_owned())
                        .or_insert(full_rank);
                    if full_rank > *slot {
                        *slot = full_rank;
                    }
                }
            }
            let best_shorthand_rank = (!unresolved_animation_lanes.contains("animation"))
                .then(|| best_by_lane.get("animation").copied())
                .flatten();
            let best_name_none_rank = (!unresolved_animation_lanes.contains("animation-name"))
                .then(|| {
                    let stylesheet_none = animation_winners
                        .iter()
                        .filter_map(|(style, full_rank)| {
                            let canonical = canonical_animation_property(&style.css_property);
                            let full_rank = (*full_rank)?;
                            (canonical == "animation-name"
                                && Some(full_rank) == best_by_lane.get("animation-name").copied()
                                && animation_entry_names_are_none(
                                    &style.css_property,
                                    &style.text,
                                    style.substituted_value.as_deref(),
                                ))
                            .then_some(full_rank)
                        })
                        .max();
                    let inline_none = inline_animation
                        .iter()
                        .enumerate()
                        .filter_map(|(index, (property, value, important))| {
                            let canonical = canonical_animation_property(property);
                            let full_rank = inline_animation_full_rank(*important, index);
                            (canonical == "animation-name"
                                && Some(full_rank) == best_by_lane.get("animation-name").copied()
                                && animation_entry_names_are_none(
                                    property,
                                    &format!("{property}: {value}"),
                                    None,
                                ))
                            .then_some(full_rank)
                        })
                        .max();
                    match (stylesheet_none, inline_none) {
                        (Some(a), Some(b)) => Some(a.max(b)),
                        (a, b) => a.or(b),
                    }
                })
                .flatten();
            let active_name_above_shorthand = best_shorthand_rank.is_some_and(|sh_rank| {
                unresolved_animation_lanes.contains("animation-name")
                    || animation_winners.iter().any(|(style, full_rank)| {
                        canonical_animation_property(&style.css_property) == "animation-name"
                            && full_rank.is_none_or(|rank| rank > sh_rank)
                            && !animation_entry_names_are_none(
                                &style.css_property,
                                &style.text,
                                style.substituted_value.as_deref(),
                            )
                    })
            });
            let inline_possible = tree.element(element_index).inline_style_possible;
            for (style, full_rank) in animation_winners {
                let canonical = canonical_animation_property(&style.css_property);
                if let Some(full_rank) = full_rank {
                    if !unresolved_animation_lanes.contains(canonical)
                        && best_by_lane
                            .get(canonical)
                            .is_some_and(|best| full_rank < *best)
                    {
                        continue;
                    }
                    if animation_shorthand_reset_longhand(canonical)
                        && !unresolved_animation_lanes.contains(canonical)
                        && best_shorthand_rank.is_some_and(|best| full_rank < best)
                    {
                        continue;
                    }
                    if canonical == "animation"
                        && !unresolved_animation_lanes.contains("animation")
                        && best_name_none_rank.is_some_and(|best| full_rank < best)
                    {
                        continue;
                    }
                }
                if animation_declaration_property(&style.css_property) {
                    let literal_none = custom_declaration_raw_text(&style.text)
                        .is_some_and(|raw| raw.trim().eq_ignore_ascii_case("none"));
                    let proven_none = literal_none
                        || (animation_entry_names_are_none(
                            &style.css_property,
                            &style.text,
                            style.substituted_value.as_deref(),
                        ) && (canonical == "animation-name"
                            || (!active_name_above_shorthand && !inline_possible)));
                    if proven_none {
                        continue;
                    }
                }
                winners.push(style);
            }
        }
        if !winners.is_empty() {
            unmodeled_decisions.insert(element.id.clone(), winners);
        }
        if !unresolved.is_empty() {
            unresolved_decisions.insert(element.id.clone(), unresolved);
        }
    }
    for child in node.children() {
        collect_unmodeled_decisions(
            child,
            table,
            unmodeled_properties,
            tree,
            viewport,
            color_scheme,
            unmodeled_decisions,
            unresolved_decisions,
        );
    }
}

pub(super) fn apply_unmodeled_decisions(
    node: &mut sm::Node,
    unmodeled_decisions: &BTreeMap<String, Vec<sm::UnmodeledStyle>>,
    unresolved_decisions: &BTreeMap<String, Vec<sm::UnresolvedStyle>>,
    counts_by_property: &mut BTreeMap<String, u64>,
    degraded_elements: &mut u64,
) {
    if let sm::Node::Element(element) = node {
        let mut element_degraded = element
            .unmodeled_style
            .iter()
            .any(|entry| entry.affects_paint || entry.affects_layout);
        for existing in &element.unmodeled_style {
            *counts_by_property
                .entry(existing.css_property.clone())
                .or_insert(0) += 1;
        }
        if let Some(entries) = unmodeled_decisions.get(&element.id) {
            for entry in entries {
                if element
                    .unmodeled_style
                    .iter()
                    .any(|existing| existing.css_property == entry.css_property)
                {
                    continue;
                }
                *counts_by_property
                    .entry(entry.css_property.clone())
                    .or_insert(0) += 1;
                element.unmodeled_style.push(entry.clone());
                if entry.affects_paint || entry.affects_layout {
                    element_degraded = true;
                    element.unresolved_style.push(sm::UnresolvedStyle {
                        css_property: Some(entry.css_property.clone()),
                        syntax: entry.syntax,
                        text: entry.text.clone(),
                        reason: format!("unmodeled property {}", entry.css_property),
                        location: entry.location.clone(),
                    });
                }
            }
        }
        if let Some(entries) = unresolved_decisions.get(&element.id) {
            for entry in entries {
                if element.unresolved_style.iter().any(|existing| {
                    existing.css_property == entry.css_property
                        && existing.syntax == entry.syntax
                        && existing.text == entry.text
                        && existing.location == entry.location
                }) {
                    continue;
                }
                if entry.css_property.as_deref().is_none_or(|css_property| {
                    dui_css::property_effects::classify(css_property).degrades()
                }) {
                    element_degraded = true;
                }
                element.unresolved_style.push(entry.clone());
            }
        }
        element
            .unmodeled_style
            .sort_by(|left, right| left.css_property.cmp(&right.css_property));
        if element_degraded {
            *degraded_elements += 1;
        }
    }
    for child in node.children_mut() {
        apply_unmodeled_decisions(
            child,
            unmodeled_decisions,
            unresolved_decisions,
            counts_by_property,
            degraded_elements,
        );
    }
}
