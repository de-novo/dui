//! Decides the winning declaration of one property among its candidate rules.

use super::cache::ELEMENT_STATE_ROWS;
use super::candidates::Candidates;
use super::contribution::{Contribution, Rank, contribution};
use super::custom_properties::same_substituted_border_style;
use super::element_ctx::ElementCascadeCtx;
use super::evidence::unproven;
use super::evidence::{CandidateRuleIndices, CascadeRollback, Decision, Tri, unresolved_decision};
use super::precedence::{rank, rollback_excludes_rule};
use super::rule_lookup::{cached_candidate_rule_indices, rule_index_by_id};
use super::rule_state::rule_state;
use super::subject_index::rightmost_positive_definitely_no;
use super::unknown_sheets::degrade_unknown_sheet_decision;

/// A declaration of the property in a rule that matches the element or may match it.
struct Match<'a> {
    state: Tri,
    reasons: Vec<String>,
    rank: Rank,
    rule_id: String,
    contribution: Contribution<'a>,
}

/// Where each candidate rule stands in the table, or why there is no decision when the table
/// does not hold one.
fn all_rule_indices(
    ctx: ElementCascadeCtx<'_>,
    candidates: Candidates<'_>,
    cached: Option<&CandidateRuleIndices>,
) -> Result<Vec<usize>, String> {
    let of_place = |(place, rule_id): (usize, &str)| {
        cached
            .and_then(|indices| indices.by_place.get(place).copied().flatten())
            .or_else(|| rule_index_by_id(ctx.table, ctx.tree.table_identity, rule_id))
            .ok_or_else(|| format!("candidate rule {rule_id} is missing from the cascade table"))
    };
    let rule_ids = candidates.ordered_rule_ids().enumerate();
    rule_ids.map(of_place).collect()
}

/// Every candidate declaration that is not proven to miss the element, or why there
/// is no decision when the table does not hold a candidate rule.
fn matching_declarations<'a>(
    ctx: ElementCascadeCtx<'a>,
    candidates: Candidates<'a>,
    rollback: Option<CascadeRollback>,
) -> Result<Vec<Match<'a>>, String> {
    let contribution_of =
        |rule| contribution(rule, candidates.css_properties, candidates.shorthand_alias);
    let excluded = |rule, presentational| {
        rollback.is_some_and(|rollback| {
            rollback_excludes_rule(rollback, ctx.table, rule, presentational)
        })
    };
    let cached_rule_indices = candidates.cache_key.map(|key| {
        cached_candidate_rule_indices(ctx.table, ctx.tree.table_identity, candidates.rule_ids, key)
    });
    let state_row = ELEMENT_STATE_ROWS.with(|cache| {
        cache
            .borrow()
            .get(&(ctx.tree.evaluation_scope, ctx.element))
            .cloned()
    });
    // An element meets fewer rules than most properties have, so go from those of the element.
    let rule_indices = match (&cached_rule_indices, &state_row) {
        (Some(indices), Some(row))
            if candidates.extra_rule_ids.is_none() && indices.are_all_known() =>
        {
            indices.among(row.iter().map(|(rule, ..)| *rule))
        }
        _ => all_rule_indices(ctx, candidates, cached_rule_indices.as_deref())?,
    };
    let mut matches = Vec::new();
    for rule_index in rule_indices {
        let rule = &ctx.table.rules[rule_index];
        // Reject impossible selectors before walking declarations. A computed
        // row contains every Yes and Unknown rule in table order, including
        // competing rules whose value cannot be decomposed.
        let cached_state = if let Some(row) = &state_row {
            let Ok(position) = row.binary_search_by_key(&rule_index, |(index, _, _)| *index) else {
                continue;
            };
            Some(&row[position])
        } else {
            if rightmost_positive_definitely_no(rule, ctx.tree, ctx.element) {
                continue;
            }
            None
        };
        if excluded(rule, false) {
            continue;
        }
        let Some(contribution) = contribution_of(rule) else {
            continue;
        };
        let (state, reasons) = match cached_state {
            Some((_, state, reasons)) => (*state, reasons.as_ref().clone()),
            None => rule_state(rule, rule_index, ctx),
        };
        if state == Tri::No {
            continue;
        }
        matches.push(Match {
            state,
            reasons,
            rank: rank(ctx.table, rule, &contribution),
            rule_id: rule.id.clone(),
            contribution,
        });
    }
    if let Some(rule) = ctx.tree.element(ctx.element).presentation_rule.as_deref()
        && !excluded(rule, true)
        && let Some(contribution) = contribution_of(rule)
    {
        matches.push(Match {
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
    Ok(matches)
}

/// The best proven declaration, unless an unproven one of at least its rank may beat it
/// with another value.
fn winner_of(ctx: ElementCascadeCtx<'_>, matches: &[Match<'_>]) -> Decision {
    let exact = || matches.iter().filter(|found| found.state == Tri::Yes);
    let best = exact().map(|found| found.rank).max();
    let mut challenging: Vec<_> = matches
        .iter()
        .filter(|found| found.state == Tri::Maybe && best.is_none_or(|best| found.rank >= best))
        .collect();
    challenging.sort_by_key(|found| found.rank);
    let mut winners = exact().filter(|found| Some(found.rank) == best);
    if let Some(first) = winners.next() {
        let value = &first.contribution.value;
        if winners.any(|found| found.contribution.value != *value) {
            return unproven("multiple equally ranked built-CSS declarations remain tied");
        }
        if challenging.iter().all(|found| {
            found.contribution.value == *value
                || same_substituted_border_style(ctx, &found.contribution, value)
        }) {
            return Decision::Winner {
                value: value.as_ref().clone(),
                from: first.contribution.from.clone(),
                rule_id: first.rule_id.clone(),
                declaration_css_property: first.contribution.declaration_css_property.to_owned(),
            };
        }
    } else if challenging.is_empty() {
        return Decision::Absent;
    }
    let mut reasons = challenging
        .iter()
        .flat_map(|found| found.reasons.iter().cloned())
        .collect::<Vec<_>>();
    if reasons.is_empty() {
        reasons.push("an equally or higher ranked candidate remains uncertain".into());
    }
    reasons.sort();
    reasons.dedup();
    unresolved_decision(reasons[0].clone(), reasons)
}

impl ElementCascadeCtx<'_> {
    pub(super) fn decide_simple(self, candidates: Candidates<'_>) -> Decision {
        decide_after_rollback(self, candidates, None)
    }
}

/// The decision without the declarations `rollback` excludes.
pub(super) fn decide_after_rollback(
    ctx: ElementCascadeCtx<'_>,
    candidates: Candidates<'_>,
    rollback: Option<CascadeRollback>,
) -> Decision {
    let decision = match matching_declarations(ctx, candidates, rollback) {
        Ok(matches) => winner_of(ctx, &matches),
        Err(missing_rule) => unproven(&missing_rule),
    };
    degrade_unknown_sheet_decision(
        ctx.table,
        ctx.tree.table_identity,
        decision,
        ctx.viewport,
        ctx.color_scheme,
    )
}
