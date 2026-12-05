use crate::{
    Reply, analysis,
    chromium::Browser,
    failure,
    ports::{Renderer, TypeOracle},
    surface::{NoopOracle, SurfaceAdapter},
    universal_web::{UniversalSession, collect_static_source_files, start_universal_session},
};
use dui_core::surface::{
    SURFACE_ELECTRON_DESKTOP, SupportTier, SurfaceCapabilities, SurfaceDescriptor, SurfaceKind,
    UnrenderableReason,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
};

const ELECTRON_RUNTIME_LIMITATION: &str = "Electron main process, BrowserWindow lifecycle, preload scripts, and renderer JavaScript were not executed; pass `--capture` or run `dui run` for pixel verification.";
const ELECTRON_COMMAND_LIMITATION: &str = "Configured Electron renderer command was not started without `--capture`; pass `--capture` or run `dui run` to start the renderer host and capture pixels.";
const ELECTRON_BINARY_LIMITATION: &str = "Electron `mode: \"binary\"` requires executing the Electron binary and was not launched without `--capture`; pass `--capture` or run `dui run` for pixel verification.";

fn electron_binary(project: &Path) -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("DUI_ELECTRON") {
        let path = PathBuf::from(explicit);
        return path.is_file().then_some(path);
    }
    let local_bin = project.join("node_modules/.bin/electron");
    if local_bin.is_file() {
        return Some(local_bin);
    }
    Command::new("electron")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()
        .filter(|s| s.success())
        .map(|_| PathBuf::from("electron"))
}

