//! Owns the runs of a replay that leaves the screen it started on. The first run shows which step
//! left it and where that led. The screen itself is what a run of only the earlier steps shows, so
//! nothing of the destination enters its model.

use super::{
    action_replay::{self, BINDING},
    probe::shows_opened_component,
    probe_context::{ProbeContext, ProbeFailure},
    replay_page::{OpenedPage, opened_address},
};
use dui_core::{
    action_replay::{Departure, DepartureInputs, ReplayEvidence, ReplayPlan},
    source_model::SourceModel,
};
use dui_expand::replay_route::{StepAddresses, StepEnd, step_end};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// What the worker says about a step that changed the address or asked for another document. The
/// addresses hold private values and go no further than this file.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StepMoves {
    index: usize,
    reached: Vec<String>,
    refused: Option<String>,
    storage: BTreeSet<String>,
    session_storage: BTreeSet<String>,
    cookies: BTreeSet<String>,
    /// The page after the step, unless that is the last one of the plan.
    page: Option<Value>,
}

/// The context with only the steps before the one that left the screen, or nothing when all of
/// them stayed.
pub(super) fn steps_before(
    context: &ProbeContext,
    model: &SourceModel,
    component: &str,
    output: &mut Value,
) -> Result<Option<ProbeContext>, ProbeFailure> {
    let moves = output
        .as_object_mut()
        .and_then(|output| output.remove("replayMoves"));
    let binding = &context.state[BINDING];
    if binding["plan"].is_null() || action_replay::departed(&context.state) {
        return Ok(None);
    }
    let unproven =
        |reason: &str| ProbeFailure::without_output(format!("execution-proof-missing: {reason}"));
    // A run that broke before its first step has no replay to look at. Its own reason follows.
    let (Some(moves), Some(facts)) = (moves, output["replayFacts"].as_array().cloned()) else {
        return Ok(None);
    };
    let moves = Vec::<StepMoves>::deserialize(moves)
        .map_err(|_| unproven("invalid addresses of the replay"))?;
    let Some(opened) = opened_address(output)["settledUrl"].as_str() else {
        return Ok(None);
    };
    let opened = opened.to_owned();
    let site = output.pointer("/input/sitePrefix").cloned();
    for step in moves {
        let Some(fact) = facts.get(step.index) else {
            return Err(unproven("addresses without their replay step"));
        };
        // A selected time can be before the last of the moves.
        let seen = match (&step.refused, fact["navigation"].as_array()) {
            (None, Some(navigation)) => navigation.len(),
            (None, None) => 0,
            (Some(_), _) => step.reached.len(),
        };
        let end = step_end(
            model,
            StepAddresses {
                opened: &opened,
                reached: &step.reached[..seen.min(step.reached.len())],
                refused: step.refused.as_deref(),
                site: site.as_ref().and_then(Value::as_str),
            },
        );
        let there = match end {
            StepEnd::Stays => continue,
            StepEnd::Leaves(there) => there,
            StepEnd::Unmapped(there) => {
                let mut page = step.page.and_then(OpenedPage::of);
                if page.is_none() && step.index + 1 < facts.len() {
                    return Err(unproven("the page between two steps was not reported"));
                }
                if let Some(page) = &mut page {
                    page.exchange(output);
                }
                let is_shown = shows_opened_component(context, model, component, output);
                if let Some(page) = &mut page {
                    page.exchange(output);
                }
                if is_shown {
                    continue;
                }
                there
            }
        };
        let departure = Departure {
            step: step.index,
            route: there.route,
            to: there.to,
            via: there.via,
            inputs: DepartureInputs {
                query_keys: there.query_keys,
                storage: step.storage,
                session_storage: step.session_storage,
                cookies: step.cookies,
            },
        };
        let evidence = ReplayPlan::parse(&binding["plan"])
            .and_then(|plan| {
                let initial = binding["initialState"].as_str();
                plan.observe_until(
                    initial.ok_or("missing replay state")?,
                    &json!(facts[..=step.index]),
                    Some(departure),
                )
            })
            .map_err(unproven)?;
        return Ok(Some(departed(context, &evidence)));
    }
    Ok(None)
}

/// The context for the screen of a page that was drawn from a replay which left it.
pub(super) fn context_of_drawn(context: &ProbeContext, replay: &Value) -> Option<ProbeContext> {
    let evidence = ReplayEvidence::deserialize(replay).ok()?;
    evidence
        .departure
        .is_some()
        .then(|| departed(context, &evidence))
}

fn departed(context: &ProbeContext, evidence: &ReplayEvidence) -> ProbeContext {
    let step = evidence.departure.as_ref().map_or(0, |one| one.step);
    let mut next = with_steps(context, step);
    action_replay::set_departed(&mut next.state, evidence);
    next
}

fn with_steps(context: &ProbeContext, count: usize) -> ProbeContext {
    let mut next = context.clone();
    if let Some(steps) = next.state[BINDING]["plan"]["steps"].as_array_mut() {
        steps.truncate(count);
    }
    next
}
