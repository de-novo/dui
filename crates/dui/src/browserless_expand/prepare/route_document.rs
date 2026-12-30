//! Owns which route is executed and the prerendered document recorded for it.

use super::{
    super::{
        hashing::file_sha256,
        request::ExecuteOptions,
        routes::{
            RedirectExpectation, redirect_expectation, route_for_component,
            selected_route_for_component,
        },
    },
    stop::Stop,
};
use dui_core::source_model::SourceModel;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

pub(super) struct RouteChoice {
    pub(super) route: Option<String>,
    pub(super) redirect: Option<RedirectExpectation>,
}

pub(super) fn choose_route(
    model: &SourceModel,
    component: &str,
    options: &ExecuteOptions,
    state_url: bool,
) -> Result<RouteChoice, Stop> {
    let route = if state_url || (options.base_url.is_some() && options.route.is_none()) {
        route_for_component(model, component)
    } else {
        selected_route_for_component(model, component, options.route.as_deref())
            .map_err(Stop::fallback)?
    };
    // A declared redirect source is executed as requested and proven at its target (#915).
    let redirect = if !state_url
        && options.route.is_some()
        && let Some(route) = route.as_deref()
    {
        redirect_expectation(model, component, route).map_err(Stop::fallback)?
    } else {
        None
    };
    Ok(RouteChoice { route, redirect })
}

/// The prerendered HTML evidence of the executed route.
#[derive(Default)]
pub(super) struct RouteShell {
    pub(super) is_shell: bool,
    pub(super) archived_document: Option<PathBuf>,
    pub(super) archived_route: Option<String>,
    /// The route and the built server that renders its document.
    pub(super) server: Option<(String, Value)>,
}

/// Reads the shell recorded for `route` and points `execution` at its document.
pub(super) fn apply_route_shell(
    execution: &mut Map<String, Value>,
    route: Option<String>,
    archive: &Path,
    options: &ExecuteOptions,
) -> Result<RouteShell, Stop> {
    let mut shell = RouteShell::default();
    // A running server gave the document already. What a build has for the route, or lacks, says
    // nothing about it.
    let Some(route) = route.filter(|_| !options.served) else {
        return Ok(shell);
    };
    let Some(shells) = execution.get("routeShells").and_then(Value::as_object) else {
        return Ok(shell);
    };
    let Some(entry) = shells.get(&route).and_then(Value::as_object) else {
        return Err(Stop::fallback(format!(
            "execution-input-missing: route {route}: no prerendered HTML evidence was recorded for this route"
        )));
    };
    if let Some(reason) = entry.get("reason").and_then(Value::as_str) {
        let Some(server) = entry.get("server") else {
            return Err(Stop::fallback(format!("execution-input-missing: {reason}")));
        };
        shell.server = Some((route, server.clone()));
        shell.is_shell = true;
        return Ok(shell);
    }
    if let Some(digest) = entry.get("documentSha256")
        && options.html.is_none()
    {
        shell.archived_document = Some(archived_document(archive, digest)?);
        if execution.get("routingMode").is_none() {
            shell.archived_route = Some(route);
        }
    }
    shell.is_shell = entry.get("routeShell").and_then(Value::as_bool) == Some(true);
    let html = entry.get("html").and_then(Value::as_str).map(str::to_owned);
    let root = entry
        .get("artifactRoot")
        .and_then(Value::as_str)
        .map(str::to_owned);
    if let Some(html) = html {
        execution.insert("html".into(), json!(html));
    }
    if let Some(root) = root {
        execution.insert("artifactRoot".into(), json!(root));
    }
    Ok(shell)
}

fn archived_document(archive: &Path, digest: &Value) -> Result<PathBuf, Stop> {
    let Some(digest) = digest
        .as_str()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    else {
        return Err(Stop::fallback(
            "execution-input-missing: invalid archived document digest",
        ));
    };
    let file = archive.join(format!("asset-{digest}.bin"));
    if !file
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= 8 * 1024 * 1024)
        || file_sha256(&file).as_deref() != Some(digest)
    {
        return Err(Stop::fallback(
            "execution-input-missing: archived route document missing or changed",
        ));
    }
    Ok(file)
}
