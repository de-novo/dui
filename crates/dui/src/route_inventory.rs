//! Browserless framework route-inventory archives. Framework-specific extraction lives in
//! the TypeScript adapter; this shell validates the neutral model and publishes it.
use crate::browserless_execution::{
    execute_browserless_probe, node_program, run_bounded, step_failure,
};
use crate::{Reply, analysis, archive, failure, replay::io};
use dui_core::source_model::{Diagnostic, Language, SourceFile, SourceModel};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, path::Path, process::Command, time::Duration};

const PROBE_GLOBAL: &str = "__duiFrameworkRouteProbe";

fn run_inventory_step(
    script: &Path,
    project: &Path,
    work: &Path,
    mode: &str,
) -> Result<Value, (u8, Value)> {
    let mut command = Command::new(node_program());
    command
        .arg("--max-old-space-size=512")
        .arg(script)
        .arg(mode)
        .arg(project)
        .arg(work)
        .current_dir(work)
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", work);
    let output = run_bounded(
        &mut command,
        Duration::from_secs(30),
        "framework route inventory",
    )
    .map_err(|e| step_failure("framework route inventory failed", &e))?;
    if !output.status.success() {
        return Err(failure(
            3,
            &format!(
                "framework route inventory failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| failure(3, &e.to_string()))
}

fn checked_body(body: Value) -> Result<Value, (u8, Value)> {
    if body["status"] == "error" {
        let message = body["message"]
            .as_str()
            .unwrap_or("unknown extraction error");
        return Err(failure(
            3,
            &format!("framework route inventory failed: {message}"),
        ));
    }
    if body["status"] != "ok" {
        return Err(failure(
            3,
            "framework route inventory returned an unknown status",
        ));
    }
    Ok(body)
}

fn write_json(path: &Path, value: &Value) -> Result<(), (u8, Value)> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| failure(3, &e.to_string()))?;
    fs::write(path, bytes).map_err(io)
}

fn package_declares_framework(project: &Path) -> bool {
    let Ok(text) = fs::read_to_string(project.join("package.json")) else {
        return false;
    };
    let Ok(package) = serde_json::from_str::<Value>(&text) else {
        return false;
    };
    crate::stacks::package_declares_any(&package, crate::stacks::route_inventory_packages(), true)
}

fn extract(project: &Path) -> Result<Option<(SourceModel, Value)>, (u8, Value)> {
    // Unrelated projects must not need a Node installation merely to answer `unsupported`.
    // Framework projects repeat the exact detection in the adapter; this static prefilter only
    // avoids spawning that tooling for projects that cannot match its package evidence.
    if !package_declares_framework(project) {
        return Ok(None);
    }
    let work = tempfile::tempdir().map_err(io)?;
    let script = work.path().join("inventory.mjs");
    fs::write(
        &script,
        include_str!(concat!(env!("OUT_DIR"), "/route-inventory/inventory.mjs")),
    )
    .map_err(io)?;
    fs::write(
        work.path().join("server-contracts.json"),
        include_str!("../../../rules/server-render.json"),
    )
    .map_err(io)?;
    fs::write(
        work.path().join("stacks-metadata.json"),
        crate::stacks::METADATA_JSON,
    )
    .map_err(io)?;
    fs::write(
        work.path().join("build-configs.json"),
        include_str!(concat!(env!("OUT_DIR"), "/stacks-build-configs.json")),
    )
    .map_err(io)?;
    fs::write(
        work.path().join("route-records.json"),
        include_str!(concat!(env!("OUT_DIR"), "/stacks-route-records.json")),
    )
    .map_err(io)?;

    let prepared = run_inventory_step(&script, project, work.path(), "prepare")?;
    if prepared["status"] == "unsupported" {
        return Ok(None);
    }
    let prepared = checked_body(prepared)?;
    let preparation = prepared.get("preparation").cloned().unwrap_or(Value::Null);
    let artifact_root = preparation
        .get("artifactRoot")
        .and_then(Value::as_str)
        .map(std::path::PathBuf::from)
        .ok_or_else(|| {
            failure(
                3,
                "framework route inventory did not prepare an artifact root",
            )
        })?;
    let module = preparation
        .get("module")
        .and_then(Value::as_str)
        .unwrap_or("/probe-entry.js")
        .to_owned();
    let html = work.path().join("index.html");
    fs::write(&html, "<!doctype html><html><body></body></html>").map_err(io)?;

    let execution = execute_browserless_probe(
        artifact_root,
        html,
        Some(module),
        Some(project.to_path_buf()),
        Some(PROBE_GLOBAL.into()),
        Duration::from_secs(10),
    )
    .map_err(|error| step_failure("framework route inventory execution failed", &error))?;
    let probe = execution
        .output
        .get("probe")
        .cloned()
        .unwrap_or(Value::Null);
    write_json(&work.path().join("probe.json"), &probe)?;
    let execution_evidence = json!({
        "errors": execution.output.get("errors").cloned().unwrap_or(Value::Null),
        "moduleError": execution.output.get("moduleError").cloned().unwrap_or(Value::Null),
        "modules": execution.output.get("modules").cloned().unwrap_or(Value::Null),
        "network": execution.output.get("network").cloned().unwrap_or(Value::Null),
    });
    write_json(
        &work.path().join("execution-evidence.json"),
        &execution_evidence,
    )?;

    let body = checked_body(run_inventory_step(
        &script,
        project,
        work.path(),
        "finalize",
    )?)?;
    let text = serde_json::to_string(&body["model"]).map_err(|e| failure(3, &e.to_string()))?;
    let model = SourceModel::from_json(&text).map_err(|errors| {
        failure(
            3,
            &format!(
                "framework route inventory produced an invalid model: {}",
                errors
                    .iter()
                    .take(8)
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        )
    })?;
    Ok(Some((model, body["discovery"].clone())))
}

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
fn archive_prerender(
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

fn attach_server_execution_inputs(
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

fn compiler_fact_diagnostic(model: &mut SourceModel, message: String) {
    if model.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "compiler-oracle-unavailable" && diagnostic.message == message
    }) {
        return;
    }
    model.diagnostics.push(Diagnostic {
        code: "compiler-oracle-unavailable".into(),
        message,
        location: None,
    });
}

fn project_relative_fact_path(path: &Path) -> Option<String> {
    if path.is_absolute() {
        return None;
    }
    let mut parts = Vec::new();
    for component in path.components() {
        let std::path::Component::Normal(part) = component else {
            return None;
        };
        parts.push(part.to_string_lossy().into_owned());
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn compiler_resolved_project_path(app: &Path, path: &Path) -> Option<String> {
    let full = path.canonicalize().ok()?;
    if !full.is_file() {
        return None;
    }
    project_relative_fact_path(full.strip_prefix(app).ok()?)
}

fn typescript_program_imports(app: &Path, row: &dui_ports::CompilerFileFacts) -> Vec<String> {
    row.resolutions
        .iter()
        .filter(|(request, _)| !request.ends_with(".css") && !request.ends_with(".json"))
        .filter_map(|(_, resolution)| {
            let dui_ports::CompilerModuleResolution::File {
                path,
                is_external_library,
                ..
            } = resolution
            else {
                return None;
            };
            if *is_external_library {
                return None;
            }
            compiler_resolved_project_path(app, path)
        })
        .filter(|path| !path_in_node_modules(path))
        .collect()
}

fn path_in_node_modules(path: &str) -> bool {
    Path::new(path)
        .components()
        .any(|part| part.as_os_str() == "node_modules")
}

fn ensure_typescript_fact_file(
    app: &Path,
    model: &mut SourceModel,
    relative: &str,
    imports: Vec<String>,
) -> Result<(), String> {
    let imports = imports.into_iter().collect::<BTreeSet<_>>();
    if let Some(file) = model.files.iter_mut().find(|file| file.path == relative) {
        if !imports.is_empty() {
            file.imports = imports.iter().cloned().collect();
        }
        return Ok(());
    }
    let bytes = fs::read(app.join(relative))
        .map_err(|error| format!("cannot read compiler fact source {relative}: {error}"))?;
    model.files.push(SourceFile {
        path: relative.to_owned(),
        language: Language::Typescript,
        sha256: format!("{:x}", Sha256::digest(&bytes)),
        imports: imports.into_iter().collect(),
    });
    model
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    Ok(())
}

fn extend_unique_by_id<T>(target: &mut Vec<T>, incoming: Vec<T>, id: impl Fn(&T) -> &str) {
    let mut seen = target
        .iter()
        .map(|row| id(row).to_owned())
        .collect::<BTreeSet<_>>();
    for row in incoming {
        if seen.insert(id(&row).to_owned()) {
            target.push(row);
        }
    }
    target.sort_by(|left, right| id(left).cmp(id(right)));
}

fn merge_typescript_program_facts(
    app: &Path,
    model: &mut SourceModel,
    rows: Vec<dui_ports::CompilerFileFacts>,
) {
    for row in rows {
        if !row.in_program {
            continue;
        }
        let Some(file) = row.file.as_deref() else {
            compiler_fact_diagnostic(
                model,
                "TypeScript program facts unavailable: the compiler service returned a program fact row without its source file".into(),
            );
            continue;
        };
        let Some(relative) = project_relative_fact_path(file) else {
            compiler_fact_diagnostic(
                model,
                format!(
                    "TypeScript program facts unavailable: compiler fact source {} is not a project-relative file",
                    file.display()
                ),
            );
            continue;
        };
        let imports = typescript_program_imports(app, &row);
        if let Err(error) = ensure_typescript_fact_file(app, model, &relative, imports) {
            compiler_fact_diagnostic(
                model,
                format!("TypeScript program facts unavailable: {error}"),
            );
            continue;
        }
        extend_unique_by_id(&mut model.session_reads, row.session_reads, |row| &row.id);
        extend_unique_by_id(&mut model.session_writes, row.session_writes, |row| &row.id);
        extend_unique_by_id(&mut model.fetch_reads, row.fetch_reads, |row| &row.id);
    }
}

// Route-inventory adapters prove routes from framework build evidence, but they do not
// parse framework component markup. The project's own tsconfig still defines the official
// TypeScript program for its plain TypeScript modules; scan exactly those source files for
// the same compiler-proven browser facts TSX extraction already records.
fn apply_typescript_program_facts(app: &Path, model: &mut SourceModel) {
    let tsconfig = app.join("tsconfig.json");
    if !tsconfig.is_file() {
        compiler_fact_diagnostic(
            model,
            "TypeScript program facts unavailable: tsconfig.json does not exist at the project root".into(),
        );
        return;
    }
    let start = dui_lang_typescript::semantic_oracle::TypeScriptSemanticOracle
        .type_service_detailed(
            app,
            &tsconfig,
            crate::tsx_map::semantic_memory_cap_bytes(),
            crate::tsx_map::semantic_timeout(),
        );
    let start = match start {
        Ok(start) => start,
        Err(error) => {
            compiler_fact_diagnostic(
                model,
                format!(
                    "TypeScript program facts unavailable: compiler service startup failed: {error}"
                ),
            );
            return;
        }
    };
    let Some(mut service) = start.service else {
        compiler_fact_diagnostic(
            model,
            format!(
                "TypeScript program facts unavailable: {}",
                start
                    .unavailable_reason
                    .unwrap_or_else(|| "compiler service did not report ready".into())
            ),
        );
        return;
    };
    match service.inspect_program_files(&[], false) {
        Ok(rows) => merge_typescript_program_facts(app, model, rows),
        Err(error) => compiler_fact_diagnostic(
            model,
            format!(
                "TypeScript program facts unavailable: tsconfig.json compiler program inspection failed: {error}"
            ),
        ),
    }
}

/// Graph edges for declared redirects. A redirect source is not a screen node, so the edge
/// names it by route; `target` is present only when the declared chain reaches one screen.
pub(crate) fn redirect_graph_edges(model: &SourceModel) -> Vec<Value> {
    use dui_core::source_model::{RedirectResolution, resolve_redirect};
    model
        .redirect_edges
        .iter()
        .map(|edge| {
            let mut out = json!({
                "kind":"redirectsTo",
                "source":edge.id,
                "from":edge.from,
                "modelRedirect":edge.id,
                "origin":edge.origin,
                "evidence":edge.evidence,
                "location":edge.location,
            });
            match resolve_redirect(model, &edge.from) {
                RedirectResolution::Screen { chain, screen } => {
                    out["target"] = json!(screen);
                    out["chain"] = json!(chain);
                }
                RedirectResolution::Unknown { chain, reason } => {
                    out["chain"] = json!(chain);
                    out["reason"] = json!(reason);
                }
                RedirectResolution::NotRedirect => {}
            }
            out
        })
        .collect()
}

fn projection(model: &SourceModel, mut discovery: Value) -> (Vec<Value>, Value) {
    let nodes: Vec<_> = model
        .screens
        .iter()
        .map(|screen| {
            let mut node = json!({
                "id":screen.id,
                "kind":"screen",
                "label":screen
                    .route
                    .as_ref()
                    .or(screen.route_template.as_ref())
                    .unwrap_or(&screen.name),
                "name":screen.name,
                "component":screen.component,
                "location":screen.location,
                "sourceModel":true,
            });
            if let Some(template) = &screen.route_template {
                node["routeTemplate"] = json!(template);
            }
            if !screen.layout_chain.is_empty() {
                node["layoutChain"] = json!(screen.layout_chain);
            }
            node
        })
        .collect();
    if discovery.is_null() {
        discovery = json!({"kind":"framework-route-inventory"});
    }
    discovery["declared"] = json!(nodes.len());
    discovery["redirectEdges"] = json!(model.redirect_edges.len());
    discovery["diagnostics"] = json!(model.diagnostics);
    (nodes, discovery)
}

/// Publish a source-model archive for a framework whose router inventory is exposed by
/// generated build evidence or executable route configuration. Unsupported projects return
/// `None`; recognized projects with unavailable or invalid evidence fail explicitly.
pub(crate) fn publish_if_supported(project: &Path) -> Result<Option<Reply>, (u8, Value)> {
    let profile = crate::surface::read_project_profile(project)?;
    let source_selection_only = profile
        .as_object()
        .is_some_and(|fields| fields.keys().all(|key| key == "appRoot"));
    if !source_selection_only {
        return Ok(None);
    }
    let app = match profile["appRoot"].as_str() {
        Some(relative) => {
            let candidate = project.join(relative).canonicalize().map_err(io)?;
            if !candidate.starts_with(project) || !candidate.is_dir() {
                return Err(failure(
                    2,
                    "appRoot must name a directory inside the project",
                ));
            }
            candidate
        }
        None => project.to_path_buf(),
    };
    let Some((mut model, discovery)) = extract(&app)? else {
        return Ok(None);
    };
    apply_typescript_program_facts(&app, &mut model);
    let (nodes, discovery) = projection(&model, discovery);
    let mut graph = json!({
        "nodes":nodes,
        "edges":redirect_graph_edges(&model),
        "cells":[],
        "overview":[],
        "screenDiscovery":discovery,
        "sourceModel":"source-model.json",
    });
    let mut report = json!({
        "screenDiscovery":discovery,
        "sourceModel":"source-model.json",
        "browser":null,
        "sourceFiles":model.files.iter().map(|file| &file.path).collect::<Vec<_>>(),
        "cells":[],
        "coverage":crate::coverage::base(&[]),
    });
    let (language, language_source) = crate::os_language::report_language();
    report["language"] = json!(language);
    report["languageSource"] = json!(language_source);
    let result = archive::publish(archive::provenance(&app)?, |out| {
        fs::create_dir_all(out).map_err(io)?;
        analysis::store_serialized(&out.join("source-model.json"), &model)?;
        let mut inputs = crate::source_inputs::configured(&app, &model)?;
        if let Some(inputs) = inputs.as_mut() {
            attach_server_execution_inputs(&app, out, &model, inputs, &discovery)?;
            crate::source_inputs::store_archive(
                &out.join(crate::source_inputs::ARCHIVE_FILE),
                inputs,
            )?;
        }
        crate::expanded_archive::attach_to_archive(
            out,
            &model,
            inputs.as_ref(),
            &mut graph,
            &mut report,
        )?;
        analysis::store(&out.join("graph.json"), &graph)?;
        analysis::store(&out.join("report.json"), &report)?;
        Ok(report)
    });
    Ok(Some(result))
}

#[cfg(test)]
mod tests {
    use super::{archive_prerender, package_declares_framework, run_inventory_step};
    use serde_json::json;
    use std::fs;

    #[test]
    fn package_declares_framework_matches_stacks_metadata() {
        let cases = [
            (
                "sveltekit in dependencies",
                Some(json!({ "dependencies": { "@sveltejs/kit": "^2.0.0" } })),
                true,
            ),
            (
                "sveltekit in devDependencies",
                Some(json!({ "devDependencies": { "@sveltejs/kit": "^2.0.0" } })),
                true,
            ),
            (
                "angular router in peerDependencies",
                Some(json!({ "peerDependencies": { "@angular/router": "^21.0.0" } })),
                true,
            ),
            (
                "non-string version ignored",
                Some(json!({ "dependencies": { "@angular/router": true } })),
                false,
            ),
            (
                "unrelated web packages ignored",
                Some(json!({
                    "dependencies": { "react": "^19.0.0", "react-router-dom": "^7.0.0" },
                    "devDependencies": { "vite": "^7.0.0", "typescript": "^5.0.0" }
                })),
                false,
            ),
            ("missing package.json", None, false),
        ];

        for (label, manifest, expected) in cases {
            let project = tempfile::tempdir().expect("temp project");
            if let Some(body) = manifest {
                fs::write(
                    project.path().join("package.json"),
                    serde_json::to_vec(&body).expect("encode package.json"),
                )
                .expect("write package.json");
            }
            assert_eq!(
                package_declares_framework(project.path()),
                expected,
                "{label}"
            );
        }
    }

    #[test]
    fn route_inventory_adapter_reads_compiled_stacks_metadata() {
        let work = tempfile::tempdir().expect("temp work");
        let script = work.path().join("inventory.mjs");
        fs::write(
            &script,
            include_str!(concat!(env!("OUT_DIR"), "/route-inventory/inventory.mjs")),
        )
        .expect("write inventory.mjs");
        fs::write(
            work.path().join("server-contracts.json"),
            include_str!("../../../rules/server-render.json"),
        )
        .expect("write server-contracts.json");
        fs::write(
            work.path().join("stacks-metadata.json"),
            crate::stacks::METADATA_JSON,
        )
        .expect("write stacks-metadata.json");
        fs::write(
            work.path().join("build-configs.json"),
            include_str!(concat!(env!("OUT_DIR"), "/stacks-build-configs.json")),
        )
        .expect("write build-configs.json");
        fs::write(
            work.path().join("route-records.json"),
            include_str!(concat!(env!("OUT_DIR"), "/stacks-route-records.json")),
        )
        .expect("write route-records.json");

        // Unrelated project -> unsupported
        let plain = tempfile::tempdir().expect("plain project");
        fs::write(
            plain.path().join("package.json"),
            r#"{"name":"plain","dependencies":{"react":"^19.0.0"}}"#,
        )
        .expect("write plain package.json");
        let body = run_inventory_step(&script, plain.path(), work.path(), "prepare")
            .expect("run prepare on plain project");
        assert_eq!(body["status"], "unsupported");

        // SvelteKit project without build artifacts -> SvelteKit strategy selected via stacks.toml
        let svelte = tempfile::tempdir().expect("svelte project");
        fs::write(
            svelte.path().join("package.json"),
            r#"{"name":"kit","devDependencies":{"@sveltejs/kit":"^2.0.0"}}"#,
        )
        .expect("write svelte package.json");
        let body = run_inventory_step(&script, svelte.path(), work.path(), "prepare")
            .expect("run prepare on svelte project");
        assert_eq!(body["status"], "error");
        let message = body["message"].as_str().unwrap_or("");
        assert!(
            message.contains(".svelte-kit/output/server/manifest.js")
                && message.contains(".svelte-kit/generated/build/client/app.js"),
            "unexpected sveltekit message: {message}"
        );

        // Angular project without route config -> Angular strategy selected via stacks.toml
        let angular = tempfile::tempdir().expect("angular project");
        fs::write(
            angular.path().join("package.json"),
            r#"{"name":"ng","dependencies":{"@angular/router":"^21.0.0"}}"#,
        )
        .expect("write angular package.json");
        let body = run_inventory_step(&script, angular.path(), work.path(), "prepare")
            .expect("run prepare on angular project");
        assert_eq!(body["status"], "error");
        let message = body["message"].as_str().unwrap_or("");
        assert!(
            message.contains("no route configuration entry was found"),
            "unexpected angular message: {message}"
        );
    }

    #[test]
    fn static_documents_stay_in_the_build_and_share_a_byte_budget() {
        let project = tempfile::tempdir().expect("fixture");
        let archive = tempfile::tempdir().expect("archive");
        let pages = project.path().join("pages");
        fs::create_dir(&pages).expect("pages");
        fs::write(project.path().join("outside.html"), "bad").expect("outside");
        fs::write(pages.join("one.html"), "one").expect("one");
        fs::write(pages.join("two.html"), "two").expect("two");
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            project.path().join("outside.html"),
            pages.join("linked.html"),
        )
        .expect("link");
        let mut budget = 5;
        let mut read =
            |route| archive_prerender(project.path(), "pages", route, archive.path(), &mut budget);
        for route in [
            "/missing",
            "/linked",
            "/../outside",
            "/%2e%2e/outside",
            "//one",
            "/one?x",
            "/one#x",
        ] {
            assert!(read(route).is_err(), "{route}");
        }
        assert!(read("/one").is_ok());
        assert!(read("/two").expect_err("limit").contains("byte limit"));
        assert_eq!(budget, 2);
        assert_eq!(fs::read_dir(archive.path()).expect("archive").count(), 1);
    }
}
