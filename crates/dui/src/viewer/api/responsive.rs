//! `/api/responsive`: drives live screens of the Vite project in which the viewer was started.

use crate::{
    Reply, failure, live,
    viewer::{
        http::{Request, Response},
        json_file::read_optional_json,
        run_list::list_archives,
        state::SharedState,
    },
};
use serde_json::{Value, json};

/// Accepts commands only from the viewer's own page on this computer.
pub(super) fn answer(request: &Request, state: &SharedState) -> Result<Response, Response> {
    let host = request.header("host").unwrap_or_default();
    let loopback = request.local_addr.is_some_and(|addr| {
        host == addr.to_string() || host == format!("localhost:{}", addr.port())
    });
    if request.method != "POST"
        || !loopback
        || request.header("origin") != Some(&format!("http://{host}"))
        || request.header("content-type") != Some("application/json")
    {
        return Err(Response::json(403, &json!({"reason": "forbidden-origin"})));
    }
    let reply = serde_json::from_slice(&request.body)
        .map_err(|_| failure(2, "invalid-json"))
        .and_then(|body| command(state, &body));
    Ok(Response::from_reply(reply))
}

fn command(state: &SharedState, body: &Value) -> Reply {
    let lock = || state.lock().map_err(|_| failure(3, "viewer-unavailable"));
    let op = body["op"].as_str().unwrap_or_default();
    if op == "open" {
        let (project, root) = {
            let guard = lock()?;
            let archive = list_archives(&guard)
                .into_iter()
                .find(|a| a.run["key"] == body["run"] && a.run["responsiveAvailable"] == true)
                .ok_or_else(|| failure(2, "project-unavailable"))?;
            (
                guard
                    .live_project
                    .clone()
                    .ok_or_else(|| failure(2, "project-unavailable"))?,
                archive.root,
            )
        };
        let mut request = json!({"op":"open","project":project,"run":root,"cell":body["cell"],"webLayoutOnly":true,"requestId":body["requestId"]});
        // Map archives used route discovery. Explicit runs use the trusted local manifest.
        let manifest = project.join("dui.json");
        let archived = read_optional_json(&root.join("manifest.json")).unwrap_or_default();
        if manifest.is_file() && archived.get("screenDiscovery").is_none() {
            request["manifest"] = json!(manifest);
        }
        let opened = live::command(&request)?;
        if let Some(id) = opened["session"].as_str() {
            lock()?.responsive_sessions.insert(id.into());
        }
        return Ok(opened);
    }
    let id = body["session"]
        .as_str()
        .ok_or_else(|| failure(2, "missing-session"))?;
    if !lock()?.responsive_sessions.contains(id)
        || !matches!(
            op,
            "layout" | "resize" | "sample" | "fill" | "frame" | "close"
        )
    {
        return Err(failure(2, "session-unavailable"));
    }
    let result = live::command(body);
    if op == "close" {
        lock()?.responsive_sessions.remove(id);
    }
    result
}
