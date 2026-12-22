//! Maps an Electron app without starting it, from its static renderer pages or renderer URL.

use super::host::renderer_host_spec;
use crate::{Reply, analysis, failure, universal_web::start_universal_session};
use dui_core::surface::SURFACE_ELECTRON_DESKTOP;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
};

const ELECTRON_RUNTIME_LIMITATION: &str = "Electron main process, BrowserWindow lifecycle, preload scripts, and renderer JavaScript were not executed; pass `--capture` or run `dui run` for pixel verification.";
const ELECTRON_COMMAND_LIMITATION: &str = "Configured Electron renderer command was not started without `--capture`; pass `--capture` or run `dui run` to start the renderer host and capture pixels.";
const ELECTRON_BINARY_LIMITATION: &str = "Electron `mode: \"binary\"` requires executing the Electron binary and was not launched without `--capture`; pass `--capture` or run `dui run` for pixel verification.";

fn electron_runtime_limitations(manifest: &Value) -> Vec<String> {
    let mut limitations = vec![ELECTRON_RUNTIME_LIMITATION.to_owned()];
    if manifest.get("ipcMocks").is_some_and(Value::is_object) {
        let global_name = manifest["preloadGlobal"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("electronAPI");
        limitations.push(format!(
            "Configured Electron IPC mocks on `window.{global_name}` are only injected during browser capture (`--capture` or `dui run`); IPC-populated text and states remain unexecuted in browserless discovery."
        ));
    }
    limitations
}

enum ElectronPlanTarget {
    Url {
        host_spec: Value,
    },
    Command,
    BinaryOnly,
    Static {
        root_rel: String,
        root_dir: Option<PathBuf>,
        entry_path: String,
        entry_file: Option<PathBuf>,
    },
}

fn resolve_plan_target(
    project: &Path,
    manifest: &Value,
) -> Result<ElectronPlanTarget, (u8, Value)> {
    if manifest["rendererUrl"].as_str().is_some() || manifest["url"].as_str().is_some() {
        return Ok(ElectronPlanTarget::Url {
            host_spec: renderer_host_spec(manifest),
        });
    }
    if manifest.get("rendererCommand").is_some() || manifest.get("command").is_some() {
        return Ok(ElectronPlanTarget::Command);
    }
    if manifest["mode"].as_str() == Some("binary")
        && manifest["rendererRoot"].as_str().is_none()
        && manifest["root"].as_str().is_none()
    {
        return Ok(ElectronPlanTarget::BinaryOnly);
    }
    let root_rel = manifest["rendererRoot"]
        .as_str()
        .or_else(|| manifest["root"].as_str())
        .unwrap_or("out/renderer")
        .to_owned();
    let entry_path = manifest["path"].as_str().unwrap_or("/").to_owned();
    let project_root = project
        .canonicalize()
        .map_err(|e| failure(2, &format!("invalid project directory: {e}")))?;
    let candidate = project_root.join(&root_rel);
    let root_dir = if candidate.exists() || candidate.symlink_metadata().is_ok() {
        let canonical = candidate.canonicalize().map_err(|e| {
            failure(
                2,
                &format!("invalid Electron renderer root `{root_rel}`: {e}"),
            )
        })?;
        if !canonical.starts_with(&project_root) || !canonical.is_dir() {
            return Err(failure(
                2,
                "Electron rendererRoot must be a directory inside the project",
            ));
        }
        Some(canonical)
    } else if Path::new(&root_rel).components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(failure(
            2,
            "Electron rendererRoot must be a directory inside the project",
        ));
    } else {
        None
    };
    let spa_fallback = manifest["spaFallback"].as_bool().unwrap_or(false);
    let entry_file = root_dir.as_deref().and_then(|dir| {
        crate::universal_web::resolve_static_file(dir, &entry_path, spa_fallback).filter(|path| {
            path.extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm")
            })
        })
    });
    Ok(ElectronPlanTarget::Static {
        root_rel,
        root_dir,
        entry_path,
        entry_file,
    })
}

