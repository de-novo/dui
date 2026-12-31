//! `/api/live`: the screens of a run as the developer's running server has them.

use super::built;
use crate::viewer::{
    http::{JSON, NO_STORE, Request, Response},
    live::{Frame, ScreenSource, Shown, TooManySizes},
    run_list::find_run,
    sessions::start_hot_session,
    state::{SharedState, lock},
};

fn require_viewer(request: &Request) -> Result<(), Response> {
    request.require_same_origin()?;
    if !request.names_loopback()
        || request
            .header("sec-fetch-site")
            .is_some_and(|site| site.eq_ignore_ascii_case("cross-site"))
    {
        return Err(Response::error(403, "forbidden-origin"));
    }
    request.require_get()
}

pub(super) fn answer(request: &Request, state: &SharedState) -> Result<Response, Response> {
    require_viewer(request)?;
    let Some(live) = lock(state)?.live.clone() else {
        return built::answer(request, state);
    };
    let shown = shown(request)?;
    if !live.show(&shown) {
        let source = source(&shown.frame, state)?;
        live.draw(&shown, source)
            .map_err(|TooManySizes| Response::error(503, "too-many-window-sizes"))?;
    }
    let since = request.query.get("since").and_then(|n| n.parse().ok());
    live.wait(&shown.frame, since)
        .map(|body| Response::json(200, &body))
        .ok_or_else(|| Response::error(500, "live-state-unavailable"))
}

/// The model of one numbered picture; a newer picture replaces it.
pub(super) fn model(request: &Request, state: &SharedState) -> Result<Response, Response> {
    picture(request, state).map(|bytes| Response::new(200, JSON, NO_STORE, bytes.to_vec()))
}

pub(super) fn picture(
    request: &Request,
    state: &SharedState,
) -> Result<std::sync::Arc<[u8]>, Response> {
    require_viewer(request)?;
    let Some(live) = lock(state)?.live.clone() else {
        return built::model(request, state);
    };
    request
        .query
        .get("number")
        .and_then(|number| number.parse().ok())
        .and_then(|number| live.model(number))
        .ok_or_else(|| Response::error(404, "picture-replaced"))
}

fn shown(request: &Request) -> Result<Shown, Response> {
    let (frame, screen) = view(request)?;
    Ok(Shown {
        frame,
        screen,
        viewer: request.given("viewer").unwrap_or_default().to_owned(),
        tries: (request.given("tries"))
            .and_then(|tries| tries.parse().ok())
            .unwrap_or(0),
    })
}

/// What the viewer draws, and the screen it shows.
pub(super) fn view(request: &Request) -> Result<(Frame, String), Response> {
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
    let frame = Frame {
        run: given("run")?,
        width: length("width")?,
        height: length("height")?,
    };
    Ok((frame, given("screen")?))
}

pub(super) fn source(frame: &Frame, state: &SharedState) -> Result<ScreenSource, Response> {
    let (run_key, archive_root) = find_run(&mut *lock(state)?, Some(&frame.run))
        .ok_or_else(|| Response::error(404, "run-not-found"))?;
    let (slot, may_execute) = {
        let mut state = lock(state)?;
        (
            state.hot_sessions.reserve(&run_key),
            state.execution_enabled,
        )
    };
    let session = slot
        .get_or_init(|| start_hot_session(&archive_root, may_execute))
        .as_ref()
        .map_err(|(status, reason)| {
            if let Ok(mut guard) = state.lock() {
                guard.hot_sessions.discard_failed(&run_key, &slot);
            }
            Response::error(*status, reason)
        })?;
    Ok(ScreenSource {
        session: session.clone(),
        asset_root: lock(state)?.execution_assets.path().to_path_buf(),
        archive_root,
    })
}

#[cfg(test)]
mod tests {
    use crate::viewer::{
        assets::ViewerAssets,
        test_support::{get_with_headers, state},
    };

    #[test]
    fn served_limits_check_both_live_endpoints() {
        let empty = tempfile::tempdir().expect("empty archive");
        let state = state(vec![empty.path().to_owned()]);
        for path in ["/api/live?run=missing", "/api/live/model"] {
            for (headers, expected) in [
                ("", 403),
                ("Host: {addr}\r\nOrigin: http://{addr}\r\n", 404),
                ("Host: other.example\r\n", 403),
                ("Host: {addr}\r\nSec-Fetch-Site: cross-site\r\n", 403),
                ("Host: {addr}\r\nOrigin: http://other.example\r\n", 403),
                ("Host: {addr}\r\nSec-Fetch-Site: same-origin\r\n", 404),
                ("Host: {addr}\r\n", 404),
                ("Host: localhost:{port}\r\n", 404),
            ] {
                let response = get_with_headers(&state, &ViewerAssets::EmbeddedGpui, path, headers);
                assert!(
                    response.starts_with(&format!("HTTP/1.1 {expected} ")),
                    "{path} {headers}: {response}"
                );
            }
        }
    }
}