pub(crate) fn build_electron_preload_script(spec: &Value) -> Option<String> {
    let global_name = spec["preloadGlobal"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("electronAPI");
    let mocks = spec.get("ipcMocks").filter(|v| v.is_object())?;
    let global_json = serde_json::to_string(global_name).ok()?;
    let mocks_json = serde_json::to_string(mocks).ok()?;
    Some(format!(
        "(() => {{\n\
         const mocks = {mocks_json};\n\
         const api = {{}};\n\
         for (const [k, v] of Object.entries(mocks)) {{\n\
           api[k] = (..._args) => Promise.resolve(structuredClone(v));\n\
         }}\n\
         if (!globalThis[{global_json}]) {{\n\
           globalThis[{global_json}] = api;\n\
         }}\n\
         globalThis.__duiElectron = {{ runtime: 'electron', preloadGlobal: {global_json} }};\n\
         }})();"
    ))
}

fn renderer_host_spec(spec: &Value) -> Value {
    if let Some(url) = spec["rendererUrl"]
        .as_str()
        .or_else(|| spec["url"].as_str())
    {
        return json!({
            "host": "url",
            "url": url,
        });
    }
    if spec.get("rendererCommand").is_some() || spec.get("command").is_some() {
        let mut mapped = spec.clone();
        mapped["host"] = json!("command");
        if let Some(cmd) = spec.get("rendererCommand") {
            mapped["command"] = cmd.clone();
        }
        return mapped;
    }
    let root = spec["rendererRoot"]
        .as_str()
        .or_else(|| spec["root"].as_str())
        .unwrap_or("out/renderer");
    json!({
        "host": "static",
        "root": root,
        "spaFallback": spec["spaFallback"].as_bool().unwrap_or(true),
    })
}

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

fn run_plan_only(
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

struct ElectronOracle;

impl TypeOracle for ElectronOracle {
    fn facts(&self, project: &Path, spec: &Path) -> Reply {
        let mut facts = NoopOracle.facts(project, spec)?;
        facts["host"] = json!("electron");
        if let Ok(bytes) = fs::read(spec)
            && let Ok(manifest) = serde_json::from_slice::<Value>(&bytes)
        {
            let root = manifest["rendererRoot"]
                .as_str()
                .or_else(|| manifest["root"].as_str())
                .unwrap_or("out/renderer");
            let target = if project.join(root).is_dir() {
                root
            } else {
                "."
            };
            facts["sourceFiles"] = json!(collect_static_source_files(project, target));
        }
        Ok(facts)
    }
}

struct LazyElectronBrowser<'a> {
    project: &'a Path,
    manifest_spec: Value,
    exe: PathBuf,
    profile: Option<tempfile::TempDir>,
    session: Option<UniversalSession>,
    browser: Option<Browser>,
}

impl Renderer for LazyElectronBrowser<'_> {
    fn capture(
        &mut self,
        spec: &Value,
        input: &Value,
        width: u32,
        image: &Path,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        if self.browser.is_none() {
            let host_spec = renderer_host_spec(&self.manifest_spec);
            let session = start_universal_session(self.project, &host_spec)
                .map_err(|(_, v)| v.to_string())?;
            let profile = tempfile::tempdir()?;
            let browser = Browser::local(&self.exe, profile.path(), session.port())?;
            self.session = Some(session);
            self.profile = Some(profile);
            self.browser = Some(browser);
        }
        let mut capture_spec = spec.clone();
        if let Some(script) = build_electron_preload_script(&self.manifest_spec) {
            let combined = match capture_spec["initScript"].as_str() {
                Some(existing) if !existing.is_empty() => format!("{script}\n{existing}"),
                _ => script,
            };
            capture_spec["initScript"] = json!(combined);
        }
        let browser = self.browser.as_mut().ok_or("browser unavailable")?;
        browser.capture(&capture_spec, input, width, image)
    }

    fn render_back_batch(
        &mut self,
        jobs: &[dui_ports::RenderBackJob<'_>],
    ) -> Vec<Result<f64, String>> {
        crate::chromium::render_back_in(&mut Vec::new(), self.browser.as_mut(), 1, jobs)
    }
}

pub(crate) struct ElectronDesktopSurface;

impl SurfaceAdapter for ElectronDesktopSurface {
    fn descriptor(&self) -> SurfaceDescriptor {
        SurfaceDescriptor {
            id: SURFACE_ELECTRON_DESKTOP.into(),
            kind: SurfaceKind::Desktop,
            tier: SupportTier::Universal,
            host_kinds: vec!["electron".into()],
            capabilities: SurfaceCapabilities {
                state_injection: false,
                live_edit: false,
                link_discovery: true,
                render_tree: true,
                box_model: true,
                pixel_capture: true,
            },
        }
    }

    fn oracle(&self) -> &dyn TypeOracle {
        &ElectronOracle
    }

    fn check_env(&self) -> Result<(), UnrenderableReason> {
        let exe = crate::chromium::executable();
        if exe.is_file() {
            Ok(())
        } else {
            Err(UnrenderableReason::new(
                "no-browser",
                crate::chromium::missing_detail(),
            ))
        }
    }

    fn run(&self, project: &Path, spec: &Path, out: &Path, force: bool) -> Reply {
        let manifest_spec: Value =
            serde_json::from_slice(&fs::read(spec).map_err(|e| failure(2, &e.to_string()))?)
                .map_err(|e| failure(2, &e.to_string()))?;
        let plan_only = manifest_spec["capture"] == false;
        if plan_only {
            let facts = analysis::analyze_with_oracle(self.oracle(), project, spec)?;
            return run_plan_only(project, spec, &manifest_spec, facts, out, force);
        }
        if manifest_spec["mode"].as_str() == Some("binary") && electron_binary(project).is_none() {
            let reason = UnrenderableReason::new(
                "no-electron-binary",
                "Electron binary not found (install electron or set DUI_ELECTRON)",
            );
            let reply = crate::surface::unrenderable_reply(SURFACE_ELECTRON_DESKTOP, &reason);
            let _ = fs::create_dir_all(out);
            let _ = analysis::store(&out.join("report.json"), &reply);
            return Err((5, reply));
        }
        let facts = analysis::analyze_with_oracle(self.oracle(), project, spec)?;
        let exe = crate::chromium::executable();
        let browser_version = crate::chromium::version_tag(&exe);
        let mut lazy = LazyElectronBrowser {
            project,
            manifest_spec,
            exe: exe.clone(),
            profile: None,
            session: None,
            browser: None,
        };
        let renderer = exe.is_file().then_some(&mut lazy as &mut dyn Renderer);
        analysis::exercise_with_renderer(
            renderer,
            facts,
            spec,
            Some(project),
            out,
            browser_version,
            force,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_electron_preload_ipc_mock_script() {
        let spec = json!({
            "host": "electron",
            "preloadGlobal": "desktopBridge",
            "ipcMocks": { "getVersion": "45.0.0" }
        });
        let script = build_electron_preload_script(&spec).expect("preload script");
        assert!(script.contains("\"desktopBridge\""));
        assert!(script.contains("\"getVersion\":\"45.0.0\""));
    }

    #[test]
    fn plans_static_electron_renderer_pages_and_reciprocal_links_without_chromium() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let project = tmp.path().join("desktop-app");
        let renderer = project.join("out/renderer");
        fs::create_dir_all(&renderer).expect("renderer dir");
        fs::write(
            renderer.join("index.html"),
            r#"<!doctype html>
<html lang="en">
  <head><meta charset="utf-8" /><title>Electron Desktop</title></head>
  <body style="font-family:sans-serif;padding:24px">
    <h1>Workspace Studio</h1>
    <p id="version">loading...</p>
    <nav>
      <a href="/preferences.html">Preferences</a>
      <a href="/missing.html">Missing</a>
    </nav>
    <script>
      const link = document.createElement("a");
      link.href = "/script-only.html";
      document.body.append(link);
      window.electronAPI.getAppVersion().then((v) => {
        document.getElementById("version").textContent = "Electron " + v;
      });
    </script>
  </body>
</html>"#,
        )
        .expect("index.html");
        fs::write(
            renderer.join("preferences.html"),
            r#"<!doctype html>
<html lang="en">
  <head><meta charset="utf-8" /><title>Preferences</title></head>
  <body style="font-family:sans-serif;padding:24px">
    <h1>Desktop Preferences</h1>
    <a href="/">Back to Workspace</a>
  </body>
</html>"#,
        )
        .expect("preferences.html");
        fs::write(
            renderer.join("script-only.html"),
            "<!doctype html><html><body><h1>Script Only</h1></body></html>",
        )
        .expect("script-only.html");

        let spec = tmp.path().join("map.json");
        fs::write(
            &spec,
            serde_json::to_vec(&json!({
                "host": "electron",
                "rendererRoot": "out/renderer",
                "widths": [1024, 1440],
                "routeSelector": "a[href]",
                "ipcMocks": { "getAppVersion": "45.0.0" },
                "capture": false,
                "htmlSnapshots": false,
                "discoverOverlays": false,
            }))
            .expect("serialize manifest"),
        )
        .expect("write manifest");

        let out = tmp.path().join("out");
        let report = ElectronDesktopSurface
            .run(&project, &spec, &out, false)
            .expect("plan-only Electron map should succeed without Chromium");

        assert_eq!(report["surface"], SURFACE_ELECTRON_DESKTOP);
        assert!(report["browser"].is_null());
        assert_eq!(report["sourceModel"], "source-model.json");
        assert_eq!(report["sourceEntry"], "out/renderer/index.html");
        assert_eq!(report["discoveredRoutes"], json!(["/preferences.html"]));
        assert_eq!(report["coverage"]["planned"], 4);
        assert_eq!(report["coverage"]["captured"], 0);
        assert_eq!(report["coverage"]["verified"], 0);
        assert_eq!(report["coverage"]["capturedRenderable"], 0);

        let cells = report["cells"].as_array().expect("cells array");
        assert_eq!(cells.len(), 4);
        assert!(cells.iter().all(|cell| {
            cell["status"] == "unverified"
                && cell["reason"] == "not-rendered"
                && cell.get("image").is_none()
        }));
        let paths: BTreeSet<&str> = cells.iter().filter_map(|c| c["path"].as_str()).collect();
        assert_eq!(paths, BTreeSet::from(["/", "/preferences.html"]));

        assert_eq!(report["screenDiscovery"]["kind"], "html-source");
        assert_eq!(report["screenDiscovery"]["declared"], 2);
        assert_eq!(report["screenDiscovery"]["resolvedRelations"], 2);
        assert_eq!(
            report["screenDiscovery"]["unresolvedRelations"]
                .as_array()
                .map(Vec::len),
            Some(1)
        );
        let limitations: Vec<&str> = report["screenDiscovery"]["limitations"]
            .as_array()
            .expect("limitations")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(
            limitations
                .iter()
                .any(|line| line.contains("Electron main process"))
        );
        assert!(
            limitations
                .iter()
                .any(|line| line.contains("window.electronAPI"))
        );
        assert!(limitations.iter().any(|line| line.contains("script-only")));

        let graph: Value =
            serde_json::from_slice(&fs::read(out.join("graph.json")).expect("read graph"))
                .expect("parse graph");
        assert_eq!(graph["sourceModel"], "source-model.json");
        assert_eq!(graph["screenDiscovery"]["kind"], "html-source");
        let screen_nodes: Vec<&Value> = graph["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .filter(|node| node["kind"] == "screen")
            .collect();
        assert_eq!(screen_nodes.len(), 2);
        let home_node = screen_nodes
            .iter()
            .find(|node| node["id"] == "route:/")
            .expect("home screen");
        assert_eq!(home_node["component"], "out/renderer/index.html#document");
        assert_eq!(home_node["location"]["file"], "out/renderer/index.html");
        let prefs_node = screen_nodes
            .iter()
            .find(|node| node["id"] == "route:/preferences.html")
            .expect("preferences screen");
        assert_eq!(
            prefs_node["component"],
            "out/renderer/preferences.html#document"
        );
        assert_eq!(
            prefs_node["location"]["file"],
            "out/renderer/preferences.html"
        );

        let mut links: Vec<(&str, &str)> = graph["edges"]
            .as_array()
            .expect("edges")
            .iter()
            .filter(|edge| edge["kind"] == "linksTo")
            .filter_map(|edge| Some((edge["source"].as_str()?, edge["target"].as_str()?)))
            .collect();
        links.sort();
        assert_eq!(
            links,
            vec![
                ("route:/", "route:/preferences.html"),
                ("route:/preferences.html", "route:/"),
            ]
        );

        let model_text = fs::read_to_string(out.join("source-model.json")).expect("read model");
        let model =
            dui_core::source_model::SourceModel::from_json(&model_text).expect("valid schema v1");
        assert_eq!(model.screens.len(), 2);
        assert_eq!(model.files.len(), 2);
    }

    #[test]
    fn plan_only_electron_command_binary_and_missing_root_report_runtime_limitations() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let project = tmp.path().join("electron-neg");
        fs::create_dir_all(&project).expect("project dir");

        // 1. rendererCommand must never be executed during plan-only discovery.
        let marker = tmp.path().join("command-ran");
        let cmd_spec = tmp.path().join("cmd.json");
        fs::write(
            &cmd_spec,
            serde_json::to_vec(&json!({
                "host": "electron",
                "rendererCommand": ["sh", "-c", format!("touch {}", marker.display())],
                "widths": [1024],
                "capture": false,
            }))
            .expect("serialize cmd"),
        )
        .expect("write cmd");
        let cmd_report = ElectronDesktopSurface
            .run(&project, &cmd_spec, &tmp.path().join("out-cmd"), false)
            .expect("plan-only command host succeeds without running command");
        assert!(
            !marker.exists(),
            "rendererCommand must not run without --capture"
        );
        assert!(
            cmd_report["screenDiscovery"]["limitations"]
                .as_array()
                .expect("cmd limitations")
                .iter()
                .filter_map(Value::as_str)
                .any(|line| line.contains("renderer command"))
        );

        // 2. Binary mode without a static root plans cleanly and reports the binary limitation.
        let bin_spec = tmp.path().join("bin.json");
        fs::write(
            &bin_spec,
            serde_json::to_vec(&json!({
                "host": "electron",
                "mode": "binary",
                "widths": [1024],
                "capture": false,
            }))
            .expect("serialize bin"),
        )
        .expect("write bin");
        let bin_report = ElectronDesktopSurface
            .run(&project, &bin_spec, &tmp.path().join("out-bin"), false)
            .expect("plan-only binary mode succeeds without Electron binary");
        assert!(
            bin_report["screenDiscovery"]["limitations"]
                .as_array()
                .expect("bin limitations")
                .iter()
                .filter_map(Value::as_str)
                .any(|line| line.contains("mode: \"binary\""))
        );

        // 3. Missing static rendererRoot does not fail with no-browser and reports the limitation.
        let missing_spec = tmp.path().join("missing.json");
        fs::write(
            &missing_spec,
            serde_json::to_vec(&json!({
                "host": "electron",
                "rendererRoot": "out/renderer",
                "widths": [1024],
                "capture": false,
            }))
            .expect("serialize missing"),
        )
        .expect("write missing");
        let missing_report = ElectronDesktopSurface
            .run(
                &project,
                &missing_spec,
                &tmp.path().join("out-missing"),
                false,
            )
            .expect("plan-only missing rendererRoot plans with limitation");
        assert!(
            missing_report["screenDiscovery"]["limitations"]
                .as_array()
                .expect("missing limitations")
                .iter()
                .filter_map(Value::as_str)
                .any(|line| line.contains("No static HTML entry"))
        );

        // 4. Escaping rendererRoot is rejected with exit 2.
        let escape_spec = tmp.path().join("escape.json");
        fs::write(
            &escape_spec,
            serde_json::to_vec(&json!({
                "host": "electron",
                "rendererRoot": "../outside",
                "widths": [1024],
                "capture": false,
            }))
            .expect("serialize escape"),
        )
        .expect("write escape");
        let (code, _) = ElectronDesktopSurface
            .run(
                &project,
                &escape_spec,
                &tmp.path().join("out-escape"),
                false,
            )
            .expect_err("escaping rendererRoot must be rejected");
        assert_eq!(code, 2);
    }

    #[test]
    fn recovers_malformed_static_html_and_uses_browserless_links_for_renderer_url() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;

        let tmp = tempfile::tempdir().expect("tempdir");
        let project = tmp.path().join("malformed-app");
        let renderer = project.join("out/renderer");
        fs::create_dir_all(&renderer).expect("renderer dir");
        // Malformed tag causes a tree-sitter HTML parse error, exercising the browserless
        // HtmlLinks fallback over the in-process static server.
        fs::write(
            renderer.join("index.html"),
            "<!doctype html><html><body><div <>Broken</div><a href=\"/preferences.html\">Prefs</a></body></html>",
        )
        .expect("malformed index");
        fs::write(
            renderer.join("preferences.html"),
            "<!doctype html><html><body><h1>Prefs</h1><a href=\"/\">Home</a></body></html>",
        )
        .expect("preferences");

        let spec = tmp.path().join("malformed.json");
        fs::write(
            &spec,
            serde_json::to_vec(&json!({
                "host": "electron",
                "rendererRoot": "out/renderer",
                "widths": [1024],
                "capture": false,
            }))
            .expect("serialize malformed spec"),
        )
        .expect("write malformed spec");

        let fallback_out = tmp.path().join("out-fallback");
        let report = ElectronDesktopSurface
            .run(&project, &spec, &fallback_out, false)
            .expect("malformed static HTML should still map via HtmlLinks");
        assert_eq!(report["surface"], SURFACE_ELECTRON_DESKTOP);
        assert!(report["sourceModelError"].is_null());
        assert_eq!(report["discoveredRoutes"], json!(["/preferences.html"]));
        assert_eq!(report["screenDiscovery"]["kind"], "html-source");
        assert!(
            report["screenDiscovery"]["diagnostics"]
                .as_array()
                .is_some_and(|diagnostics| diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic["code"] == "html-parse-recovered")),
            "{}",
            report["screenDiscovery"]["diagnostics"]
        );
        let graph: Value = serde_json::from_slice(
            &fs::read(fallback_out.join("graph.json")).expect("read fallback graph"),
        )
        .expect("parse fallback graph");
        let mut links: Vec<(&str, &str)> = graph["edges"]
            .as_array()
            .expect("edges")
            .iter()
            .filter(|edge| edge["kind"] == "linksTo")
            .filter_map(|edge| Some((edge["source"].as_str()?, edge["target"].as_str()?)))
            .collect();
        links.sort();
        assert_eq!(
            links,
            vec![
                ("route:/", "route:/preferences.html"),
                ("route:/preferences.html", "route:/"),
            ]
        );

        // Loopback rendererUrl uses browserless HtmlLinks without Chromium.
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().expect("addr").port();
        let server = std::thread::spawn(move || {
            for _ in 0..3 {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut req_line = String::new();
                let mut reader = BufReader::new(stream.try_clone().expect("clone"));
                if reader.read_line(&mut req_line).is_err() || req_line.is_empty() {
                    continue;
                }
                let mut header = String::new();
                while reader.read_line(&mut header).is_ok_and(|n| n > 0) && header.trim_end() != ""
                {
                    header.clear();
                }
                let target = req_line.split_whitespace().nth(1).unwrap_or("/");
                let body = if target == "/preferences.html" {
                    "<!doctype html><html><title>Prefs</title><body><a href=\"/\">Home</a></body></html>"
                } else {
                    "<!doctype html><html><title>Home</title><body><a href=\"/preferences.html\">Prefs</a></body></html>"
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        let url_spec = tmp.path().join("url.json");
        fs::write(
            &url_spec,
            serde_json::to_vec(&json!({
                "host": "electron",
                "rendererUrl": format!("http://127.0.0.1:{port}/"),
                "widths": [1024],
                "capture": false,
            }))
            .expect("serialize url spec"),
        )
        .expect("write url spec");
        let url_out = tmp.path().join("out-url");
        let url_report = ElectronDesktopSurface
            .run(&project, &url_spec, &url_out, false)
            .expect("rendererUrl should map without Chromium");
        let _ = server.join();
        assert_eq!(url_report["surface"], SURFACE_ELECTRON_DESKTOP);
        assert_eq!(url_report["discoveredRoutes"], json!(["/preferences.html"]));
        assert_eq!(url_report["screenDiscovery"]["kind"], "html-links");
    }
}