fn finalize_electron_plan_report(
    out: &Path,
    report: &mut Value,
    kind: &str,
    limitations: &[String],
) -> Result<(), (u8, Value)> {
    report["surface"] = json!(SURFACE_ELECTRON_DESKTOP);
    let mut discovery = report
        .get("screenDiscovery")
        .filter(|value| value.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));
    discovery["kind"] = json!(kind);
    discovery["surface"] = json!(SURFACE_ELECTRON_DESKTOP);
    if discovery.get("mode").and_then(Value::as_str).is_none() {
        discovery["mode"] = json!(kind);
    }
    crate::html_map::merge_limitations(&mut discovery, limitations);
    report["screenDiscovery"] = discovery.clone();

    let graph_path = out.join("graph.json");
    if let Ok(bytes) = fs::read(&graph_path)
        && let Ok(mut graph) = serde_json::from_slice::<Value>(&bytes)
    {
        graph["screenDiscovery"] = discovery;
        analysis::store(&graph_path, &graph)?;
    }
    analysis::store(&out.join("report.json"), report)?;
    Ok(())
}

fn prepare_static_html_plan_spec(
    project: &Path,
    manifest: &Value,
    entry_file: &Path,
    entry_path: &str,
    extraction: &dui_lang_html::Extraction,
) -> (Value, Vec<String>) {
    let entry_project_rel = project.canonicalize().ok().and_then(|root| {
        entry_file.canonicalize().ok().and_then(|full| {
            full.strip_prefix(&root)
                .ok()
                .map(|rel| rel.to_string_lossy().replace('\\', "/"))
        })
    });
    let document_screens: Vec<&dui_core::source_model::Screen> = extraction
        .model
        .screens
        .iter()
        .filter(|screen| {
            screen
                .route
                .as_deref()
                .is_some_and(|route| !route.contains("#overlay:"))
        })
        .collect();
    let entry_route = entry_project_rel
        .as_deref()
        .and_then(|entry_rel| {
            document_screens
                .iter()
                .find(|screen| screen.location.file == entry_rel)
                .and_then(|screen| screen.route.clone())
        })
        .or_else(|| {
            document_screens
                .iter()
                .find(|screen| screen.route.as_deref() == Some(entry_path))
                .and_then(|screen| screen.route.clone())
        })
        .unwrap_or_else(|| entry_path.to_owned());

    let mut effective_spec = manifest.clone();
    effective_spec["path"] = json!(entry_route);

    let mut used_paths = BTreeSet::from([entry_route.clone()]);
    if let Some(scenarios) = effective_spec["scenarios"].as_array() {
        for scenario in scenarios {
            if let Some(path) = scenario["path"].as_str() {
                used_paths.insert(path.to_owned());
            }
        }
    }

    let mut sources = serde_json::Map::new();
    let mut discovered_routes = Vec::new();
    let mut extra_scenarios = Vec::new();
    for screen in &document_screens {
        let Some(route) = screen.route.as_deref() else {
            continue;
        };
        sources.insert(
            route.to_owned(),
            json!({
                "kind": "html-source",
                "file": screen.location.file,
                "line": screen.location.line,
            }),
        );
        if route != entry_route {
            discovered_routes.push(route.to_owned());
            if used_paths.insert(route.to_owned()) {
                extra_scenarios.push(json!({ "path": route }));
            }
        }
    }
    discovered_routes.sort();
    discovered_routes.dedup();
    if !extra_scenarios.is_empty() {
        match effective_spec["scenarios"].as_array_mut() {
            Some(existing) => existing.extend(extra_scenarios),
            None => effective_spec["scenarios"] = json!(extra_scenarios),
        }
    }
    effective_spec["screenDiscovery"] = json!({
        "mode": "html-source",
        "kind": "html-source",
        "surface": SURFACE_ELECTRON_DESKTOP,
        "sources": sources,
    });
    (effective_spec, discovered_routes)
}

