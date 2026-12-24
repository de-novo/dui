//! Owns a page that draws nothing until its first requests end. No backend answers here, so a run
//! that only waits would never show it.

use super::{
    pending_requests::{
        context_with_response_mocks, derived_response_mocks_for, observed_pending_requests,
        response_mocks_absent_from_state,
    },
    probe_context::{ProbeContext, ProbeFailure},
};
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};

/// What the next run gets, after one that drew nothing while requests waited: the answers whose
/// shape the source proves, or else an end of every request, as a browser without the backend has
/// it. `None` when the requests are not what the page waits for, or when a state decides about them.
pub(super) fn context_with_ended_requests(
    context: &ProbeContext,
    model: &SourceModel,
    failure: &ProbeFailure,
) -> Option<ProbeContext> {
    if !failure.reason.starts_with("execution-mount-unproven")
        || !context.state["environment"]["requests"].is_null()
    {
        return None;
    }
    let output = failure.output.as_ref()?;
    if observed_pending_requests(output, &context.base_url).is_empty() {
        return None;
    }
    let (proven, _) =
        derived_response_mocks_for(model, &context.project_root, &context.base_url, output);
    let mocks = response_mocks_absent_from_state(context, &proven);
    if !mocks.is_empty() {
        return Some(context_with_response_mocks(context, &mocks));
    }
    let mut next = context.clone();
    next.state["environment"]
        .as_object_mut()?
        .insert("requests".into(), json!("failed"));
    next.without_backend = true;
    Some(next)
}

/// The mocked value of a screen that is drawn with requests that end without an answer.
pub(super) fn ended_requests_value(context: &ProbeContext) -> Option<Value> {
    context.without_backend.then(|| {
        json!({
            "expression": "execution.requests",
            "value": "failed",
            "provenance": "mock: the backend did not answer, and the page draws nothing before its requests end",
        })
    })
}
