//! `/api/live`: the screens of a run as the developer's running server has them.

use super::built;
use crate::viewer::{
    http::{JSON, NO_STORE, Request, Response},
    json_file::read_optional_json,
    live::{Frame, LiveServer, ScreenSource, Shown, TooManySizes},
    run_list::{find_run, project_of_latest},
    server_search::ServerSearch,
    sessions::start_hot_session,
    state::{SharedState, lock},
};
use serde_json::Value;
use std::path::Path;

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
    let given = lock(state)?.live.clone();
    let live = match given {
        Some(live) => live,
        None => {
            let search = search(request, state)?;
            let found = || search.as_ref().and_then(ServerSearch::server);
            if let Some(live) = found() {
                live
            } else {
                let built = built::answer(request, state, || found().is_some())?;
                match found() {
                    Some(live) => live,
                    None => return Ok(built),
                }
            }
        }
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
    require_viewer(request)?;
    let servers = servers(state)?;
    request
        .query
        .get("number")
        .and_then(|number| number.parse().ok())
        .and_then(|number| servers.iter().find_map(|live| live.model(number)))
        .map(|bytes| Response::new(200, JSON, NO_STORE, bytes.to_vec()))
        .ok_or_else(|| Response::error(404, "picture-replaced"))
}

/// The servers that pictures come from.
fn servers(state: &SharedState) -> Result<Vec<LiveServer>, Response> {
    let state = lock(state)?;
    let found = state.searches.values().flatten();
    let servers: Vec<_> = state
        .live
        .iter()
        .cloned()
        .chain(found.filter_map(ServerSearch::server))
        .collect();
    if servers.is_empty() {
        return Err(Response::error(404, "no-server"));
    }
    Ok(servers)
}

/// The search for the server of the asked run. An older run stays as it was when it was made, to
/// be compared with; the server has what its project is now.
fn search(request: &Request, state: &SharedState) -> Result<Option<ServerSearch>, Response> {
    let mut state = lock(state)?;
    if !state.execution_enabled {
        return Ok(None);
    }
    let Some((run, archive)) = find_run(&mut state, request.given("run")) else {
        return Ok(None);
    };
    if let Some(known) = state.searches.get(&run) {
        return Ok(known.clone());
    }
    let search = project_of_latest(&state, &run)
        .map(|project| ServerSearch::new(&project, &routes(&archive), state.servers.clone()));
    state.searches.insert(run, search.clone());
    Ok(search)
}

/// The paths of the screens in the saved model.
fn routes(archive: &Path) -> Vec<String> {
    let model = read_optional_json(&archive.join("source-model.json")).unwrap_or_default();
    let screens = model["screens"].as_array().into_iter().flatten();
    let route = |screen: &Value| screen["route"].as_str().map(str::to_owned);
    screens.filter_map(route).collect()
}

/// What the viewer draws, and the screen it shows. One that does not name itself is the same as
/// every other one that does not.
fn shown(request: &Request) -> Result<Shown, Response> {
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
    Ok(Shown {
        frame,
        screen: given("screen")?,
        viewer: request.given("viewer").unwrap_or_default().to_owned(),
    })
}

fn source(frame: &Frame, state: &SharedState) -> Result<ScreenSource, Response> {
    let (run_key, archive_root) = find_run(&mut *lock(state)?, Some(&frame.run))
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
    fn explicit_server_and_static_only_never_schedule_discovery() {
        use crate::viewer::{live::LiveServer, test_support::get};
        use std::fs;

        let folder = tempfile::tempdir().expect("folder");
        let project = folder.path().canonicalize().expect("project");
        let run = project.join("archive");
        fs::create_dir(&run).expect("archive");
        let meta = serde_json::json!({"worktree": project, "timestampMs": 1});
        fs::write(run.join("snapshot.json"), meta.to_string()).expect("snapshot");
        fs::write(run.join("graph.json"), "{}").expect("graph");
        fs::write(run.join("source-model.json"), r#"{"screens":[]}"#).expect("model");
        let shared = state(vec![run]);
        let assets = ViewerAssets::EmbeddedGpui;
        shared.lock().expect("state").live_project = Some(project);
        // Without execution only the archive can answer.
        assert!(get(&shared, &assets, "/api/live").starts_with("HTTP/1.1 200 "));
        {
            let mut viewer = shared.lock().expect("state");
            assert!(viewer.searches.is_empty());
            viewer.execution_enabled = true;
            let origin = crate::served_page::local_origin("http://127.0.0.1:1").expect("origin");
            viewer.live = Some(LiveServer::new(origin));
        }
        // The explicit server path requires a screen, before any connection is opened.
        assert!(get(&shared, &assets, "/api/live").starts_with("HTTP/1.1 400 "));
        assert!(shared.lock().expect("state").searches.is_empty());
    }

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
