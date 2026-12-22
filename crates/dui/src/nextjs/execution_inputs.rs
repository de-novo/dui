//! Stages the production build output of each route as execution inputs of the archive.

use super::{
    build_output::{
        NEXT_EXECUTION_MAX_FILE_BYTES, official_route_matchers, route_shell_name,
        server_route_entries,
    },
    discovery::app_root,
};
use dui_core::source_model as sm;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

const NEXT_EXECUTION_VIEW: &str = "browserless-next";
const NEXT_EXECUTION_MAX_TOTAL_BYTES: u64 = 256 * 1024 * 1024;

fn project_relative_path(project: &Path, path: &Path) -> Option<String> {
    let project = project.canonicalize().ok()?;
    let path = path.canonicalize().ok()?;
    path.strip_prefix(project)
        .ok()
        .map(|path| path.to_string_lossy().replace('\\', "/"))
}

fn copy_file_bounded(source: &Path, target: &Path, total: &mut u64) -> Result<bool, String> {
    let metadata = fs::metadata(source).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Ok(false);
    }
    let len = metadata.len();
    if len > NEXT_EXECUTION_MAX_FILE_BYTES
        || total.saturating_add(len) > NEXT_EXECUTION_MAX_TOTAL_BYTES
    {
        return Err(format!(
            "Next.js execution assets exceed the bounded archive size at {}",
            source.display()
        ));
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    fs::copy(source, target).map_err(|error| error.to_string())?;
    *total += len;
    Ok(true)
}

fn copy_directory_bounded(source: &Path, target: &Path, total: &mut u64) -> Result<(), String> {
    if !source.is_dir() {
        return Ok(());
    }
    let mut stack = vec![source.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let mut children: Vec<PathBuf> = fs::read_dir(&directory)
            .map_err(|error| error.to_string())?
            .flatten()
            .map(|entry| entry.path())
            .collect();
        children.sort();
        for path in children {
            // Build output is normally plain files and directories. Links are not followed:
            // execution evidence must stay inside the inspected build tree.
            if path.is_symlink() {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let relative = path
                .strip_prefix(source)
                .map_err(|error| error.to_string())?;
            copy_file_bounded(&path, &target.join(relative), total)?;
        }
    }
    Ok(())
}

fn execution_state_mut(inputs: &mut Value) -> Option<&mut serde_json::Map<String, Value>> {
    inputs
        .get_mut("states")?
        .as_object_mut()?
        .get_mut("default")?
        .as_object_mut()
}

fn execution_object_mut(inputs: &mut Value) -> Option<&mut serde_json::Map<String, Value>> {
    let state = execution_state_mut(inputs)?;
    if state.get("execution").is_some() && !state.get("execution").is_some_and(Value::is_object) {
        return None;
    }
    state
        .entry("execution")
        .or_insert_with(|| json!({}))
        .as_object_mut()
}

pub(super) fn attach_execution_inputs(
    project: &Path,
    out: &Path,
    model: &mut sm::SourceModel,
    inputs: &mut Value,
) -> Result<(), String> {
    let app = app_root(project)?;
    let server_app = app.join(".next/server/app");
    let static_dir = app.join(".next/static");
    let view = out.join(NEXT_EXECUTION_VIEW);
    let mut route_shells = serde_json::Map::new();
    let build_missing = !server_app.is_dir();
    let server_entries = server_route_entries(&app);
    let route_matchers = official_route_matchers(&app);
    let server_contract = crate::server_contracts::contract("next")
        .and_then(|contract| contract.get("handler").cloned())
        .unwrap_or(Value::Null);
    let mut staged_routes = 0usize;
    let mut total = 0u64;
    for screen in &model.screens {
        let Some(route) = screen.route.as_deref() else {
            continue;
        };
        let shell_name = route_shell_name(route);
        let source = server_app.join(&shell_name);
        let mut entry = serde_json::Map::new();
        if build_missing {
            entry.insert(
                "reason".into(),
                json!(format!(
                    "route {route}: no Next.js production build output was found at .next/server/app"
                )),
            );
        } else if !source.is_file() {
            entry.insert(
                "reason".into(),
                json!(format!(
                    "route {route}: no prerendered HTML document was emitted at .next/server/app/{shell_name}"
                )),
            );
        } else {
            let target = view.join("shells").join(&shell_name);
            copy_file_bounded(&source, &target, &mut total)?;
            entry.insert(
                "html".into(),
                json!(format!("{NEXT_EXECUTION_VIEW}/shells/{shell_name}")),
            );
            entry.insert("routeShell".into(), json!(true));
            if let Some(artifact) = crate::document_ancestry::artifact_path_for_html(&source)
                && artifact.is_file()
            {
                match crate::document_ancestry::validate_shell_artifact(
                    project, &app, model, route, &source, &artifact,
                ) {
                    Ok((proofs, mapping_sha256)) => {
                        let mapping_target = crate::document_ancestry::artifact_path_for_html(
                            &target,
                        )
                        .ok_or_else(|| "invalid archived ancestry mapping path".to_owned())?;
                        copy_file_bounded(&artifact, &mapping_target, &mut total)?;
                        let mapping = mapping_target
                            .strip_prefix(out)
                            .map_err(|error| error.to_string())?
                            .to_string_lossy()
                            .replace('\\', "/");
                        let count = proofs.len();
                        model.document_ancestry.extend(proofs);
                        entry.insert(
                            "documentAncestry".into(),
                            json!({
                                "status": "proven",
                                "mapping": mapping,
                                "mappingSha256": mapping_sha256,
                                "proofs": count,
                            }),
                        );
                    }
                    Err(reason) => {
                        entry.insert(
                            "documentAncestry".into(),
                            json!({
                                "status": "unverified",
                                "reason": reason,
                            }),
                        );
                    }
                }
            }
            staged_routes += 1;
        }
        if !entry.contains_key("html")
            && let Some(server_entry) = server_entries.get(route)
        {
            let build_output = project_relative_path(project, &app.join(".next"));
            let dependency_root = project_relative_path(project, &app.join("node_modules"));
            if let Some(build_output) = build_output {
                entry.insert(
                    "server".into(),
                    json!({
                        "buildOutput": build_output,
                        "entry": server_entry,
                        "dependencyRoots": dependency_root.into_iter().collect::<Vec<_>>(),
                        "route": route,
                        "matcher": route_matchers.get(route).cloned().unwrap_or(Value::Null),
                        "contract": server_contract,
                    }),
                );
            }
        }
        route_shells.insert(route.to_owned(), Value::Object(entry));
    }
    model.document_ancestry.sort_by(|left, right| {
        (&left.route, &left.parent.element, &left.child.element).cmp(&(
            &right.route,
            &right.parent.element,
            &right.child.element,
        ))
    });
    model.document_ancestry.dedup_by(|left, right| {
        left.route == right.route
            && left.parent.element == right.parent.element
            && left.child.element == right.child.element
    });
    if staged_routes > 0 {
        copy_directory_bounded(&static_dir, &view.join("_next/static"), &mut total)?;
        copy_directory_bounded(&app.join("public"), &view, &mut total)?;
    }
    let Some(execution) = execution_object_mut(inputs) else {
        return Err(
            "cannot record Next.js execution evidence in the default sourceInputs state".into(),
        );
    };
    if staged_routes > 0 {
        execution.insert("artifactRoot".into(), json!(NEXT_EXECUTION_VIEW));
        execution.insert("classicScripts".into(), json!("document-order"));
    }
    execution.insert("routeShells".into(), Value::Object(route_shells));
    Ok(())
}
