//! The `animation` longhands that apply to an element, ranked by cascade order.

use super::cache::ANIMATION_CANDIDATE_IDS_CACHE;
use super::contribution::{Rank, layer_rank};
use super::custom_properties::{Substitution, substitute_vars};
use super::element_ctx::ElementCascadeCtx;
use super::element_tree::ElementTree;
use super::evidence::CandidateRuleIds;
use super::identity::intern_candidate_rule_ids;
use super::precedence::rule_is_user_agent;
use super::rule_lookup::rule_by_id;
use super::value_text::custom_declaration_raw_text;
use crate::options::Viewport;
use dui_core::source_model as sm;
use std::collections::BTreeSet;
use std::rc::Rc;

pub(super) fn animation_candidate_rule_ids(
    table: &sm::BuiltCssCascade,
    table_id: usize,
) -> Rc<CandidateRuleIds> {
    let key = table_id;
    if let Some(cached) =
        ANIMATION_CANDIDATE_IDS_CACHE.with(|cache| cache.borrow().get(&key).cloned())
    {
        return cached;
    }
    // Scan the rule set rather than a fixed property list: animation longhands added by
    // newer CSS Animations levels must make the finished-state proof conservative instead
    // of disappearing from the evidence. The result is cached once per table.
    let ids = table
        .rules
        .iter()
        .filter(|rule| {
            rule.declarations.iter().any(|declaration| {
                declaration
                    .longhands
                    .iter()
                    .chain(declaration.omitted_longhand_resets.iter())
                    .any(|longhand| {
                        let property = longhand
                            .css_property
                            .strip_prefix("-webkit-")
                            .unwrap_or(&longhand.css_property);
                        property == "animation" || property.starts_with("animation-")
                    })
            })
        })
        .map(|rule| rule.id.clone())
        .collect::<Vec<_>>();
    let out = intern_candidate_rule_ids(table_id, ids);
    ANIMATION_CANDIDATE_IDS_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, out.clone());
    });
    out
}

pub(super) fn animation_declaration_property(css_property: &str) -> bool {
    matches!(
        css_property
            .strip_prefix("-webkit-")
            .unwrap_or(css_property),
        "animation" | "animation-name"
    )
}

/// Animation declarations whose computed values can carry document-clock timing evidence.
/// The shorthand is not locally decomposed, but a winning unmodeled longhand can still
/// expose its substituted value to a consumer that coordinates the list itself.
pub(super) fn animation_timing_declaration_property(css_property: &str) -> bool {
    matches!(
        css_property
            .strip_prefix("-webkit-")
            .unwrap_or(css_property),
        "animation"
            | "animation-name"
            | "animation-duration"
            | "animation-delay"
            | "animation-iteration-count"
            | "animation-direction"
            | "animation-fill-mode"
            | "animation-play-state"
            | "animation-timing-function"
            | "animation-timeline"
            | "animation-composition"
    )
}

