//! Join bounded framework route observations with source navigation, validate the
//! neutral model and publish the archive.

mod angular;
mod graph;
mod navigation;
mod prerender;
mod probe;
mod sveltekit;
mod typescript_facts;
mod writer;

use crate::{Reply, analysis, archive, failure};
use crate::{replay::io, tsx_map::SourceProjection};
use dui_core::source_model::{Edge, EdgeTarget, ScreenEdge, SourceModel};
use dui_render_browserless::budget::ProcessBudget;
use graph::{attach_model_edges, attach_model_screens, projection};
pub(crate) use graph::{navigation_graph_edges, redirect_graph_edges};
use prerender::attach_server_execution_inputs;
use probe::{failed, observe, package_declares_framework, probe_budget};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use typescript_facts::apply_typescript_program_facts;

/// The kind of a map that comes from the routes of a framework.
pub(crate) const DISCOVERY: &str = "framework-route-inventory";

/// The map of `model`, which was read again after `discovery` was written.
pub(crate) fn project_model(model: &SourceModel, discovery: &Value) -> SourceProjection {
    let (nodes, edges, discovery) = projection(model, discovery.clone());
    SourceProjection {
        nodes,
        edges,
        discovery,
    }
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
    let package = fs::read(project.join("package.json")).ok();
    let package = package.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let Some(package) = package else {
        return Ok(None);
    };
    let declared = crate::stacks::by_adapter("route-inventory")
        .find(|stack| crate::stacks::package_declares_any(&package, &stack.packages, true));
    let Some((stack, spec)) =
        declared.and_then(|stack| Some((stack, stack.route_inventory.as_ref()?)))
    else {
        return Ok(None);
    };
    let folder = tempfile::tempdir().map_err(io)?;
    // The bundler names its files by their real place.
    let work = folder.path().canonicalize().map_err(io)?;
    let artifact = work.join("artifact");
    fs::create_dir_all(&artifact).map_err(io)?;
    let seen = |evidence: &Value| observe(project, &work, &artifact, evidence, probe_budget);
    let body = match spec.strategy.as_str() {
        "sveltekit" => {
            let (evidence, table) = sveltekit::prepare(project, &artifact, spec).map_err(failed)?;
            table.finish(project, &seen(&evidence)?)
        }
        "angular" => {
            let records = stack.route_records.as_ref();
            let (evidence, router) = angular::prepare(project, &work, &artifact, spec, records)?;
            router.finish(project, &seen(&evidence)?)
        }
        _ => return Ok(None),
    };
    let mut body = body.map_err(failed)?;
    // The routes stand in the order of the router until they are sorted.
    let routes: Vec<String> = (body["model"]["screens"].as_array().into_iter().flatten())
        .filter_map(|screen| screen["id"].as_str().map(str::to_owned))
        .collect();
    navigation::attach(&mut body).map_err(failed)?;
    let mut model = inventory_model(&body["model"])?;
    crate::map_links::resolve_in_order(project, &mut model, &routes);
    let mut discovery = body["discovery"].take();
    let is_resolved = |edge: &&Edge| matches!(edge.to, EdgeTarget::Screen { .. });
    let resolved = model.edges.iter().filter(is_resolved).count();
    discovery["navigation"]["resolved"] = json!(resolved);
    discovery["navigation"]["unresolved"] = json!(model.edges.len() - resolved);
    Ok(Some((model, discovery)))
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
                    "kind": DISCOVERY,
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
    discovery["kind"] = json!(DISCOVERY);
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
        discovery.insert("kind".into(), json!(DISCOVERY));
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
mod tests;
