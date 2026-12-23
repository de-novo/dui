//! The prerendered documents of a build and the inputs of its server entry.

use crate::failure;
use dui_core::source_model::SourceModel;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

fn execution_object_mut(inputs: &mut Value) -> Option<&mut serde_json::Map<String, Value>> {
    let default_state = inputs
        .get("defaultState")
        .and_then(Value::as_str)?
        .to_owned();
    let state = inputs
        .get_mut("states")?
        .as_object_mut()?
        .get_mut(&default_state)?
        .as_object_mut()?;
    if !state.contains_key("execution") {
        state.insert("execution".into(), json!({}));
    }
    state.get_mut("execution")?.as_object_mut()
}

// A route name is not a file capability. Require a single regular file
// under the original build, including all intermediate directories.
pub(super) fn archive_prerender(
    app: &Path,
    pages: &str,
    route: &str,
    out: &Path,
    remaining: &mut u64,
) -> Result<Value, String> {
    use std::io::Read;
    const MAX_FILE: u64 = 8 * 1024 * 1024;
    let unknown = || {
        format!("route {route}: prerendered document is missing, ambiguous or outside the build")
    };
    let name = route.strip_prefix('/').ok_or_else(unknown)?;
    if !name.is_empty()
        && (name.contains(['\\', '%', '?', '#'])
            || name.split('/').any(|part| matches!(part, "" | "." | "..")))
    {
        return Err(unknown());
    }
    if !Path::new(pages)
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
    {
        return Err(unknown());
    }
    let root = app.canonicalize().map_err(|_| unknown())?.join(pages);
    let paths = if name.is_empty() {
        vec![root.join("index.html")]
    } else {
        vec![
            root.join(format!("{name}.html")),
            root.join(name).join("index.html"),
        ]
    };
    let mut found = None;
    for path in paths {
        let metadata = match path.symlink_metadata() {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err(unknown()),
        };
        if found.is_some()
            || !metadata.is_file()
            || path.canonicalize().map_err(|_| unknown())? != path
        {
            return Err(unknown());
        }
        found = Some(path);
    }
    let path = found.ok_or_else(unknown)?;
    let limit = MAX_FILE.min(*remaining);
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|_| unknown())?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| unknown())?;
    if bytes.len() as u64 > limit {
        return Err(format!(
            "route {route}: prerendered document byte limit exceeded"
        ));
    }
    if bytes.is_empty() {
        return Err(unknown());
    }
    let digest = format!("{:x}", Sha256::digest(&bytes));
    fs::write(out.join(format!("asset-{digest}.bin")), &bytes)
        .map_err(|_| format!("route {route}: cannot archive prerendered document"))?;
    *remaining -= bytes.len() as u64;
    Ok(json!({"documentSha256":digest,"routeShell":true}))
}

pub(super) fn attach_server_execution_inputs(
    app: &Path,
    out: &Path,
    model: &SourceModel,
    inputs: &mut Value,
    discovery: &Value,
) -> Result<(), (u8, Value)> {
    let Some(contract) = discovery.get("serverContract").and_then(Value::as_object) else {
        return Ok(());
    };
    let Some(build_output) = contract.get("buildOutput").and_then(Value::as_str) else {
        return Ok(());
    };
    let Some(artifact_root) = contract.get("artifactRoot").and_then(Value::as_str) else {
        return Ok(());
    };
    let entry_path = contract.get("entry").and_then(Value::as_str).unwrap_or("");
    let server_entry = app.join(entry_path);
    let client = app.join(artifact_root);
    let dependency_roots = contract
        .get("dependencyRoots")
        .cloned()
        .unwrap_or_else(|| json!([]));
    let handler = contract.get("handler").cloned().unwrap_or(Value::Null);
    let route_matchers = discovery.get("routeMatchers").and_then(Value::as_object);
    let prerendered: std::collections::BTreeSet<&str> = discovery
        .pointer("/prerendered/added")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut remaining = 64 * 1024 * 1024;
    let mut shells = serde_json::Map::new();
    for screen in &model.screens {
        let Some(route) = screen.route.as_deref() else {
            continue;
        };
        if prerendered.contains(route)
            && let Some(pages) = contract.get("prerenderedPages").and_then(Value::as_str)
        {
            let entry = if client.is_dir() {
                archive_prerender(app, pages, route, out, &mut remaining)
                    .unwrap_or_else(|reason| json!({"reason":reason}))
            } else {
                json!({"reason":format!("route {route}: browser build output is missing")})
            };
            shells.insert(route.to_owned(), entry);
            continue;
        }
        let mut entry = serde_json::Map::new();
        if entry_path.is_empty() || !server_entry.is_file() {
            entry.insert(
                "reason".into(),
                json!(format!(
                    "route {route}: no built server entry was emitted at {entry_path}"
                )),
            );
        } else if !client.is_dir() {
            entry.insert(
                "reason".into(),
                json!(format!(
                    "route {route}: no browser build output was emitted at {artifact_root}"
                )),
            );
        } else {
            entry.insert(
                "reason".into(),
                json!(format!(
                    "route {route}: no prerendered HTML document was emitted by the build"
                )),
            );
            entry.insert(
                "server".into(),
                json!({
                    "buildOutput": build_output,
                    "entry": entry_path,
                    "dependencyRoots": dependency_roots,
                    "route": route,
                    "matcher": route_matchers.and_then(|rows| rows.get(route)).cloned().unwrap_or(Value::Null),
                    "contract": handler,
                }),
            );
        }
        shells.insert(route.to_owned(), Value::Object(entry));
    }
    let Some(execution) = execution_object_mut(inputs) else {
        return Err(failure(
            3,
            "cannot record server execution evidence in the default sourceInputs state",
        ));
    };
    execution.insert("artifactRoot".into(), json!(artifact_root));
    execution.insert("routeShells".into(), Value::Object(shells));
    Ok(())
}
