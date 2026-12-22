//! Decides the winning declaration of one property among its candidate rules.

use super::cache::ELEMENT_STATE_ROWS;
use super::contribution::{Contribution, Rank, contribution};
use super::custom_properties::same_substituted_border_style;
use super::element_ctx::ElementCascadeCtx;
use super::evidence::{CascadeRollback, Decision, Tri};
use super::precedence::{rank, rollback_excludes_rule};
use super::rule_lookup::{CandidateRuleIdIter, cached_candidate_rule_indices, rule_index_by_id};
use super::rule_state::rule_state;
use super::subject_index::rightmost_positive_definitely_no;
use super::unknown_sheets::degrade_unknown_sheet_decision;
use std::collections::BTreeSet;

fn decide_simple_uncached(
    ctx: ElementCascadeCtx<'_>,
    candidate_rule_ids: &[String],
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
    extra_rule_ids: Option<&BTreeSet<String>>,
    candidate_cache_key: Option<usize>,
    rollback: Option<CascadeRollback>,
) -> Decision {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    struct Candidate<'a> {
        state: Tri,
        reasons: Vec<String>,
        rank: Rank,
        rule_id: String,
        contribution: Contribution<'a>,
    }
    let cached_rule_indices = candidate_cache_key.map(|key| {
        cached_candidate_rule_indices(table, tree.table_identity, candidate_rule_ids, key)
    });
    let state_row = ELEMENT_STATE_ROWS.with(|cache| {
        cache
            .borrow()
            .get(&(tree.evaluation_scope, element))
            .cloned()
    });
    let candidate_rule_ids = match extra_rule_ids {
        Some(extra) => {
            let merged = candidate_rule_ids
                .iter()
                .map(String::as_str)
                .chain(extra.iter().map(String::as_str))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>();
            CandidateRuleIdIter::Merged(merged.into_iter())
        }
        None => CandidateRuleIdIter::Direct(candidate_rule_ids.iter()),
    };
    let presentation_rule = tree.element(element).presentation_rule.as_deref();
    let mut candidates = Vec::new();
    for (candidate_position, rule_id) in candidate_rule_ids.enumerate() {
        let rule_index = cached_rule_indices
            .as_ref()
            .and_then(|indices| indices.get(candidate_position).copied().flatten())
            .or_else(|| rule_index_by_id(table, tree.table_identity, rule_id));
        let Some(rule_index) = rule_index else {
            return Decision::Unresolved {
                reason: format!("candidate rule {rule_id} is missing from the cascade table"),
                reasons: vec![format!(
                    "candidate rule {rule_id} is missing from the cascade table"
                )],
                winner_from: None,
            };
        };
        let rule = &table.rules[rule_index];
        // Reject impossible selectors before walking declarations. A computed
        // row contains every Yes and Unknown rule in table order, including
        // competing rules whose value cannot be decomposed.
        let cached_state = if let Some(row) = &state_row {
            let Ok(position) = row.binary_search_by_key(&rule_index, |(index, _, _)| *index) else {
                continue;
            };
            Some(&row[position])
        } else {
            if rightmost_positive_definitely_no(rule, tree, element) {
                continue;
            }
            None
        };
        if rollback.is_some_and(|rollback| rollback_excludes_rule(rollback, table, rule, false)) {
            continue;
        }
        let Some(contribution) = contribution(rule, css_properties, shorthand_alias) else {
            continue;
        };
        let (state, reasons) = match cached_state {
            Some((_, state, reasons)) => (*state, reasons.as_ref().clone()),
            None => rule_state(
                rule,
                rule_index,
                table,
                tree,
                element,
                viewport,
                color_scheme,
            ),
        };
        if state == Tri::No {
            continue;
        }
        candidates.push(Candidate {
            state,
            reasons,
            rank: rank(table, rule, &contribution),
            rule_id: rule.id.clone(),
            contribution,
        });
    }
    if let Some(rule) = presentation_rule.as_ref()
        && !rollback.is_some_and(|rollback| rollback_excludes_rule(rollback, table, rule, true))
        && let Some(contribution) = contribution(rule, css_properties, shorthand_alias)
    {
        candidates.push(Candidate {
            state: Tri::Yes,
            reasons: Vec::new(),
            // Presentation attributes are author-origin, specificity-zero declarations
            // ordered before all other author declarations. The zero layer position is
            // lower than unlayered author CSS even when the cascade has no named layers.
            rank: (1, 0, [0, 0, 0], 0),
            rule_id: rule.id.clone(),
            contribution,
        });
    }
    if candidates.is_empty() {
        return Decision::Absent;
    }
    let exact: Vec<_> = candidates
        .iter()
        .filter(|candidate| candidate.state == Tri::Yes)
        .collect();
    let best_exact = exact.iter().map(|candidate| candidate.rank).max();
    let mut challenging: Vec<_> = candidates
        .iter()
        .filter(|candidate| {
            candidate.state == Tri::Maybe && best_exact.is_none_or(|best| candidate.rank >= best)
        })
        .collect();
    challenging.sort_by_key(|candidate| candidate.rank);
    if exact.is_empty() {
        if challenging.is_empty() {
            return Decision::Absent;
        }
    } else {
        let best = best_exact.expect("exact candidates have a best rank");
        let winners: Vec<_> = exact
            .iter()
            .filter(|candidate| candidate.rank == best)
            .collect();
        let first = winners[0];
        if winners
            .iter()
            .any(|candidate| candidate.contribution.value != first.contribution.value)
        {
            let reason = "multiple equally ranked built-CSS declarations remain tied".to_owned();
            return Decision::Unresolved {
                reason: reason.clone(),
                reasons: vec![reason],
                winner_from: None,
            };
        }
        if challenging.iter().all(|candidate| {
            candidate.contribution.value == first.contribution.value
                || same_substituted_border_style(
                    ctx,
                    &candidate.contribution,
                    &first.contribution.value,
                )
        }) {
            return Decision::Winner {
                value: first.contribution.value.as_ref().clone(),
                from: first.contribution.from.clone(),
                rule_id: first.rule_id.clone(),
                declaration_css_property: first.contribution.declaration_css_property.to_owned(),
            };
        }
    }
    if !challenging.is_empty() {
        let mut reasons = challenging
            .iter()
            .flat_map(|candidate| candidate.reasons.iter().cloned())
            .collect::<Vec<_>>();
        if reasons.is_empty() {
            reasons.push("an equally or higher ranked candidate remains uncertain".into());
        }
        reasons.sort();
        reasons.dedup();
        return Decision::Unresolved {
            reason: reasons[0].clone(),
            reasons,
            winner_from: None,
        };
    }
    Decision::Absent
}

