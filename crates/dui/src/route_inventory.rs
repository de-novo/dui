//! Browserless framework route-inventory archives. Framework-specific extraction lives in
//! the TypeScript adapter; this shell validates the neutral model and publishes it.
use crate::browserless_execution::{
    execute_browserless_probe, node_program, run_bounded, step_failure,
};
use crate::{Reply, analysis, archive, failure, replay::io};
use dui_core::source_model::{
    Diagnostic, EdgeTarget, Language, ScreenEdge, SourceFile, SourceModel,
};
use dui_render_browserless::budget::ProcessBudget;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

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

/// Writes the adapter and the facts it reads; the answer is the program to run.
fn write_adapter(work: &Path) -> Result<PathBuf, (u8, Value)> {
    for (name, text) in [
        (
            "inventory.mjs",
            include_str!(concat!(env!("OUT_DIR"), "/route-inventory/inventory.mjs")),
        ),
        (
            "navigation.mjs",
            include_str!(concat!(env!("OUT_DIR"), "/route-inventory/navigation.mjs")),
        ),
        (
            "server-contracts.json",
            include_str!("../../../rules/server-render.json"),
        ),
        ("stacks-metadata.json", crate::stacks::METADATA_JSON),
        (
            "build-configs.json",
            include_str!(concat!(env!("OUT_DIR"), "/stacks-build-configs.json")),
        ),
        (
            "route-records.json",
            include_str!(concat!(env!("OUT_DIR"), "/stacks-route-records.json")),
        ),
    ] {
        fs::write(work.join(name), text).map_err(io)?;
    }
    Ok(work.join("inventory.mjs"))
}

/// The work the routes module of a project may do, the one step that runs code of the project.
fn probe_budget() -> ProcessBudget {
    ProcessBudget::cpu(Duration::from_secs(10))
}

/// Executes the prepared module and leaves what it told for the adapter.
fn probe_routes(
    project: &Path,
    work: &Path,
    artifact_root: PathBuf,
    html: PathBuf,
    module: String,
    budget: ProcessBudget,
) -> Result<(), (u8, Value)> {
    let execution = execute_browserless_probe(
        artifact_root,
        html,
        Some(module),
        Some(project.to_path_buf()),
        Some(PROBE_GLOBAL.into()),
        budget,
    )
    .map_err(|error| step_failure("framework route inventory execution failed", &error))?;
    let probe = execution
        .output
        .get("probe")
        .cloned()
        .unwrap_or(Value::Null);
    write_json(&work.join("probe.json"), &probe)?;
    let execution_evidence = json!({
        "errors": execution.output.get("errors").cloned().unwrap_or(Value::Null),
        "moduleError": execution.output.get("moduleError").cloned().unwrap_or(Value::Null),
        "modules": execution.output.get("modules").cloned().unwrap_or(Value::Null),
        "network": execution.output.get("network").cloned().unwrap_or(Value::Null),
    });
    write_json(&work.join("execution-evidence.json"), &execution_evidence)
}

fn inventory_model(model: &Value) -> Result<SourceModel, (u8, Value)> {
    let text = serde_json::to_string(model).map_err(|e| failure(3, &e.to_string()))?;
    SourceModel::from_json(&text).map_err(|errors| {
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
    })
}

