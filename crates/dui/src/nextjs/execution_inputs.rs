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
    collections::BTreeMap,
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
    let mut staging = Staging {
        project,
        out,
        view: out.join(NEXT_EXECUTION_VIEW),
        server_app: app.join(".next/server/app"),
        server_entries: server_route_entries(&app),
        route_matchers: official_route_matchers(&app),
        server_contract: crate::server_contracts::contract("next")
            .and_then(|contract| contract.get("handler").cloned())
            .unwrap_or(Value::Null),
        app,
        copied_bytes: 0,
    };
    let routes: Vec<String> = model
        .screens
        .iter()
        .filter_map(|screen| screen.route.clone())
        .collect();
    let mut route_shells = serde_json::Map::new();
    let mut staged_any = false;
    for route in routes {
        let entry = match staging.shell_document(&route) {
            Ok(document) => {
                staged_any = true;
                staging.stage_shell(&route, &document, model)?
            }
            Err(reason) => staging.server_handler(&route, reason),
        };
        route_shells.insert(route, Value::Object(entry));
    }
    sort_document_ancestry(model);
    if staged_any {
        staging.copy_public_assets()?;
    }
    let Some(execution) = execution_object_mut(inputs) else {
        return Err(
            "cannot record Next.js execution evidence in the default sourceInputs state".into(),
        );
    };
    if staged_any {
        execution.insert("artifactRoot".into(), json!(NEXT_EXECUTION_VIEW));
        execution.insert("classicScripts".into(), json!("document-order"));
    }
    execution.insert("routeShells".into(), Value::Object(route_shells));
    Ok(())
}

/// Copies one app's build output into the archive and describes it per route.
struct Staging<'a> {
    project: &'a Path,
    out: &'a Path,
    view: PathBuf,
    app: PathBuf,
    server_app: PathBuf,
    server_entries: BTreeMap<String, String>,
    route_matchers: BTreeMap<String, Value>,
    server_contract: Value,
    copied_bytes: u64,
}

/// The prerendered HTML document of a route.
struct ShellDocument {
    name: String,
    source: PathBuf,
}

impl Staging<'_> {
    /// The prerendered document of the route, or why there is none.
    fn shell_document(&self, route: &str) -> Result<ShellDocument, String> {
        if !self.server_app.is_dir() {
            return Err(format!(
                "route {route}: no Next.js production build output was found at .next/server/app. Run `next build` and map again, or run `next dev` and open dui with `--server` and its address"
            ));
        }
        let name = route_shell_name(route);
        let source = self.server_app.join(&name);
        if source.is_file() {
            Ok(ShellDocument { name, source })
        } else {
            Err(format!(
                "route {route}: no prerendered HTML document was emitted at .next/server/app/{name}"
            ))
        }
    }

    fn stage_shell(
        &mut self,
        route: &str,
        document: &ShellDocument,
        model: &mut sm::SourceModel,
    ) -> Result<serde_json::Map<String, Value>, String> {
        let name = &document.name;
        let target = self.view.join("shells").join(name);
        copy_file_bounded(&document.source, &target, &mut self.copied_bytes)?;
        let mut entry = serde_json::Map::new();
        entry.insert(
            "html".into(),
            json!(format!("{NEXT_EXECUTION_VIEW}/shells/{name}")),
        );
        entry.insert("routeShell".into(), json!(true));
        if let Some(artifact) = crate::document_ancestry::artifact_path_for_html(&document.source)
            && artifact.is_file()
        {
            let ancestry =
                self.stage_document_ancestry(route, &document.source, &target, &artifact, model)?;
            entry.insert("documentAncestry".into(), ancestry);
        }
        Ok(entry)
    }

    /// Copies the build's ancestry mapping next to the shell when it proves the model's elements.
    fn stage_document_ancestry(
        &mut self,
        route: &str,
        source: &Path,
        target: &Path,
        artifact: &Path,
        model: &mut sm::SourceModel,
    ) -> Result<Value, String> {
        let (proofs, mapping_sha256) = match crate::document_ancestry::validate_shell_artifact(
            self.project,
            &self.app,
            model,
            route,
            source,
            artifact,
        ) {
            Ok(proven) => proven,
            Err(reason) => return Ok(json!({"status": "unverified", "reason": reason})),
        };
        let mapping_target = crate::document_ancestry::artifact_path_for_html(target)
            .ok_or_else(|| "invalid archived ancestry mapping path".to_owned())?;
        copy_file_bounded(artifact, &mapping_target, &mut self.copied_bytes)?;
        let mapping = mapping_target
            .strip_prefix(self.out)
            .map_err(|error| error.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let count = proofs.len();
        model.document_ancestry.extend(proofs);
        Ok(json!({
            "status": "proven",
            "mapping": mapping,
            "mappingSha256": mapping_sha256,
            "proofs": count,
        }))
    }

    /// A route without a document may still be answered by the build's own server entry.
    fn server_handler(&self, route: &str, reason: String) -> serde_json::Map<String, Value> {
        let mut entry = serde_json::Map::new();
        entry.insert("reason".into(), json!(reason));
        if let Some(server_entry) = self.server_entries.get(route)
            && let Some(build_output) = project_relative_path(self.project, &self.app.join(".next"))
        {
            let dependency_root =
                project_relative_path(self.project, &self.app.join("node_modules"));
            entry.insert(
                "server".into(),
                json!({
                    "buildOutput": build_output,
                    "entry": server_entry,
                    "dependencyRoots": dependency_root.into_iter().collect::<Vec<_>>(),
                    "route": route,
                    "matcher": self.route_matchers.get(route).cloned().unwrap_or(Value::Null),
                    "contract": self.server_contract,
                }),
            );
        }
        entry
    }

    fn copy_public_assets(&mut self) -> Result<(), String> {
        copy_directory_bounded(
            &self.app.join(".next/static"),
            &self.view.join("_next/static"),
            &mut self.copied_bytes,
        )?;
        copy_directory_bounded(&self.app.join("public"), &self.view, &mut self.copied_bytes)
    }
}

fn sort_document_ancestry(model: &mut sm::SourceModel) {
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
}