pub(super) fn decide_simple(
    ctx: ElementCascadeCtx<'_>,
    candidate_rule_ids: &[String],
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
    extra_rule_ids: Option<&BTreeSet<String>>,
    candidate_cache_key: Option<usize>,
) -> Decision {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let decision = decide_simple_uncached(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        candidate_rule_ids,
        css_properties,
        shorthand_alias,
        extra_rule_ids,
        candidate_cache_key,
        None,
    );
    degrade_unknown_sheet_decision(table, tree.table_identity, decision, viewport, color_scheme)
}

pub(super) fn decide_simple_with_rollback(
    ctx: ElementCascadeCtx<'_>,
    candidate_rule_ids: &[String],
    css_properties: &BTreeSet<String>,
    shorthand_alias: Option<&str>,
    extra_rule_ids: Option<&BTreeSet<String>>,
    candidate_cache_key: Option<usize>,
    rollback: CascadeRollback,
) -> Decision {
    let ElementCascadeCtx {
        table,
        tree,
        element,
        viewport,
        color_scheme,
    } = ctx;
    let decision = decide_simple_uncached(
        ElementCascadeCtx {
            table,
            tree,
            element,
            viewport,
            color_scheme,
        },
        candidate_rule_ids,
        css_properties,
        shorthand_alias,
        extra_rule_ids,
        candidate_cache_key,
        Some(rollback),
    );
    degrade_unknown_sheet_decision(table, tree.table_identity, decision, viewport, color_scheme)
}
