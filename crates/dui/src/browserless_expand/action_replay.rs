//! Isolate live action commands from boot data. Only the verified observation
//! of the ordered prefix is attached to the execution and to the model.

mod observations;
use super::evidence_values::record_evidence;
use dui_core::action_replay::ReplayPlan;
use dui_core::{action_replay::ActionKind, state_machine::recorded::Action};
use serde_json::{Value, json};

pub(super) const BINDING: &str = "_duiReplay";

/// The selected state is existing model input. Neither boot data nor page
/// scripts can supply a replacement plan or precomputed observation.
pub(super) fn bind(
    state: &mut Value,
    selected: &str,
    raw: Option<&Value>,
) -> Result<(), &'static str> {
    let fields = state.as_object_mut().ok_or("invalid worker input")?;
    fields.remove(BINDING);
    if let Some(raw) = raw {
        let plan = ReplayPlan::parse(raw)?;
        fields.insert(BINDING.into(), json!({"initialState":selected,"plan":plan}));
    }
    Ok(())
}

pub(super) fn exploring(state: &Value) -> bool {
    state[BINDING]["observe"] == true
}

/// Bind a synthetic suffix to a private copy of the checked user plan.
/// Without either, the observer sees only the initial page.
pub(super) fn bind_path(
    state: &mut Value,
    selected: &str,
    raw: Option<&Value>,
    suffix: Option<&[Action]>,
) -> Result<(), &'static str> {
    let Some(suffix) = suffix else {
        return bind(state, selected, raw);
    };
    bind(state, selected, raw)?;
    let binding = &mut state[BINDING];
    if !suffix.is_empty() {
        if raw.is_none() {
            *binding = json!({"initialState":selected,"plan":{"id":"explore","steps":[]}});
        }
        let plan = &mut binding["plan"];
        let steps = plan["steps"].as_array_mut().ok_or("invalid replay steps")?;
        for action in suffix {
            let mut next = json!(action);
            if action.kind == ActionKind::Input {
                next["sampleId"] = json!("synthetic");
                next["value"] = json!("sample");
            }
            steps.push(next);
        }
        ReplayPlan::parse(plan)?;
    }
    binding["observe"] = json!(true);
    Ok(())
}

/// During follow, the page reports the commands only when it opens. A later
/// document comes from an edit. Re-execute the plan against that revision
/// before converting the document, even if the first report was coalesced.
pub(super) fn needs_fresh_page(state: &Value, output: &Value) -> bool {
    state.get(BINDING).is_some() && output.get("replayFacts").is_none()
}

/// Reopening a kept page yields raw worker facts. Equal HTML and loaded
/// files say nothing about a click that only moved focus or made a request.
pub(super) fn matches_opening(state: &Value, shown: Option<&Value>, opened: &Value) -> bool {
    let Some(binding) = state.get(BINDING) else {
        return shown.is_none() && opened.get("replayFacts").is_none();
    };
    shown.is_some_and(|previous| {
        observe(binding, opened.get("replayFacts")).is_ok_and(|current| previous == &current)
    })
}

pub(super) fn record(state: &Value, output: &mut Value) -> Result<(), &'static str> {
    let facts = output.as_object_mut().and_then(|o| o.remove("replayFacts"));
    let Some(binding) = state.get(BINDING) else {
        if facts.is_some() || output.get("replay").is_some() {
            return Err("unexpected replay result");
        }
        return Ok(());
    };
    if binding.get("plan").is_some() {
        record_evidence(output, "replay", observe(binding, facts.as_ref())?);
    } else if !exploring(state) || facts.is_some() {
        return Err("unexpected replay observations");
    }
    if exploring(state) {
        observations::record(output, binding.get("schedule"))?;
        if let Some(selectors) = binding.get("selectors") {
            let matches = crate::source_inputs::variants::matches(selectors, output)?;
            record_evidence(output, "observedVariants", json!(matches));
        }
    }
    Ok(())
}

fn observe(binding: &Value, facts: Option<&Value>) -> Result<Value, &'static str> {
    let plan = ReplayPlan::parse(&binding["plan"])?;
    let initial = binding["initialState"]
        .as_str()
        .ok_or("missing replay state")?;
    Ok(json!(
        plan.observe(initial, facts.ok_or("missing replay result")?)?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_html_does_not_hide_a_different_action_or_broken_report_on_reopen() {
        let mut state = json!({});
        let plan = json!({"id":"apply","steps":[{"kind":"click","targetId":"save"}]});
        bind(&mut state, "guest", Some(&plan)).expect("plan");
        let opened = json!({"html":"Busy","replayFacts":[{"index":0,"result":"disabled"}]});
        let mut drawn = opened.clone();
        record(&state, &mut drawn).expect("initial evidence");
        let previous = drawn.get("replay");
        assert!(matches_opening(&state, previous, &opened));
        let mut fresh = opened.clone();
        fresh["replayFacts"][0]["result"] = json!("missing");
        assert!(!matches_opening(&state, previous, &fresh));
        fresh["replayFacts"] = json!([]);
        assert!(!matches_opening(&state, previous, &fresh));
        assert!(!matches_opening(&state, None, &opened));
        assert!(matches_opening(&json!({}), None, &json!({"html":"Busy"})));
    }

    #[test]
    fn a_changed_document_requires_its_own_replay_even_with_the_same_text() {
        let state = json!({"_duiReplay":{"initialState":"guest"}});
        let opened = json!({"text":"Busy","replayFacts":[{"index":0,"result":"disabled"}]});
        let edited = json!({"text":"Busy"});
        assert!(!needs_fresh_page(&state, &opened));
        assert!(needs_fresh_page(&state, &edited));
        assert!(!needs_fresh_page(&json!({}), &edited));
    }

    #[test]
    fn boot_data_cannot_supply_or_replace_an_action_sequence() {
        let mut state = json!({"_duiReplay":{"steps":["untrusted"]}});
        bind(&mut state, "default", None).expect("no plan");
        assert!(state.get(BINDING).is_none());
        assert!(record(&state, &mut json!({"replayFacts":[]})).is_err());
        let plan = json!({"id":"apply","steps":[{"kind":"click","targetId":"save"}]});
        bind(&mut state, "default", Some(&plan)).expect("plan");
        let mut missing = json!({"metrics":{}});
        assert!(record(&state, &mut missing).is_err());
        let mut result = json!({"metrics":{},"replayFacts":[{"index":0,"result":"disabled"}]});
        record(&state, &mut result).expect("evidence");
        assert_eq!(result["replay"]["steps"][0]["outcome"], "disabled");
        assert_eq!(result["replay"], result["metrics"]["replay"]);
        assert!(result.get("replayFacts").is_none());
    }
}
