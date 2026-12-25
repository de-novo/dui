//! Owns which state a card shows when its own state draws nothing: the first of the others that
//! the screen offers and that draws. Its name stands on the card, with the reason beside it.
//!
//! An application can ask its backend before it draws anything, and no backend answers here. An
//! empty card would say nothing about such a screen, although its design for that case is known.

use super::{
    backend_requests::{REQUEST_STATES, waiting_requests},
    evidence_values::record_evidence,
    probe_context::ProbeFailure,
    request::{ExecutionPreparation, PrepareModelRequest, PreparedExpansion},
    tree_validation::MOUNT_UNPROVEN,
    visible::{Page, draws_nothing},
};
use crate::source_inputs::{is_loading_state, with_generated_state};
use dui_core::source_model::{self as sm, SourceModel};
use dui_expand::ExpandOptions;
use serde_json::{Value, json};

/// The evidence that says why a page has nothing to see.
const DRAWS_NOTHING: &str = "drawsNothing";

type Prepared<'a> = Result<ExecutionPreparation<'a>, (u8, Value)>;

/// `own`, or the first other state that draws when `own` is the default and draws nothing. The
/// answers of a backend come before their empty lists, and these before an error; what a page
/// shows while it waits is not what it is for. A state that is asked for by its name is shown as
/// it is.
pub(super) fn first_that_draws<'a>(
    request: &PrepareModelRequest<'_>,
    own: ExecutionPreparation<'a>,
    prepare: impl Fn(&PrepareModelRequest<'_>) -> Prepared<'a>,
) -> Prepared<'a> {
    let evidence = own.evidence.as_ref();
    let Some(reason) = evidence.and_then(|evidence| evidence[DRAWS_NOTHING].as_str()) else {
        return Ok(own);
    };
    if request.state.is_some() {
        return Ok(own);
    }
    let report = request.options.report_path.as_deref();
    let own_report = report.and_then(|path| std::fs::read(path).ok());
    for name in others(evidence) {
        let inputs = with_generated_state(request.inputs.cloned(), Some(&name));
        let other = prepare(&PrepareModelRequest {
            inputs: inputs.as_ref(),
            state: Some(&name),
            ..*request
        });
        if let Ok(other) = other
            && other.failure.is_none()
            && other
                .evidence
                .as_ref()
                .is_none_or(|evidence| evidence[DRAWS_NOTHING].is_null())
        {
            return Ok(labelled(other, request, &name, reason));
        }
    }
    if let (Some(path), Some(report)) = (report, own_report) {
        // The report belongs to the state that is shown.
        std::fs::write(path, report).map_err(|error| crate::failure(2, &error.to_string()))?;
    }
    Ok(own)
}

/// The other states that a run offered, in the order in which a card tries them.
fn others(evidence: Option<&Value>) -> Vec<String> {
    let offered = evidence.and_then(|evidence| evidence[REQUEST_STATES].as_array());
    let mut names: Vec<String> = offered
        .into_iter()
        .flatten()
        .filter_map(|name| name.as_str().map(str::to_owned))
        .filter(|name| !is_loading_state(name))
        .collect();
    names.sort_by_key(|name| name.ends_with("@error"));
    names
}

/// `other` with its name on the screen that was asked for.
fn labelled<'a>(
    mut other: ExecutionPreparation<'a>,
    request: &PrepareModelRequest<'_>,
    name: &str,
    reason: &str,
) -> ExecutionPreparation<'a> {
    let shown = sm::ShownState {
        name: name.to_owned(),
        reason: reason.to_owned(),
    };
    let route = request.options.route.as_deref();
    let is_asked = |component: &str, own: Option<&str>| {
        component == request.component && (route.is_none() || own == route)
    };
    let label = |model: &mut SourceModel| {
        for screen in &mut model.screens {
            if is_asked(&screen.component, screen.route.as_deref()) {
                screen.shown_state = Some(shown.clone());
            }
        }
    };
    label(other.model.to_mut());
    match &mut other.expanded {
        Some(PreparedExpansion::Expanded(expanded)) => label(&mut expanded.model),
        Some(PreparedExpansion::Cached { model, .. }) => {
            for screen in model["screens"].as_array_mut().into_iter().flatten() {
                let component = screen["component"].as_str().unwrap_or_default();
                if is_asked(component, screen["route"].as_str()) {
                    screen["shownState"] = json!(shown);
                }
            }
        }
        None => {}
    }
    other.evidence.get_or_insert_with(|| json!({}))["shownState"] = json!(shown);
    other
}

/// Notes in a run that its page has nothing to see, and what it waits for.
pub(super) fn note_empty_page(output: &mut Value, model: &SourceModel, options: &ExpandOptions) {
    // Only another answer of a backend could draw more.
    if !output[REQUEST_STATES].is_null() && draws_nothing(model, &Page::of(options)) {
        let reason = empty_page_reason(output);
        record_evidence(output, DRAWS_NOTHING, json!(reason));
    }
}

/// The same for a run that failed because its client drew nothing at all.
pub(super) fn note_unmounted_page(failure: &mut ProbeFailure) {
    if let Some(output) = &failure.output
        && failure.reason.starts_with(MOUNT_UNPROVEN)
    {
        let reason = empty_page_reason(output);
        failure.reason = format!("{}; {reason}", failure.reason);
        failure.evidence.get_or_insert_with(|| json!({}))[DRAWS_NOTHING] = json!(reason);
    }
}

fn empty_page_reason(output: &Value) -> String {
    let waiting = waiting_requests(output);
    if waiting.is_empty() {
        "it draws nothing".to_owned()
    } else {
        format!("it draws nothing while it waits for {}", waiting.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::others;
    use serde_json::json;

    #[test]
    fn a_card_tries_the_empty_lists_before_the_error_and_never_the_loading() {
        let offered = json!({"requestStates":["a@loading","a@error","a@empty"]});
        assert_eq!(others(Some(&offered)), ["a@empty", "a@error"]);
        assert!(others(None).is_empty());
    }
}
