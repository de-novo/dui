//! `/api/live`: the shown screen as the developer's running server has it.

use crate::viewer::{
    execution::ExecutionWork,
    http::{JSON, NO_STORE, Request, Response},
    live::{LiveServer, View},
    run_list::find_run,
    sessions::start_hot_session,
    state::{SharedState, lock},
};

pub(super) fn answer(request: &Request, state: &SharedState) -> Result<Response, Response> {
    let live = server(request, state)?;
    let view = view(request)?;
    if !live.shows(&view) {
        let work = work(&view, state)?;
        live.show(view, work);
    }
    let since = request.query.get("since").and_then(|n| n.parse().ok());
    live.wait(since)
        .map(|body| Response::json(200, &body))
        .ok_or_else(|| Response::error(500, "live-state-unavailable"))
}

/// The model of one numbered picture; a newer picture replaces it.
pub(super) fn model(request: &Request, state: &SharedState) -> Result<Response, Response> {
    let live = server(request, state)?;
    request
        .query
        .get("number")
        .and_then(|number| number.parse().ok())
        .and_then(|number| live.model(number))
        .map(|bytes| Response::new(200, JSON, NO_STORE, bytes.to_vec()))
        .ok_or_else(|| Response::error(404, "picture-replaced"))
}

fn server(request: &Request, state: &SharedState) -> Result<LiveServer, Response> {
    request.require_same_origin()?;
    request.require_get()?;
    lock(state)?
        .live
        .clone()
        .ok_or_else(|| Response::error(404, "no-server"))
}

fn view(request: &Request) -> Result<View, Response> {
    let given = |name: &str| {
        let value = request.given(name).map(str::to_owned);
        value.ok_or_else(|| Response::error(400, "missing-run-or-screen"))
    };
    let length = |name: &str| {
        let value = request.given(name).and_then(|value| value.parse().ok());
        value
            .filter(|value: &f64| value.is_finite() && *value > 0.0)
            .ok_or_else(|| Response::error(400, "missing-or-invalid-size"))
    };
    Ok(View {
        run: given("run")?,
        screen: given("screen")?,
        width: length("width")?,
        height: length("height")?,
    })
}

/// The execution of the screen, against the model that the source has now.
fn work(view: &View, state: &SharedState) -> Result<ExecutionWork, Response> {
    let (run_key, archive_root) = find_run(&mut *lock(state)?, Some(&view.run))
        .ok_or_else(|| Response::error(404, "run-not-found"))?;
    let slot = lock(state)?.hot_sessions.reserve(&run_key);
    let session = slot
        .get_or_init(|| start_hot_session(&archive_root))
        .as_ref()
        .map_err(|(status, reason)| {
            if let Ok(mut guard) = state.lock() {
                guard.hot_sessions.discard_failed(&run_key, &slot);
            }
            Response::error(*status, reason)
        })?;
    let (revision, model, source_edit_ns) = session
        .execution_snapshot()
        .ok_or_else(|| Response::error(500, "watch-state-poisoned"))?;
    let screen = model
        .source()
        .screens
        .iter()
        .find(|screen| screen.id == view.screen)
        .ok_or_else(|| Response::error(404, "screen-not-found"))?;
    let mut work = ExecutionWork {
        background: false,
        asset_root: lock(state)?.execution_assets.path().to_path_buf(),
        component: screen.component.clone(),
        route: screen.route.clone(),
        state: None,
        time: Default::default(),
        width: view.width,
        height: Some(view.height),
        revision,
        source_edit_ns,
        host_language: crate::os_language::preferred_language(),
        inputs_hash: None,
        archive_root,
        model: std::sync::Arc::clone(&model),
    };
    work.fix_inputs()
        .map_err(|reason| Response::error(500, reason))?;
    Ok(work)
}
