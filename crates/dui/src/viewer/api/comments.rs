//! `/api/comments`: lists, adds, resolves and reopens review comments.

use crate::{
    comments,
    viewer::{
        http::{Request, Response},
        run_list::{list_archives, review_root},
        state::SharedState,
    },
};
use serde_json::{Map, Value, json};

pub(super) fn answer(request: &Request, state: &SharedState) -> Result<Response, Response> {
    request.require_same_origin()?;
    match request.method.as_str() {
        "GET" => list(request, state),
        "POST" => change(request, state),
        _ => Err(Response::empty(405)),
    }
}

fn list(request: &Request, state: &SharedState) -> Result<Response, Response> {
    let mut filter = Map::new();
    if let Some(project) = request.given("projectId") {
        filter.insert("projectId".into(), json!(project));
    }
    if let Some(run_key) = request.given("run") {
        let root = state
            .lock()
            .ok()
            .and_then(|guard| review_root(&guard, run_key))
            .ok_or_else(|| Response::error(404, "run-not-found"))?;
        filter.insert("run".into(), json!(root));
    }
    for name in ["status", "path"] {
        if let Some(value) = request.given(name) {
            filter.insert(name.into(), json!(value));
        }
    }
    if let Some(width) = request
        .query
        .get("width")
        .and_then(|width| width.parse::<u64>().ok())
    {
        filter.insert("width".into(), json!(width));
    }
    Ok(Response::from_reply(comments::list(&Value::Object(filter))))
}

fn change(request: &Request, state: &SharedState) -> Result<Response, Response> {
    let mut body = serde_json::from_slice::<Value>(&request.body)
        .ok()
        .filter(Value::is_object)
        .ok_or_else(|| Response::error(400, "invalid-json"))?;
    let reply = match body["op"].as_str() {
        Some("add") => {
            name_run_directory(&mut body, state)?;
            comments::add(&body)
        }
        Some("resolve") => comments::resolve(&body),
        Some("reopen") => comments::reopen(&body),
        _ => return Err(Response::error(400, "unknown-operation")),
    };
    if reply.is_ok()
        && let Ok(mut guard) = state.lock()
    {
        guard.audit_cache.clear();
    }
    Ok(Response::from_reply(reply))
}

/// Replaces the run key the viewer knows by the directory the comment store works with.
fn name_run_directory(body: &mut Value, state: &SharedState) -> Result<(), Response> {
    let Some(run_key) = body["run"].as_str().filter(|key| !key.is_empty()) else {
        return Ok(());
    };
    let archive = state
        .lock()
        .ok()
        .map(|guard| list_archives(&guard))
        .and_then(|archives| {
            archives
                .into_iter()
                .find(|archive| archive.run["key"].as_str() == Some(run_key))
        })
        .ok_or_else(|| Response::error(404, "run-not-found"))?;
    body["run"] = json!(archive.root.display().to_string());
    Ok(())
}