pub(super) fn substituted_animation_value(
    text: &str,
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<String> {
    let raw = custom_declaration_raw_text(text)?;
    if !raw.to_ascii_lowercase().contains("var(") {
        return None;
    }
    let Substitution::Value { text, .. } = substitute_vars(
        raw,
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        &mut BTreeSet::new(),
        0,
    ) else {
        return None;
    };
    (text.chars().count() <= 512).then_some(text)
}

fn animation_value_text(value: &sm::StyleValue) -> Option<&str> {
    match value {
        sm::StyleValue::Unresolved { text, .. } => Some(text),
        sm::StyleValue::Keyword { value } => Some(value),
        _ => None,
    }
}

pub(super) type FullRank = (Rank, usize);

fn declaration_full_rank(
    table: &sm::BuiltCssCascade,
    rule: &sm::BuiltCssRule,
    important: bool,
    declaration_index: usize,
) -> FullRank {
    let user_agent = rule_is_user_agent(rule);
    let origin_importance = match (user_agent, important) {
        (true, false) => 0,
        (false, false) => 1,
        (false, true) => 2,
        (true, true) => 3,
    };
    (
        (
            origin_importance,
            layer_rank(table, rule.layer.as_deref(), important),
            rule.specificity,
            rule.source_order,
        ),
        declaration_index,
    )
}

pub(super) fn inline_animation_full_rank(important: bool, declaration_index: usize) -> FullRank {
    let origin_importance = if important { 2 } else { 1 };
    (
        (
            origin_importance,
            i64::MAX,
            [u32::MAX, u32::MAX, u32::MAX],
            u32::MAX,
        ),
        declaration_index,
    )
}

pub(super) fn canonical_animation_property(css_property: &str) -> &str {
    css_property
        .strip_prefix("-webkit-")
        .unwrap_or(css_property)
}

/// CSS Animations 1 §4.9 & CSS Animations 2: the longhands reset by the `animation`
/// shorthand (`animation-composition` and `animation-range*` are intentionally excluded).
pub(super) fn animation_shorthand_reset_longhand(canonical: &str) -> bool {
    matches!(
        canonical,
        "animation-name"
            | "animation-duration"
            | "animation-timing-function"
            | "animation-delay"
            | "animation-iteration-count"
            | "animation-direction"
            | "animation-fill-mode"
            | "animation-play-state"
            | "animation-timeline"
    )
}

pub(super) fn animation_rule_ranked_values(
    table: &sm::BuiltCssCascade,
    rule: &sm::BuiltCssRule,
) -> Vec<(String, Option<String>, FullRank)> {
    let mut out = Vec::new();
    for (declaration_index, declaration) in rule.declarations.iter().enumerate() {
        let full_rank =
            declaration_full_rank(table, rule, declaration.important, declaration_index);
        for longhand in declaration
            .longhands
            .iter()
            .chain(declaration.omitted_longhand_resets.iter())
        {
            let property = canonical_animation_property(&longhand.css_property);
            if property == "animation" || property.starts_with("animation-") {
                out.push((
                    longhand.css_property.clone(),
                    animation_value_text(&longhand.value).map(str::to_owned),
                    full_rank,
                ));
            }
        }
    }
    out
}

pub(super) fn animation_winner_full_rank(
    table: &sm::BuiltCssCascade,
    table_id: usize,
    rule_id: &str,
    css_property: &str,
) -> Option<FullRank> {
    let rule = rule_by_id(table, table_id, rule_id)?;
    let mut best: Option<FullRank> = None;
    for (declaration_index, declaration) in rule.declarations.iter().enumerate() {
        if declaration.from.syntax == sm::StyleSyntax::UserAgent {
            continue;
        }
        let matches = declaration
            .longhands
            .iter()
            .chain(declaration.omitted_longhand_resets.iter())
            .any(|longhand| longhand.css_property == css_property);
        if matches {
            let candidate =
                declaration_full_rank(table, rule, declaration.important, declaration_index);
            if best.is_none_or(|current| candidate > current) {
                best = Some(candidate);
            }
        }
    }
    best
}

pub(super) fn animation_entry_names_are_none(
    css_property: &str,
    from_text: &str,
    substituted_value: Option<&str>,
) -> bool {
    let raw = substituted_value.or_else(|| custom_declaration_raw_text(from_text));
    raw.is_some_and(|value| {
        dui_css::animation::animation_names(css_property, value)
            == dui_css::animation::AnimationNames::None
    })
}

pub(super) fn merge_animation_names(
    left: dui_css::animation::AnimationNames,
    right: dui_css::animation::AnimationNames,
) -> dui_css::animation::AnimationNames {
    use dui_css::animation::AnimationNames;
    match (left, right) {
        (AnimationNames::Unknown, _) | (_, AnimationNames::Unknown) => AnimationNames::Unknown,
        (AnimationNames::None, other) | (other, AnimationNames::None) => other,
        (AnimationNames::Names(mut left), AnimationNames::Names(right)) => {
            left.extend(right);
            AnimationNames::Names(left)
        }
    }
}

/// The virtual document time represented by execution evidence. An exact selected state is
/// authoritative; combined execution includes every post-settle state, so only the first
/// settle state is a safe lower bound for the monotonic finished check.
/// The proven minimum age in milliseconds of every animation visible in the measured
/// document state. Effects start or change only when an input the style system reads
/// changes — a document mutation, a form-control IDL state change or a CSSOM write — so
/// the quiet window ending at the capture — not the absolute document clock — is
/// the budget a finite animation must fit into before it can be finished. Elements a
/// post-settle callback mutated are already unresolved through the time-dependent
/// evidence instead.
pub(super) fn execution_quiet_ms(time: &sm::ExecutionTimeEvidence) -> Option<u64> {
    if let Some(selection) = time.selection.as_ref() {
        return selection.quiet_ms;
    }
    time.offered
        .first()
        .filter(|state| state.kind == "settle")
        .and_then(|state| state.quiet_ms)
}
