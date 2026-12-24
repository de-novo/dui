//! `/api/audit`: the audit of a run, kept until its comments change.

use crate::{
    audit::audit_run,
    viewer::{
        http::{Request, Response},
        run_list::find_run,
        state::{SharedState, lock},
    },
};
use serde_json::json;

pub(super) fn answer(request: &Request, state: &SharedState) -> Result<Response, Response> {
    request.require_same_origin()?;
    request.require_get()?;
    let goal = request
        .query
        .get("goal")
        .and_then(|g| g.parse::<f64>().ok());
    let (run_key, root, cache_key, cached) = {
        let mut guard = lock(state)?;
        let (run_key, root) = find_run(&mut guard, request.given("run"))
            .ok_or_else(|| Response::error(404, "run-not-found"))?;
        let goal = goal.map_or("default".to_owned(), |goal| format!("{goal:.2}"));
        let cache_key = format!("{run_key}:{goal}");
        let cached = guard.audit_cache.get(&cache_key).cloned();
        (run_key, root, cache_key, cached)
    };
    if let Some(reply) = cached {
        return Ok(Response::json(200, &reply));
    }
    let reply = audit_run(&root, goal).map(|mut reply| {
        if let Some(fields) = reply.as_object_mut() {
            fields.remove("run");
            fields.insert("runKey".into(), json!(run_key));
        }
        if let Ok(mut guard) = state.lock() {
            guard.audit_cache.insert(cache_key, reply.clone());
        }
        reply
    });
    Ok(Response::from_reply(reply))
}
