//! `/api/source-model`: the live model of a run's project and the execution of its components.

use crate::{
    browserless_expand::ExecuteTimeSelection,
    viewer::{
        execution::ExecutionWork,
        hot_reload::HotSession,
        http::{Request, Response},
        run_list::find_run,
        sessions::start_hot_session,
        state::{SharedState, lock},
    },
};
use serde_json::json;
use std::path::PathBuf;

pub(super) fn answer(request: &Request, state: &SharedState) -> Result<Response, Response> {
    request.require_same_origin()?;
    request.require_get()?;
    let requested = request.query.get("run").map(String::as_str);
    let (run_key, root) = find_run(&mut *lock(state)?, requested)
        .ok_or_else(|| Response::error(404, "run-not-found"))?;
    let (slot, may_execute) = {
        let mut state = lock(state)?;
        (
            state.hot_sessions.reserve(&run_key),
            state.execution_enabled,
        )
    };
    // Parse and validate once, outside the server lock. A simultaneous poll
    // and the first execution requests all wait for the same watcher.
    let session = slot
        .get_or_init(|| start_hot_session(&root, may_execute))
        .as_ref()
        .map_err(|(status, reason)| {
            if let Ok(mut guard) = state.lock() {
                guard.hot_sessions.discard_failed(&run_key, &slot);
            }
            Response::error(*status, reason)
        })?;
    let number = |name: &str| request.query.get(name)?.parse::<u64>().ok();
    let flag = |name: &str| request.query.get(name).is_some_and(|value| value != "0");
    let since = number("revision");
    if flag("execute") {
        return execute(request, state, session, root, since);
    }
    let body = session.response(since, number("statusRevision"), flag("wait"));
    Ok(Response::json(200, &body))
}

/// Queues one component state for execution, unless the client asks about an older model.
fn execute(
    request: &Request,
    state: &SharedState,
    session: &HotSession,
    archive_root: PathBuf,
    requested_revision: Option<u64>,
) -> Result<Response, Response> {
    let (execution_enabled, asset_root) = {
        let guard = lock(state)?;
        (
            guard.execution_enabled,
            guard.execution_assets.path().to_path_buf(),
        )
    };
    let (revision, model, source_edit_ns) = session
        .execution_snapshot()
        .ok_or_else(|| Response::error(500, "watch-state-poisoned"))?;
    if requested_revision.is_some_and(|requested| requested != revision) {
        return Ok(static_result(
            "stale",
            "source-model-revision-changed",
            revision,
        ));
    }
    if !execution_enabled {
        return Ok(static_result(
            "disabled",
            "execution-disabled-by-no-execute",
            revision,
        ));
    }
    let component = request
        .given("component")
        .ok_or_else(|| Response::error(400, "missing-component"))?;
    let length = |name: &str| {
        let value = request.query.get(name)?.parse::<f64>().ok()?;
        (value.is_finite() && value > 0.0).then_some(value)
    };
    let width = length("width").ok_or_else(|| Response::error(400, "missing-or-invalid-width"))?;
    let work = ExecutionWork {
        background: request
            .query
            .get("background")
            .is_some_and(|value| value == "1"),
        archive_root,
        asset_root,
        model,
        revision,
        source_edit_ns,
        host_language: crate::os_language::preferred_language(),
        host_scrollbar: crate::os_scrollbar::environment(),
        inputs_hash: None,
        component: component.to_owned(),
        screen: None,
        route: request.given("route").map(str::to_owned),
        state: request.given("state").map(str::to_owned),
        time: time_selection(request)?,
        width,
        height: length("height"),
    };
    Ok(Response::json(
        200,
        &session.execution_service().request(work),
    ))
}

/// Tells the client to keep the static result, and why.
fn static_result(status: &str, reason: &str, revision: u64) -> Response {
    Response::json(
        200,
        &json!({
            "status": "ok",
            "execution": {
                "status": status,
                "result": "static",
                "reason": reason,
                "modelRevision": revision,
            }
        }),
    )
}

fn time_selection(request: &Request) -> Result<ExecuteTimeSelection, Response> {
    match request.given("time") {
        None => Ok(ExecuteTimeSelection::default()),
        Some(value) => ExecuteTimeSelection::from_text(value)
            .ok_or_else(|| Response::error(400, "missing-or-invalid-time")),
    }
}