pub(super) fn run_plan_only(
    project: &Path,
    spec: &Path,
    manifest_spec: &Value,
    facts: Value,
    out: &Path,
    force: bool,
) -> Reply {
    let runtime_limitations = electron_runtime_limitations(manifest_spec);
    match resolve_plan_target(project, manifest_spec)? {
        ElectronPlanTarget::Static {
            root_rel,
            root_dir: Some(root_dir),
            entry_path,
            entry_file: Some(entry_file),
        } => match dui_lang_html::extract_with_assets_in_root(project, &root_dir, &entry_file) {
            Ok(extraction) => {
                let (effective_spec, discovered_routes) = prepare_static_html_plan_spec(
                    project,
                    manifest_spec,
                    &entry_file,
                    &entry_path,
                    &extraction,
                );
                let temp_spec_dir = tempfile::tempdir().map_err(|e| failure(3, &e.to_string()))?;
                let effective_manifest = temp_spec_dir.path().join("dui.json");
                analysis::store(&effective_manifest, &effective_spec)?;
                let mut report = analysis::exercise_with_renderer(
                    None,
                    facts,
                    &effective_manifest,
                    Some(project),
                    out,
                    None,
                    force,
                )?;
                report["surface"] = json!(SURFACE_ELECTRON_DESKTOP);
                report["discoveredRoutes"] = json!(discovered_routes);
                crate::html_map::integrate_extraction(
                    project,
                    &entry_file,
                    &extraction,
                    out,
                    &mut report,
                    &runtime_limitations,
                )?;
                Ok(report)
            }
            Err(parse_error) => {
                let static_host_spec = json!({
                    "host": "static",
                    "root": root_rel,
                    "spaFallback": manifest_spec["spaFallback"].as_bool().unwrap_or(false),
                });
                let mut effective_spec = manifest_spec.clone();
                if effective_spec.get("routeSelector").is_none() {
                    effective_spec["routeSelector"] = json!("a[href]");
                }
                let temp_spec_dir = tempfile::tempdir().map_err(|e| failure(3, &e.to_string()))?;
                let effective_manifest = temp_spec_dir.path().join("dui.json");
                analysis::store(&effective_manifest, &effective_spec)?;
                let mut links = crate::html_map::HtmlLinks::new(Box::new(move || {
                    let session = start_universal_session(project, &static_host_spec)
                        .map_err(|(_, v)| v.to_string())?;
                    Ok(Some((
                        session.port(),
                        Box::new(session) as Box<dyn std::any::Any>,
                    )))
                }));
                let mut report = analysis::exercise_with_renderer(
                    Some(&mut links),
                    facts,
                    &effective_manifest,
                    Some(project),
                    out,
                    None,
                    force,
                )?;
                report["sourceModelError"] = json!(parse_error);
                let mut limitations = vec![format!(
                    "Static HTML source-model extraction fell back to browserless link scanning ({parse_error})."
                )];
                limitations.extend(runtime_limitations);
                finalize_electron_plan_report(out, &mut report, "html-links", &limitations)?;
                Ok(report)
            }
        },
        ElectronPlanTarget::Url { host_spec } => {
            let mut effective_spec = manifest_spec.clone();
            if effective_spec.get("routeSelector").is_none() {
                effective_spec["routeSelector"] = json!("a[href]");
            }
            let temp_spec_dir = tempfile::tempdir().map_err(|e| failure(3, &e.to_string()))?;
            let effective_manifest = temp_spec_dir.path().join("dui.json");
            analysis::store(&effective_manifest, &effective_spec)?;
            let mut links = crate::html_map::HtmlLinks::new(Box::new(move || {
                let session =
                    start_universal_session(project, &host_spec).map_err(|(_, v)| v.to_string())?;
                Ok(Some((
                    session.port(),
                    Box::new(session) as Box<dyn std::any::Any>,
                )))
            }));
            let mut report = analysis::exercise_with_renderer(
                Some(&mut links),
                facts,
                &effective_manifest,
                Some(project),
                out,
                None,
                force,
            )?;
            finalize_electron_plan_report(out, &mut report, "html-links", &runtime_limitations)?;
            Ok(report)
        }
        ElectronPlanTarget::Command => {
            let mut report = analysis::exercise_with_renderer(
                None,
                facts,
                spec,
                Some(project),
                out,
                None,
                force,
            )?;
            let mut limitations = vec![ELECTRON_COMMAND_LIMITATION.to_owned()];
            limitations.extend(runtime_limitations);
            finalize_electron_plan_report(out, &mut report, "electron-runtime", &limitations)?;
            Ok(report)
        }
        ElectronPlanTarget::BinaryOnly => {
            let mut report = analysis::exercise_with_renderer(
                None,
                facts,
                spec,
                Some(project),
                out,
                None,
                force,
            )?;
            let mut limitations = vec![ELECTRON_BINARY_LIMITATION.to_owned()];
            limitations.extend(runtime_limitations);
            finalize_electron_plan_report(out, &mut report, "electron-runtime", &limitations)?;
            Ok(report)
        }
        ElectronPlanTarget::Static {
            root_rel,
            entry_path,
            root_dir: _,
            entry_file: _,
        } => {
            let mut report = analysis::exercise_with_renderer(
                None,
                facts,
                spec,
                Some(project),
                out,
                None,
                force,
            )?;
            let mut limitations = vec![format!(
                "No static HTML entry was found under Electron renderer root `{root_rel}` for `{entry_path}`; build the renderer or pass `--capture` for runtime capture."
            )];
            limitations.extend(runtime_limitations);
            finalize_electron_plan_report(out, &mut report, "electron-runtime", &limitations)?;
            Ok(report)
        }
    }
}
