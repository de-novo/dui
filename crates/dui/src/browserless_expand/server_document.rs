//! Owns rendering the HTML document of a route on its built server.

use super::{
    artifacts::path_in_project,
    routes::route_from_url,
    selected_state::{execution_overlay, layered_state, merge_objects},
};
use dui_ports::BrowserlessServerRenderJob;
use serde_json::{Map, Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

pub(super) struct ServerDocumentBudget {
    pub(super) timeout: Duration,
    pub(super) memory_cap_bytes: u64,
    pub(super) cancellation: Option<Arc<AtomicBool>>,
}

/// What the built server gave for a route.
pub(super) enum ServerAnswer {
    /// The document, in a directory that goes with it, and all that the worker reported.
    Document {
        directory: tempfile::TempDir,
        html: PathBuf,
        output: Value,
    },
    /// Another route of the application, where a browser goes with this answer.
    SentOn(String),
}

/// What the server worker needs to know of the build, the route and the selected state.
fn server_worker_state(
    project: &Path,
    route: &str,
    server: &Value,
    inputs: Option<&Value>,
    state: Option<&str>,
    build_output: &Path,
) -> Result<Value, String> {
    let mut read_roots = vec![build_output.to_path_buf()];
    if let Some(values) = server.get("dependencyRoots").and_then(Value::as_array) {
        for value in values.iter().filter_map(Value::as_str) {
            read_roots.push(path_in_project(project, value));
        }
    }
    let read_roots: Vec<Value> = read_roots
        .into_iter()
        .filter_map(|path| path.canonicalize().ok())
        .map(|path| json!(path.to_string_lossy()))
        .collect();
    let (_selected, environment, execution) = execution_overlay(inputs, state);
    let mut resources = Map::new();
    if let Some(values) = environment.get("resources").and_then(Value::as_object) {
        merge_objects(&mut resources, values);
    }
    if let Some(values) = execution.get("resources").and_then(Value::as_object) {
        merge_objects(&mut resources, values);
    }
    let project_root = project
        .canonicalize()
        .unwrap_or_else(|_| project.to_path_buf());
    let mut worker_state = json!({
        "environment": {"resources": resources},
        "serverReadRoots": read_roots,
        "serverRoute": server.get("route").and_then(Value::as_str).unwrap_or(route),
        "serverRouteMatcher": server.get("matcher").cloned().unwrap_or(Value::Null),
        "serverContract": server.get("contract").cloned().unwrap_or(Value::Null),
        "serverWorkingDirectory": project_root.to_string_lossy(),
    });
    if let Some(request) = execution.get("request").and_then(Value::as_object) {
        worker_state["request"] = Value::Object(request.clone());
    }
    if let Some(server_request) = execution
        .get("server")
        .and_then(Value::as_object)
        .and_then(|server| server.get("request"))
        .and_then(Value::as_object)
    {
        let target = worker_state
            .get_mut("request")
            .and_then(Value::as_object_mut)
            .ok_or_else(|| {
                format!(
                    "execution-input-missing: route {route}: the state gives \
                     execution.server.request without the execution.request it extends"
                )
            })?;
        merge_objects(target, server_request);
    }
    if let Some(provenance) = layered_state(inputs, state).and_then(|(_, entry)| {
        entry
            .get("provenance")
            .and_then(Value::as_object)
            .and_then(|provenance| provenance.get("request"))
            .cloned()
    }) {
        worker_state["requestProvenance"] = provenance;
    }
    Ok(worker_state)
}

pub(super) fn server_document_html(
    project: &Path,
    route: &str,
    server: &Value,
    inputs: Option<&Value>,
    state: Option<&str>,
    budget: ServerDocumentBudget,
) -> Result<ServerAnswer, String> {
    let entry = server.get("entry").and_then(Value::as_str).ok_or_else(|| {
        format!("execution-input-missing: route {route}: built server entry is not recorded")
    })?;
    let server_entry = path_in_project(project, entry);
    if !server_entry.is_file() {
        return Err(format!(
            "execution-input-missing: route {route}: built server entry is missing at {entry}"
        ));
    }
    let build_output = server
        .get("buildOutput")
        .and_then(Value::as_str)
        .unwrap_or(".next");
    let build_output = path_in_project(project, build_output);
    let worker_state = server_worker_state(project, route, server, inputs, state, &build_output)?;
    let request_url = route.to_owned();
    let job = BrowserlessServerRenderJob {
        build_output_root: build_output.canonicalize().unwrap_or(build_output),
        server_entry,
        request_url,
        state: worker_state,
        timeout: budget.timeout,
        memory_cap_bytes: budget.memory_cap_bytes,
        output_size_cap_bytes: 64 * 1024 * 1024,
        cancellation: budget.cancellation,
    };
    let mut renderer = dui_render_browserless::BrowserlessRenderer::new();
    let rendered = dui_ports::Renderer::render_browserless_server(&mut renderer, &job)
        .map_err(|error| error.to_string())?;
    let output = rendered.output;
    if let Some(next) = sent_on(route, &output) {
        return Ok(ServerAnswer::SentOn(next));
    }
    let html = rendered_html(route, &output)?;
    let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = directory.path().join("index.html");
    fs::write(&path, html).map_err(|error| error.to_string())?;
    Ok(ServerAnswer::Document {
        directory,
        html: path,
        output,
    })
}

/// The route of the same application that a redirect of the server names. A browser follows the
/// `Location` of these statuses with a new request.
fn sent_on(route: &str, output: &Value) -> Option<String> {
    let status = output["status"].as_u64()?;
    if !matches!(status, 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    let asked = url::Url::parse("https://dui.local")
        .ok()?
        .join(route)
        .ok()?;
    let next = asked.join(output["headers"]["location"].as_str()?).ok()?;
    (next.origin() == asked.origin()).then(|| route_from_url(next.as_str()))?
}

/// The document of a server render, or why it proves none.
fn rendered_html<'a>(route: &str, output: &'a Value) -> Result<&'a str, String> {
    if let Some(message) = output
        .get("error")
        .and_then(|error| error.get("message"))
        .and_then(Value::as_str)
    {
        let resource = output
            .get("error")
            .and_then(|error| error.get("resource"))
            .and_then(Value::as_str)
            .map(|resource| format!(" ({resource})"))
            .unwrap_or_default();
        let code = output
            .get("error")
            .and_then(|error| error.get("code"))
            .and_then(Value::as_str);
        let failure_code = if code == Some("memory-cap-exceeded") {
            "memory-cap-exceeded"
        } else {
            "execution-failed"
        };
        return Err(format!(
            "{failure_code}: route {route}: {message}{resource}"
        ));
    }
    if let Some(unresolved) = output
        .get("diagnostics")
        .and_then(|diagnostics| diagnostics.get("unresolvedInputs"))
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
    {
        let reason = unresolved
            .first()
            .and_then(|item| item.get("reason"))
            .and_then(Value::as_str)
            .unwrap_or("unresolved server input");
        return Err(format!("execution-input-missing: route {route}: {reason}"));
    }
    let status = output
        .get("status")
        .and_then(Value::as_u64)
        .unwrap_or_default();
    if !(200..400).contains(&status) {
        return Err(format!(
            "execution-failed: route {route}: built server returned status {status}"
        ));
    }
    let html = output
        .get("html")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if html.trim().is_empty() {
        return Err(format!(
            "execution-input-missing: route {route}: built server returned no HTML document"
        ));
    }
    Ok(html)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worker_state_for(execution: Value) -> Result<Value, String> {
        let directory = tempfile::tempdir().expect("project");
        let inputs = json!({"defaultState":"default","states":{"default":{"execution":execution}}});
        server_worker_state(
            directory.path(),
            "/account",
            &json!({}),
            Some(&inputs),
            None,
            directory.path(),
        )
    }

    #[test]
    fn a_redirect_inside_the_application_names_the_next_route() {
        let answer = |status: u64, location: &str| json!({"status":status,"headers":{"location":location},"html":""});
        let next = |status, location| sent_on("/account", &answer(status, location));
        assert_eq!(next(307, "/login?from=/account").as_deref(), Some("/login"));
        assert_eq!(next(302, "profile").as_deref(), Some("/profile"));
        assert_eq!(next(302, "https://elsewhere.test/login"), None);
        assert_eq!(next(200, "/login"), None);
        assert_eq!(
            sent_on("/account", &json!({"status":302,"headers":{}})),
            None
        );
    }

    #[test]
    fn server_request_fields_extend_the_request_of_the_state() {
        let state = worker_state_for(json!({
            "request":{"method":"GET"},
            "server":{"request":{"headers":{"x-tenant":"one"}}},
        }))
        .expect("state");
        assert_eq!(
            state["request"],
            json!({"method":"GET","headers":{"x-tenant":"one"}})
        );
    }

    #[test]
    fn server_request_fields_without_a_request_are_an_error_with_a_reason() {
        let reason = worker_state_for(json!({"server":{"request":{"method":"GET"}}}))
            .expect_err("nothing to extend");
        assert!(
            reason.starts_with("execution-input-missing: route /account:"),
            "{reason}"
        );
        assert!(reason.contains("execution.server.request"), "{reason}");
    }
}
