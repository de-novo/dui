//! The Electron desktop surface: maps the renderer pages of an Electron app and captures them on request.

mod host;
mod plan;

use crate::{
    Reply, analysis, failure,
    ports::{Renderer, TypeOracle},
    surface::{NoopOracle, SurfaceAdapter},
    universal_web::collect_static_source_files,
};
use dui_core::surface::{
    SURFACE_ELECTRON_DESKTOP, SupportTier, SurfaceCapabilities, SurfaceDescriptor, SurfaceKind,
    UnrenderableReason,
};
use host::{LazyElectronBrowser, electron_binary};
use plan::PlanOnlyRun;
use serde_json::{Value, json};
use std::{fs, path::Path};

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
            return PlanOnlyRun {
                project,
                spec,
                manifest: &manifest_spec,
                out,
                force,
            }
            .run(facts);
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
    use super::ElectronDesktopSurface;
    use dui_core::surface::SURFACE_ELECTRON_DESKTOP;
    use dui_ports::SurfaceAdapter;
    use serde_json::{Value, json};
    use std::{collections::BTreeSet, fs};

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
        use std::{
            io::{BufRead, BufReader, Write},
            net::TcpListener,
        };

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