fn extract(
    project: &Path,
    probe_budget: ProcessBudget,
) -> Result<Option<(SourceModel, Value)>, (u8, Value)> {
    // Unrelated projects must not need a Node installation merely to answer `unsupported`.
    // Framework projects repeat the exact detection in the adapter; this static prefilter only
    // avoids spawning that tooling for projects that cannot match its package evidence.
    if !package_declares_framework(project) {
        return Ok(None);
    }
    let work = tempfile::tempdir().map_err(io)?;
    let script = write_adapter(work.path())?;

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

    probe_routes(
        project,
        work.path(),
        artifact_root,
        html,
        module,
        probe_budget,
    )?;

    let body = checked_body(run_inventory_step(
        &script,
        project,
        work.path(),
        "finalize",
    )?)?;
    let model = inventory_model(&body["model"])?;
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

pub(crate) struct RouteInventory {
    pub(crate) app: PathBuf,
    pub(crate) model: SourceModel,
    pub(crate) discovery: Value,
}

fn resolve_app_root(project: &Path, profile: &Value) -> Result<PathBuf, (u8, Value)> {
    match profile["appRoot"].as_str() {
        Some(relative) => {
            let candidate = project.join(relative).canonicalize().map_err(io)?;
            if !candidate.starts_with(project) || !candidate.is_dir() {
                return Err(failure(
                    2,
                    "appRoot must name a directory inside the project",
                ));
            }
            Ok(candidate)
        }
        None => Ok(project.to_path_buf()),
    }
}

pub(crate) fn is_supported_project(project: &Path) -> bool {
    let Ok(profile) = crate::surface::read_project_profile(project) else {
        return false;
    };
    let Ok(app) = resolve_app_root(project, &profile) else {
        return false;
    };
    package_declares_framework(&app)
}

pub(crate) fn extract_for_project(project: &Path) -> Result<Option<RouteInventory>, (u8, Value)> {
    let profile = crate::surface::read_project_profile(project)?;
    let app = resolve_app_root(project, &profile)?;
    let Some((mut model, discovery)) = extract(&app, probe_budget())? else {
        return Ok(None);
    };
    apply_typescript_program_facts(&app, &mut model);
    Ok(Some(RouteInventory {
        app,
        model,
        discovery,
    }))
}

pub(crate) fn navigation_graph_edges(model: &SourceModel) -> (Vec<Value>, Vec<ScreenEdge>) {
    let by_id: BTreeMap<&str, &dui_core::source_model::Edge> = model
        .edges
        .iter()
        .map(|edge| (edge.id.as_str(), edge))
        .collect();
    let mut resolved = Vec::new();
    let mut unresolved = Vec::new();
    for relation in model.screen_edges() {
        let Some(edge) = by_id.get(relation.edge.as_str()).copied() else {
            continue;
        };
        match &edge.to {
            EdgeTarget::Screen { screen } => resolved.push(json!({
                "source": relation.from,
                "target": screen,
                "kind": "linksTo",
                "modelEdge": edge.id,
                "navigationKind": edge.kind,
                "origin": edge.origin,
                "location": edge.location,
            })),
            EdgeTarget::Route { .. } | EdgeTarget::Opaque { .. } => unresolved.push(relation),
        }
    }
    (resolved, unresolved)
}

fn screen_node(screen: &dui_core::source_model::Screen) -> Value {
    let mut node = json!({
        "id": screen.id,
        "kind": "screen",
        "label": screen
            .route
            .as_ref()
            .or(screen.route_template.as_ref())
            .unwrap_or(&screen.name),
        "name": screen.name,
        "component": screen.component,
        "location": screen.location,
        "sourceModel": true,
    });
    if let Some(template) = &screen.route_template {
        node["routeTemplate"] = json!(template);
    }
    if !screen.layout_chain.is_empty() {
        node["layoutChain"] = json!(screen.layout_chain);
    }
    node
}

fn projection(model: &SourceModel, mut discovery: Value) -> (Vec<Value>, Vec<Value>, Value) {
    let nodes: Vec<_> = model.screens.iter().map(screen_node).collect();
    let (mut edges, unresolved) = navigation_graph_edges(model);
    edges.extend(redirect_graph_edges(model));
    let resolved_relations = edges
        .iter()
        .filter(|edge| edge["kind"] == "linksTo")
        .count();
    if discovery.is_null() {
        discovery = json!({"kind":"framework-route-inventory"});
    }
    discovery["declared"] = json!(nodes.len());
    discovery["resolvedRelations"] = json!(resolved_relations);
    discovery["unresolvedRelations"] = json!(unresolved);
    discovery["redirectEdges"] = json!(model.redirect_edges.len());
    discovery["diagnostics"] = json!(model.diagnostics);
    (nodes, edges, discovery)
}

/// Merge concrete framework route-inventory routes into a runtime web manifest so `--capture`,
/// `--url`, `--build-dir`, and explicit `dui.json` web profiles visit every provable static route
/// rather than falling back to a root-only link crawl. Parameterized routes stay `routeTemplates`
/// and declared redirects stay redirect edges; neither is invented as a synthetic capture route.
pub(crate) fn enrich_web_manifest(profile: &mut Value, inventory: &RouteInventory) {
    let surface_id = dui_core::surface::resolve_surface_id(profile);
    let is_web = crate::surface::default_registry()
        .find(surface_id)
        .is_some_and(|adapter| adapter.descriptor().kind == dui_core::surface::SurfaceKind::Web);
    if !is_web {
        return;
    }
    if profile["readySelector"].is_string() && profile.get("hasScreenAssertion").is_none() {
        profile["hasScreenAssertion"] = json!(true);
    }
    let entry_path = profile["path"].as_str().unwrap_or("/").to_owned();
    let mut configured_paths = BTreeSet::new();
    configured_paths.insert(entry_path.clone());
    if let Some(scenarios) = profile["scenarios"].as_array() {
        for scenario in scenarios {
            if let Some(path) = scenario["path"].as_str() {
                configured_paths.insert(path.to_owned());
            }
        }
    }
    let mut sources = profile
        .pointer("/screenDiscovery/sources")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut added_scenarios = Vec::new();
    let mut concrete_routes = 0usize;
    let mut route_templates = Vec::new();
    for screen in &inventory.model.screens {
        if let Some(route) = screen.route.as_deref() {
            concrete_routes += 1;
            sources.insert(
                route.to_owned(),
                json!({
                    "kind": "framework-route-inventory",
                    "file": screen.location.file,
                    "component": screen.component,
                }),
            );
            if configured_paths.insert(route.to_owned()) {
                added_scenarios.push(json!({ "path": route }));
            }
        } else if let Some(template) = screen.route_template.as_deref() {
            route_templates.push(template.to_owned());
        }
    }
    if !sources.contains_key(&entry_path) {
        sources.insert(entry_path, json!({"kind": "entry"}));
    }
    if !added_scenarios.is_empty() {
        if let Some(scenarios) = profile["scenarios"].as_array_mut() {
            scenarios.extend(added_scenarios);
        } else {
            profile["scenarios"] = Value::Array(added_scenarios);
        }
    }
    let (_, unresolved) = navigation_graph_edges(&inventory.model);
    let mut discovery = inventory.discovery.clone();
    if !discovery.is_object() {
        discovery = json!({});
    }
    discovery["mode"] = json!("route-inventory");
    discovery["kind"] = json!("framework-route-inventory");
    discovery["sources"] = Value::Object(sources);
    discovery["declared"] = json!(inventory.model.screens.len());
    discovery["concreteRoutes"] = json!(concrete_routes);
    if !route_templates.is_empty() {
        discovery["routeTemplates"] = json!(route_templates);
    }
    discovery["redirectEdges"] = json!(inventory.model.redirect_edges.len());
    discovery["unresolvedRelations"] = json!(unresolved);
    discovery["diagnostics"] = json!(inventory.model.diagnostics);
    profile["screenDiscovery"] = discovery;
}

/// Puts what the source model says about each screen on its node, and adds the screens the
/// capture did not reach.
fn attach_model_screens(graph: &mut Value, model: &SourceModel) -> Result<(), (u8, Value)> {
    let by_id: BTreeMap<&str, &dui_core::source_model::Screen> = model
        .screens
        .iter()
        .map(|screen| (screen.id.as_str(), screen))
        .collect();
    let mut seen_nodes = BTreeSet::new();
    if let Some(nodes) = graph["nodes"].as_array_mut() {
        for node in nodes.iter_mut() {
            let Some(id) = node["id"].as_str().map(str::to_owned) else {
                continue;
            };
            seen_nodes.insert(id.clone());
            if let Some(screen) = by_id.get(id.as_str()).copied() {
                node["component"] = json!(screen.component);
                node["name"] = json!(screen.name);
                node["location"] = serde_json::to_value(&screen.location)
                    .map_err(|e| failure(3, &e.to_string()))?;
                node["sourceModel"] = json!(true);
                if let Some(template) = &screen.route_template {
                    node["routeTemplate"] = json!(template);
                }
                if !screen.layout_chain.is_empty() {
                    node["layoutChain"] = json!(screen.layout_chain);
                }
            }
        }
        for screen in &model.screens {
            if !seen_nodes.contains(&screen.id) {
                nodes.push(screen_node(screen));
            }
        }
    }
    Ok(())
}

/// Adds the navigation the source declares. An edge the capture observed keeps its evidence
/// and receives the declaration.
fn attach_model_edges(graph: &mut Value, nav_edges: &[Value], redirect_edges: Vec<Value>) {
    if graph.get("edges").and_then(Value::as_array).is_none() {
        graph["edges"] = json!([]);
    }
    if let Some(edges) = graph["edges"].as_array_mut() {
        let mut seen_model_edges = BTreeSet::new();
        for edge in edges.iter() {
            if let Some(model_edge) = edge["modelEdge"].as_str() {
                let source = edge["source"].as_str().unwrap_or_default();
                let target = edge["target"].as_str().unwrap_or_default();
                seen_model_edges.insert((
                    source.to_owned(),
                    target.to_owned(),
                    model_edge.to_owned(),
                ));
            }
        }
        for nav in nav_edges {
            let source = nav["source"].as_str().unwrap_or_default();
            let target = nav["target"].as_str().unwrap_or_default();
            let model_edge = nav["modelEdge"].as_str().unwrap_or_default();
            if !seen_model_edges.insert((
                source.to_owned(),
                target.to_owned(),
                model_edge.to_owned(),
            )) {
                continue;
            }
            if let Some(existing) = edges.iter_mut().find(|edge| {
                edge["kind"] == "linksTo"
                    && edge["source"].as_str() == Some(source)
                    && edge["target"].as_str() == Some(target)
                    && edge.get("modelEdge").is_none()
            }) {
                existing["modelEdge"] = nav["modelEdge"].clone();
                existing["navigationKind"] = nav["navigationKind"].clone();
                existing["origin"] = nav["origin"].clone();
                existing["location"] = nav["location"].clone();
            } else {
                edges.push(nav.clone());
            }
        }
        let mut seen_redirects: BTreeSet<String> = edges
            .iter()
            .filter_map(|edge| edge["modelRedirect"].as_str().map(str::to_owned))
            .collect();
        for redirect in redirect_edges {
            if let Some(id) = redirect["modelRedirect"].as_str()
                && seen_redirects.insert(id.to_owned())
            {
                edges.push(redirect);
            }
        }
    }
}

/// Names the source model, its screens and its relations in the graph and the report.
fn describe_inventory(
    graph: &mut Value,
    report: &mut Value,
    inventory: &RouteInventory,
    resolved: usize,
    unresolved: &[ScreenEdge],
    has_inputs: bool,
) {
    let source_entries: serde_json::Map<String, Value> = inventory
        .model
        .screens
        .iter()
        .filter_map(|screen| {
            screen
                .route
                .as_ref()
                .map(|route| (route.clone(), json!(screen.location.file)))
        })
        .collect();
    let mut source_files: BTreeSet<String> = report["sourceFiles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    for file in &inventory.model.files {
        source_files.insert(file.path.clone());
    }

    if let Some(discovery) = report["screenDiscovery"].as_object_mut() {
        discovery.insert("kind".into(), json!("framework-route-inventory"));
        discovery.insert("declared".into(), json!(inventory.model.screens.len()));
        discovery.insert("resolvedRelations".into(), json!(resolved));
        discovery.insert("unresolvedRelations".into(), json!(unresolved));
        discovery.insert(
            "redirectEdges".into(),
            json!(inventory.model.redirect_edges.len()),
        );
        discovery.insert("diagnostics".into(), json!(inventory.model.diagnostics));
        if let Some(navigation) = inventory.discovery.get("navigation") {
            discovery.insert("navigation".into(), navigation.clone());
        }
    }
    graph["screenDiscovery"] = report["screenDiscovery"].clone();
    graph["sourceModel"] = json!("source-model.json");
    graph["sourceEntries"] = json!(source_entries);
    if has_inputs {
        graph["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
    }
    report["sourceModel"] = json!("source-model.json");
    report["sourceEntries"] = json!(source_entries);
    report["sourceFiles"] = json!(source_files.into_iter().collect::<Vec<_>>());
    if has_inputs {
        report["sourceInputs"] = json!(crate::source_inputs::ARCHIVE_FILE);
    }
}

/// Attach the framework route-inventory source model, navigation edges, redirects, and template
/// screens to a runtime capture/plan archive before atomic publication.
pub(crate) fn attach_to_runtime_archive(
    out: &Path,
    inventory: &RouteInventory,
    report: &mut Value,
) -> Result<(), (u8, Value)> {
    let graph_path = out.join("graph.json");
    if !graph_path.is_file() {
        return Ok(());
    }
    analysis::store_serialized(&out.join("source-model.json"), &inventory.model)?;
    let mut inputs = crate::source_inputs::configured(&inventory.app, &inventory.model)?;
    if let Some(inputs) = inputs.as_mut() {
        attach_server_execution_inputs(
            &inventory.app,
            out,
            &inventory.model,
            inputs,
            &inventory.discovery,
        )?;
        crate::source_inputs::store_archive(&out.join(crate::source_inputs::ARCHIVE_FILE), inputs)?;
    }

    let mut graph: Value = serde_json::from_slice(&fs::read(&graph_path).map_err(io)?)
        .map_err(|e| failure(3, &e.to_string()))?;

    attach_model_screens(&mut graph, &inventory.model)?;
    let (nav_edges, unresolved) = navigation_graph_edges(&inventory.model);
    attach_model_edges(
        &mut graph,
        &nav_edges,
        redirect_graph_edges(&inventory.model),
    );

    describe_inventory(
        &mut graph,
        report,
        inventory,
        nav_edges.len(),
        &unresolved,
        inputs.is_some(),
    );
    crate::expanded_archive::attach_to_archive(
        out,
        &inventory.model,
        inputs.as_ref(),
        &mut graph,
        report,
    )?;
    analysis::store(&graph_path, &graph)?;
    analysis::store(&out.join("report.json"), report)?;
    Ok(())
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
    let app = resolve_app_root(project, &profile)?;
    let Some((mut model, discovery)) = extract(&app, probe_budget())? else {
        return Ok(None);
    };
    apply_typescript_program_facts(&app, &mut model);
    let (nodes, edges, discovery) = projection(&model, discovery);
    let mut graph = json!({
        "nodes":nodes,
        "edges":edges,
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
    use super::{
        archive_prerender, extract, package_declares_framework, probe_budget, run_inventory_step,
    };
    use dui_render_browserless::budget::ProcessBudget;
    use serde_json::json;
    use std::{fs, path::Path, time::Duration};

    #[test]
    fn route_evaluation_past_its_work_budget_fails_with_a_labelled_resource_limit() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/framework-route-inventory-tests");
        fs::create_dir_all(&fixtures).expect("fixture parent");
        let project = tempfile::Builder::new()
            .prefix("budget-")
            .tempdir_in(fixtures)
            .expect("fixture directory");
        fs::create_dir_all(project.path().join("src/app")).expect("project src");
        for (path, text) in [
            (
                "package.json",
                r#"{"private":true,"type":"module","dependencies":{"@angular/router":"0.0.0"}}"#,
            ),
            (
                "src/app/app.config.ts",
                r#"import { routes } from "./app.routes";
declare function provideRouter(input: unknown): unknown;
export const appConfig = { providers: [provideRouter(routes)] };
"#,
            ),
            (
                "src/app/app.routes.ts",
                "while (true) {}\nexport const routes = [];\n",
            ),
        ] {
            fs::write(project.path().join(path), text).expect("project file");
        }
        // The module never ends, so half a second of work shows what ten show. The limit on the
        // wall clock stays that of every map: a loaded machine may need many times half a second
        // to give the worker that much work.
        let budget = ProcessBudget {
            cpu: Duration::from_millis(500),
            ..probe_budget()
        };
        let (code, body) = extract(project.path(), budget).expect_err("the budget is spent");
        assert_eq!(code, 3);
        assert_eq!(body["status"], "error");
        // The map failed because the step spent its work budget, not because the project has no
        // routes: the body says so, so a gate reports it as infrastructure.
        assert_eq!(body["resourceLimit"], "cpu-time", "{body}");
        assert!(
            body["reason"]
                .as_str()
                .is_some_and(|reason| reason.starts_with(
                    "framework route inventory execution failed: timeout-exceeded: cpu time"
                )),
            "{body}"
        );
    }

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
            work.path().join("navigation.mjs"),
            include_str!(concat!(env!("OUT_DIR"), "/route-inventory/navigation.mjs")),
        )
        .expect("write navigation.mjs");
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

    #[test]
    fn capture_mode_exercises_all_concrete_inventory_routes_and_attaches_navigation_evidence() {
        use super::{RouteInventory, attach_to_runtime_archive, enrich_web_manifest};
        use crate::{analysis, ports::Renderer};
        use dui_core::source_model::SourceModel;
        use serde_json::Value;
        use std::error::Error;
        use std::path::Path;

        struct RecordingRenderer(Vec<String>);
        impl Renderer for RecordingRenderer {
            fn capture(
                &mut self,
                spec: &Value,
                _input: &Value,
                width: u32,
                image: &Path,
            ) -> Result<Value, Box<dyn Error>> {
                let path = spec["path"].as_str().unwrap_or("/").to_owned();
                self.0.push(path.clone());
                fs::write(image, [137, 80, 78, 71, 13, 10, 26, 10])?;
                Ok(json!({
                    "ready": true,
                    "settled": true,
                    "selectorVisible": true,
                    "path": path,
                    "width": width,
                    "links": [],
                    "renderTree": [{"tag": "main"}],
                    "assertions": [],
                    "slots": {},
                    "responseChecks": {},
                    "apiErrors": {},
                }))
            }
        }

        let dir = tempfile::tempdir().expect("tempdir");
        let app = dir.path().join("app");
        let out = dir.path().join("out");
        fs::create_dir_all(&app).expect("app dir");
        fs::create_dir_all(&out).expect("out dir");
        let model_json = json!({
            "schemaVersion": 1,
            "extractor": {"name": "dui-route-inventory-angular", "version": "1"},
            "files": [
                {"path": "src/app/app.routes.ts", "language": "typescript", "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},
                {"path": "src/app/dashboard.component.ts", "language": "typescript", "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"},
                {"path": "src/app/detail.component.ts", "language": "typescript", "sha256": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"},
                {"path": "src/app/library.component.ts", "language": "typescript", "sha256": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}
            ],
            "screens": [
                {
                    "id": "route:/dashboard",
                    "name": "Dashboard",
                    "route": "/dashboard",
                    "component": "src/app/dashboard.component.ts#DashboardComponent",
                    "origin": "syntax",
                    "location": {"file": "src/app/dashboard.component.ts", "line": 1, "column": 1, "start": 0, "end": 0}
                },
                {
                    "id": "route:/library",
                    "name": "Library",
                    "route": "/library",
                    "component": "src/app/library.component.ts#LibraryComponent",
                    "origin": "syntax",
                    "location": {"file": "src/app/library.component.ts", "line": 1, "column": 1, "start": 0, "end": 0}
                },
                {
                    "id": "route:/library/:id",
                    "name": "Detail",
                    "routeTemplate": "/library/:id",
                    "component": "src/app/detail.component.ts#DetailComponent",
                    "origin": "syntax",
                    "location": {"file": "src/app/detail.component.ts", "line": 1, "column": 1, "start": 0, "end": 0}
                }
            ],
            "components": [
                {
                    "id": "src/app/dashboard.component.ts#DashboardComponent",
                    "name": "DashboardComponent",
                    "location": {"file": "src/app/dashboard.component.ts", "line": 1, "column": 1, "start": 0, "end": 0},
                    "slots": [],
                    "root": {"kind": "placeholder", "id": "src/app/dashboard.component.ts#DashboardComponent@0", "reason": "placeholder", "subject": "unexpanded component", "location": {"file": "src/app/dashboard.component.ts", "line": 1, "column": 1, "start": 0, "end": 0}}
                },
                {
                    "id": "src/app/detail.component.ts#DetailComponent",
                    "name": "DetailComponent",
                    "location": {"file": "src/app/detail.component.ts", "line": 1, "column": 1, "start": 0, "end": 0},
                    "slots": [],
                    "root": {"kind": "placeholder", "id": "src/app/detail.component.ts#DetailComponent@0", "reason": "placeholder", "subject": "unexpanded component", "location": {"file": "src/app/detail.component.ts", "line": 1, "column": 1, "start": 0, "end": 0}}
                },
                {
                    "id": "src/app/library.component.ts#LibraryComponent",
                    "name": "LibraryComponent",
                    "location": {"file": "src/app/library.component.ts", "line": 1, "column": 1, "start": 0, "end": 0},
                    "slots": [],
                    "root": {"kind": "placeholder", "id": "src/app/library.component.ts#LibraryComponent@0", "reason": "placeholder", "subject": "unexpanded component", "location": {"file": "src/app/library.component.ts", "line": 1, "column": 1, "start": 0, "end": 0}}
                }
            ],
            "edges": [
                {
                    "id": "src/app/dashboard.component.ts#DashboardComponent@0:link.1",
                    "from": "src/app/dashboard.component.ts#DashboardComponent@0",
                    "kind": "link",
                    "to": {"kind": "screen", "screen": "route:/library"},
                    "origin": "syntax",
                    "location": {"file": "src/app/dashboard.component.ts", "line": 3, "column": 5, "start": 10, "end": 30}
                },
                {
                    "id": "src/app/dashboard.component.ts#DashboardComponent@0:navigate.1",
                    "from": "src/app/dashboard.component.ts#DashboardComponent@0",
                    "kind": "navigate",
                    "to": {"kind": "opaque", "expr": {"kind": "opaque", "text": "this.router.navigate(['/library', id])"}},
                    "origin": "syntax",
                    "location": {"file": "src/app/dashboard.component.ts", "line": 6, "column": 5, "start": 40, "end": 78}
                }
            ],
            "redirectEdges": [
                {
                    "id": "redirect:/legacy",
                    "from": "/legacy",
                    "to": {"kind": "route", "route": "/dashboard"},
                    "origin": "syntax",
                    "evidence": "redirectTo",
                    "location": {"file": "src/app/app.routes.ts", "line": 1, "column": 1, "start": 0, "end": 0}
                }
            ],
            "diagnostics": []
        });
        let model = SourceModel::from_json(&model_json.to_string()).expect("valid model");
        let inventory = RouteInventory {
            app: app.clone(),
            model,
            discovery: json!({
                "kind": "framework-route-inventory",
                "evidence": "src/app/app.routes.ts",
                "execution": "confined-browserless-worker",
                "navigation": {"declared": 2, "resolved": 1, "unresolved": 1}
            }),
        };
        let mut manifest = json!({
            "surface": "universal-web",
            "host": "static",
            "root": "dist",
            "path": "/dashboard",
            "readySelector": "main",
            "widths": [1280],
            "routeSelector": "a[href]",
            "capture": true,
            "discoverOverlays": false
        });
        enrich_web_manifest(&mut manifest, &inventory);
        let manifest_path = dir.path().join("map.json");
        fs::write(
            &manifest_path,
            serde_json::to_vec(&manifest).expect("encode"),
        )
        .expect("write");

        let mut renderer = RecordingRenderer(Vec::new());
        let facts = json!({"facts": [], "diagnostics": [], "autoMocks": {}});
        let mut report = analysis::exercise_with_renderer(
            Some(&mut renderer),
            facts,
            &manifest_path,
            Some(&app),
            &out,
            Some(json!({"product": "test-chromium"})),
            true,
        )
        .expect("capture verified");
        attach_to_runtime_archive(&out, &inventory, &mut report).expect("attach inventory");

        assert_eq!(renderer.0, vec!["/dashboard", "/library"]);
        assert_eq!(report["screenDiscovery"]["mode"], "route-inventory+links");
        assert_eq!(report["sourceModel"], "source-model.json");
        assert_eq!(report["coverage"]["captured"], 2);
        assert_eq!(report["coverage"]["verified"], 2);
        assert_eq!(
            report["screenDiscovery"]["unresolvedRelations"]
                .as_array()
                .expect("unresolved")
                .len(),
            1
        );

        let graph: Value =
            serde_json::from_slice(&fs::read(out.join("graph.json")).expect("graph"))
                .expect("json");
        assert!(
            graph["nodes"]
                .as_array()
                .expect("nodes")
                .iter()
                .any(|node| node["id"] == "route:/library/:id"
                    && node["routeTemplate"] == "/library/:id")
        );
        assert!(
            graph["edges"]
                .as_array()
                .expect("edges")
                .iter()
                .any(|edge| {
                    edge["kind"] == "linksTo"
                        && edge["source"] == "route:/dashboard"
                        && edge["target"] == "route:/library"
                        && edge["origin"] == "syntax"
                        && edge["location"]["file"] == "src/app/dashboard.component.ts"
                })
        );
        assert!(
            graph["edges"]
                .as_array()
                .expect("edges")
                .iter()
                .any(|edge| {
                    edge["kind"] == "redirectsTo"
                        && edge["from"] == "/legacy"
                        && edge["target"] == "route:/dashboard"
                })
        );
    }
}
