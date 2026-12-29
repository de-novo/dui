use crate::{Reply, archive, failure, replay::io};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

/// Map a project. Without `capture` (the default) the map holds no evidence and starts no browser:
/// screens, states and widths are planned, each web screen's HTML is read once for its links, and
/// cells stay `not-rendered`. With `capture` (`--capture`) every planned cell is captured
/// (docs/en/web-viewer.md#shared-screen-maps, AGENTS.md#never).
pub fn capture(project: &Path, capture: bool) -> Reply {
    capture_target(project, None, capture)
}

pub(crate) enum WebTarget<'a> {
    Url(&'a str),
    BuildDir(&'a Path),
}

pub(crate) fn capture_target(
    project: &Path,
    target: Option<WebTarget<'_>>,
    capture: bool,
) -> Reply {
    let project = project.canonicalize().map_err(io)?;
    // Narrow framework hook: Astro source roots have a static-build source model and must
    // not fall through to generic Vite or static-HTML discovery.
    if target.is_none() && crate::astro_map::is_astro_project(&project) {
        return crate::astro_map::capture(&project, capture);
    }
    if target.is_none()
        && let Some((app, adapter)) = crate::native_map::target(&project)?
    {
        let inventory = adapter.discover(&app)?;
        let provenance = archive::provenance(&app)?;
        return archive::publish(provenance, |out| inventory.archive(out, &project));
    }
    if target.is_none()
        && !capture
        && let Some(reply) = crate::route_inventory::publish_if_supported(&project)?
    {
        return reply;
    }
    // Inputs alone select fixture values, without requesting host discovery.
    if !capture
        && target.is_none()
        && project.join("dui.json").exists()
        && let Some(entry) = dui_lang_html::conventional_entry(&project)
        && plain_html_with_inputs(&project)?
    {
        return crate::html_map::publish(&project, &entry, true);
    }
    // An explicit host/profile keeps its existing route discovery and capture contract.
    if !capture && target.is_none() && !project.join("dui.json").exists() {
        let non_tsx_framework =
            crate::surface::is_next_project(&project) || crate::vue::is_vue_project(&project);
        if !non_tsx_framework && let Some(entry) = crate::tsx_map::entry(&project)? {
            return crate::tsx_map::publish(&project, &entry);
        }
        if !non_tsx_framework
            && let Some(entry) = crate::nextjs::discover_root_layout_entry(&project)
        {
            return crate::tsx_map::publish(&project, &entry);
        }
        if !non_tsx_framework && let Some(entry) = dui_lang_html::conventional_entry(&project) {
            return crate::html_map::publish(&project, &entry, false);
        }
    }
    let work = tempfile::tempdir().map_err(io)?;
    let manifest = work.path().join("map.json");
    let explicit = target.is_some();
    let framework_inventory = match target {
        None => {
            if !capture
                && !project.join("dui.json").exists()
                && !is_vite_project(&project)
                && !crate::vue::is_vue_project(&project)
                && crate::surface::detect_map_surface(&project)?.is_none()
                && let Some(err) = crate::tsx_map::unproven_entry_diagnostic(&project)?
            {
                return Err(err);
            }
            discover_with_inventory(&project, &manifest)?
        }
        Some(target) => {
            let mut profile = match target {
                WebTarget::Url(url)
                    if is_vite_project(&project)
                        && !crate::route_inventory::is_supported_project(&project) =>
                {
                    url_with_router(&project, url)?
                }
                target => web_manifest(&project, target)?,
            };
            let inventory = try_enrich_framework_inventory(&project, &mut profile);
            fs::write(&manifest, serde_json::to_vec(&profile).map_err(io)?).map_err(io)?;
            inventory
        }
    };
    if !capture {
        plan_only(&manifest)?;
    }
    let result = archive::capture(
        &project,
        &manifest,
        None,
        archive::Capture::Run {
            force: explicit,
            inventory: framework_inventory.as_ref(),
        },
    );
    if let Ok(report) | Err((5, report)) = &result
        && let Some(line) = summary_line(report)
    {
        eprintln!("{line}");
    }
    result
}

fn plain_html_with_inputs(project: &Path) -> Result<bool, (u8, Value)> {
    let profile = crate::surface::read_project_profile(project)?;
    if !profile
        .as_object()
        .is_some_and(|fields| fields.len() == 1 && fields.contains_key("sourceInputs"))
    {
        return Ok(false);
    }
    // A package manifest alone triggers the host fallback. Here the HTML
    // entry is already known, so only a competing project should displace it.
    let signals = crate::surface::probe_project_surface_signals(project, &profile);
    Ok(!signals.has_vite
        && !signals.has_next
        && !crate::route_inventory::is_supported_project(project)
        && !crate::vue::is_vue_project(project)
        && crate::nextjs::discover_root_layout_entry(project).is_none()
        && matches!(crate::tsx_map::entry(project), Ok(None)))
}

/// A map without evidence: no browser, images, HTML snapshots or dialog probing; the analysis
/// reads each screen's HTML once at its widest width for links and leaves every cell
/// `not-rendered`.
fn plan_only(manifest: &Path) -> Result<(), (u8, Value)> {
    let mut spec: Value = serde_json::from_slice(&fs::read(manifest).map_err(io)?).map_err(io)?;
    spec["capture"] = json!(false);
    spec["htmlSnapshots"] = json!(false);
    spec["discoverOverlays"] = json!(false);
    fs::write(manifest, serde_json::to_vec(&spec).map_err(io)?).map_err(io)
}

/// One line for a person watching `dui map`: cells, wall time and the slowest phase.
fn summary_line(report: &Value) -> Option<String> {
    let timings = report.get("timings")?;
    let seconds = |ms: &Value| format!("{:.1} s", ms.as_u64().unwrap_or(0) as f64 / 1000.0);
    let cells = report["coverage"]["planned"]
        .as_u64()
        .unwrap_or_else(|| report["cells"].as_array().map_or(0, Vec::len) as u64);
    let captured = report["coverage"]["captured"].as_u64().unwrap_or(0);
    let verified = report["coverage"]["verified"].as_u64().unwrap_or(0);
    let captured_renderable = report["coverage"]["capturedRenderable"]
        .as_u64()
        .unwrap_or(captured);
    let coverage_detail = if captured_renderable == 0 {
        "no captured renderable cells".to_owned()
    } else {
        format!("{verified}/{captured_renderable} verified captured renderable")
    };
    let mut line = format!(
        "dui map: {cells} planned, {captured} captured, {coverage_detail} in {}",
        seconds(&timings["wallMs"])
    );
    if captured == 0 && report["browser"].is_null() {
        let screens: std::collections::BTreeSet<&str> = report["cells"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c["path"].as_str())
            .collect();
        let screens = match screens.len() {
            1 => "1 screen".to_owned(),
            n => format!("{n} screens"),
        };
        let without_runtime = if report["surface"] == dui_core::surface::SURFACE_ANDROID_MOBILE {
            "without an emulator"
        } else {
            "without a browser"
        };
        return Some(format!(
            "dui map: {screens}, {cells} planned {without_runtime}, {captured} captured, {coverage_detail} in {}; capture them with --capture",
            seconds(&timings["wallMs"])
        ));
    }
    if let Some(phase) = timings["slowestPhase"].as_str() {
        line.push_str(&format!(
            "; slowest phase {phase} ({} over {} captures)",
            seconds(&timings["totals"][format!("{phase}Ms")]),
            timings["capturedCells"]
        ));
    }
    // Unverified cells by the kind of failure, most frequent first.
    let mut kinds: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for cell in report["cells"].as_array().into_iter().flatten() {
        if cell["status"] == "unverified"
            && let Some(reason) = cell["reason"].as_str()
            && reason != "not-rendered"
        {
            let kind = reason.split(':').next().unwrap_or(reason);
            *kinds.entry(kind).or_default() += 1;
        }
    }
    let not_captured = report["cells"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["status"] == "unverified" && c["reason"] == "not-rendered")
        .count();
    if not_captured > 0 {
        line.push_str(&format!("; not captured: {not_captured} not-rendered"));
    }
    if !kinds.is_empty() {
        let mut kinds: Vec<_> = kinds.into_iter().collect();
        kinds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let parts: Vec<String> = kinds.iter().map(|(k, n)| format!("{n} {k}")).collect();
        line.push_str(&format!("; unverified after capture: {}", parts.join(", ")));
    }
    if let Some(diags) = report["mockDiagnostics"]
        .as_array()
        .filter(|d| !d.is_empty())
    {
        let codes: Vec<&str> = diags.iter().filter_map(|d| d["code"].as_str()).collect();
        if !codes.is_empty() {
            line.push_str(&format!("; mock diagnostics: {}", codes.join(", ")));
        }
    }
    Some(line)
}

fn resolve_profile_paths(project: &Path, profile: &mut Value) {
    // The generated manifest lives outside the project. Keep profile resources
    // relative to the user's dui.json when passing them to the existing renderer.
    let resolve_entry = |entry: &mut Value| {
        for key in ["storageState", "mockPreload", "localesDir"] {
            if let Some(rel) = entry.get(key).and_then(Value::as_str)
                && !rel.is_empty()
                && !Path::new(rel).is_absolute()
            {
                entry[key] = json!(project.join(rel));
            }
        }
        if let Some(packs) = entry.get_mut("rulePacks").and_then(Value::as_array_mut) {
            for pack in packs {
                if let Some(rel) = pack.as_str()
                    && !rel.is_empty()
                    && !Path::new(rel).is_absolute()
                {
                    *pack = json!(project.join(rel));
                }
            }
        }
    };
    resolve_entry(profile);
    if let Some(scenarios) = profile.get_mut("scenarios").and_then(Value::as_array_mut) {
        for scenario in scenarios {
            resolve_entry(scenario);
        }
    }
}

fn web_manifest(project: &Path, target: WebTarget<'_>) -> Reply {
    let mut profile = crate::surface::read_project_profile(project)?;
    let fields = profile
        .as_object_mut()
        .ok_or_else(|| failure(2, "dui.json must be an object"))?;
    match target {
        WebTarget::Url(url) => {
            let (_, path) =
                crate::universal_web::parse_loopback_url(url).map_err(|e| failure(2, &e))?;
            fields.insert("host".into(), json!("url"));
            fields.insert("url".into(), json!(url));
            fields.insert("path".into(), json!(path));
        }
        WebTarget::BuildDir(dir) => {
            let root = project
                .join(dir)
                .canonicalize()
                .map_err(|e| failure(2, &format!("invalid build directory: {e}")))?;
            let relative = root
                .strip_prefix(project)
                .ok()
                .filter(|_| root.is_dir())
                .ok_or_else(|| failure(2, "build directory must be inside the project"))?;
            let entry = fields.get("path").and_then(Value::as_str).unwrap_or("/");
            let fallback = fields
                .get("spaFallback")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let file = crate::universal_web::resolve_static_file(&root, entry, fallback);
            if !file.is_some_and(|path| {
                path.extension().is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm")
                })
            }) {
                return Err(failure(
                    2,
                    &format!(
                        "no built HTML page for {entry}; set path in dui.json to the build entry"
                    ),
                ));
            }
            fields.insert("host".into(), json!("static"));
            fields.insert("root".into(), json!(relative));
            fields.remove("url");
        }
    }
    fields.insert(
        "surface".into(),
        json!(dui_core::surface::SURFACE_UNIVERSAL_WEB),
    );
    fields.remove("rendererUrl");
    apply_discovery_defaults(&mut profile);
    resolve_profile_paths(project, &mut profile);
    Ok(profile)
}

fn apply_discovery_defaults(manifest: &mut Value) {
    if manifest.get("widths").is_none() {
        manifest["widths"] = json!([375, 1280]);
    }
    if manifest.get("routeSelector").is_none() {
        manifest["routeSelector"] = json!("a[href]");
    }
    if manifest.get("discoverOverlays").is_none() {
        manifest["discoverOverlays"] = json!(true);
    }
}

fn try_enrich_framework_inventory(
    project: &Path,
    profile: &mut Value,
) -> Option<crate::route_inventory::RouteInventory> {
    match crate::route_inventory::extract_for_project(project) {
        Ok(Some(inventory)) => {
            crate::route_inventory::enrich_web_manifest(profile, &inventory);
            Some(inventory)
        }
        Ok(None) => None,
        Err((_, detail)) => {
            let reason = detail["error"]
                .as_str()
                .unwrap_or("framework route inventory unavailable");
            let note = format!(
                "Framework route inventory was unavailable ({reason}); using explicit runtime profile discovery."
            );
            if let Some(discovery) = profile
                .get_mut("screenDiscovery")
                .and_then(Value::as_object_mut)
            {
                match discovery
                    .get_mut("limitations")
                    .and_then(Value::as_array_mut)
                {
                    Some(limits) => limits.push(json!(note)),
                    None => {
                        discovery.insert("limitations".into(), json!([note]));
                    }
                }
            }
            None
        }
    }
}

pub(crate) fn discover(project: &Path, manifest: &Path) -> Result<(), (u8, serde_json::Value)> {
    discover_with_inventory(project, manifest).map(|_| ())
}

fn discover_with_inventory(
    project: &Path,
    manifest: &Path,
) -> Result<Option<crate::route_inventory::RouteInventory>, (u8, serde_json::Value)> {
    if let Some(non_vite) = crate::surface::detect_map_surface(project)? {
        // `"host": "url"` on a Vite project: read the router, then capture the running app.
        let mut profile = match non_vite["url"].as_str() {
            Some(url)
                if non_vite["host"] == "url"
                    && is_vite_project(project)
                    && !crate::route_inventory::is_supported_project(project) =>
            {
                url_with_router(project, url)?
            }
            _ => non_vite,
        };
        let inventory = try_enrich_framework_inventory(project, &mut profile);
        resolve_profile_paths(project, &mut profile);
        let bytes = serde_json::to_vec_pretty(&profile).map_err(io)?;
        fs::write(manifest, bytes).map_err(io)?;
        return Ok(inventory);
    }
    if crate::route_inventory::is_supported_project(project) && !is_vite_project(project) {
        return Err(failure(
            2,
            "framework route-inventory capture requires a runtime target (--url URL, --build-dir DIR, or a dui.json web host profile)",
        ));
    }
    let mut routed = vite_discovery(project)?;
    let inventory = try_enrich_framework_inventory(project, &mut routed);
    resolve_profile_paths(project, &mut routed);
    fs::write(manifest, serde_json::to_vec(&routed).map_err(io)?).map_err(io)?;
    Ok(inventory)
}

/// A Vite project: `vite` in the app's package.json or a `vite.config.*` file.
fn is_vite_project(project: &Path) -> bool {
    let profile: Value = fs::read(project.join("dui.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_else(|| json!({}));
    let app_root = profile["appRoot"]
        .as_str()
        .map_or_else(|| project.to_path_buf(), |rel| project.join(rel));
    let pkg: Value = fs::read(app_root.join("package.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null);
    crate::surface::package_has_dep(&pkg, "vite")
        || crate::surface::has_config_prefix(&app_root, "vite.config")
}

/// Map a running Vite app at `url` with the routes its router declares. Link crawl still runs
/// on top. Without router routes this is the plain URL map.
fn url_with_router(project: &Path, url: &str) -> Reply {
    let mut profile = web_manifest(project, WebTarget::Url(url))?;
    let Ok(routed) = vite_discovery(project) else {
        return Ok(profile);
    };
    if routed["screenDiscovery"]["mode"] != "router" {
        return Ok(profile);
    }
    let requested = profile["path"].as_str().unwrap_or("/").to_owned();
    for key in [
        "path",
        "readySelector",
        "hasScreenAssertion",
        "cookies",
        "scenarios",
        "requiresAuthentication",
        "screenDiscovery",
        "derivedScreenAssertions",
        "screenAssertionDerivation",
        "linkDefaults",
        "routeSelector",
    ] {
        match routed.get(key) {
            Some(value) => profile[key] = value.clone(),
            None => {
                if let Some(fields) = profile.as_object_mut() {
                    fields.remove(key);
                }
            }
        }
    }
    // A deep URL is captured too, as one more screen.
    let routed_paths: Vec<&str> = std::iter::once(&routed["path"])
        .chain(
            routed["scenarios"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|s| &s["path"]),
        )
        .filter_map(Value::as_str)
        .collect();
    if requested != "/" && !routed_paths.contains(&requested.as_str()) {
        let screen = json!({
            "path": requested,
            "readySelector": routed["readySelector"],
            "hasScreenAssertion": routed["hasScreenAssertion"],
        });
        if let Some(scenarios) = profile["scenarios"].as_array_mut() {
            scenarios.push(screen);
        } else {
            profile["scenarios"] = json!([screen]);
        }
        profile["screenDiscovery"]["sources"][&requested] = json!({"kind": "entry"});
    }
    resolve_profile_paths(project, &mut profile);
    Ok(profile)
}

/// Run the Vite route discovery and return its capture manifest.
fn vite_discovery(project: &Path) -> Reply {
    if crate::vue::is_vue_project(project) {
        let mut routed = crate::vue::discover(project)?;
        crate::source_assertions::attach_derived(project, &mut routed);
        return Ok(routed);
    }
    let work = tempfile::tempdir().map_err(io)?;
    crate::typescript::write_vite_selection(project, &project.join("dui.json"), work.path())
        .map_err(io)?;
    let vite_dir = work.path().join("vite");
    fs::create_dir_all(&vite_dir).map_err(io)?;
    let discover = vite_dir.join("discover.mjs");
    fs::write(
        work.path().join("typescript-compiler-discovery.mjs"),
        include_str!(concat!(
            env!("OUT_DIR"),
            "/typescript-compiler-discovery.mjs"
        )),
    )
    .and_then(|_| {
        fs::write(
            vite_dir.join("module-resolution.mjs"),
            include_str!(concat!(env!("OUT_DIR"), "/vite/module-resolution.mjs")),
        )
    })
    .map_err(io)?;
    let adapter = include_str!(concat!(env!("OUT_DIR"), "/vite/discover.mjs"));
    fs::write(&discover, adapter).map_err(io)?;
    fs::write(
        vite_dir.join("parser.mjs"),
        include_str!(concat!(env!("OUT_DIR"), "/vite/parser.mjs")),
    )
    .map_err(io)?;
    let result = Command::new("node")
        .arg(discover)
        .arg(project)
        .arg(include_str!("../../../rules/web.json"))
        .output()
        .map_err(io)?;
    if !result.status.success() {
        return Err(failure(3, &String::from_utf8_lossy(&result.stderr)));
    }
    let mut routed: Value =
        serde_json::from_slice(&result.stdout).map_err(|e| failure(3, &e.to_string()))?;
    crate::source_assertions::attach_derived(project, &mut routed);
    Ok(routed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_map_uses_the_project_entry_and_checks_the_resolved_html() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().canonicalize().expect("project");
        let build = project.join("output");
        fs::create_dir_all(build.join("start")).expect("build");
        fs::write(build.join("start/index.html"), "<h1>Start</h1>").expect("entry");
        fs::write(project.join("dui.json"), r#"{"host":"url","url":"http://localhost:80","rendererUrl":"old","path":"/start","widths":[412]}"#).expect("profile");
        let manifest =
            web_manifest(&project, WebTarget::BuildDir(Path::new("output"))).expect("map");
        assert_eq!(manifest["host"], "static");
        assert_eq!(manifest["root"], "output");
        assert_eq!(manifest["path"], "/start");
        assert_eq!(manifest["widths"], json!([412]));
        assert!(manifest.get("rendererUrl").is_none());
        assert!(manifest.get("url").is_none());
        fs::remove_file(build.join("start/index.html")).expect("remove entry");
        assert_eq!(
            web_manifest(&project, WebTarget::BuildDir(&build))
                .expect_err("missing HTML")
                .0,
            2
        );
        let outside = tempfile::tempdir().expect("outside");
        assert_eq!(
            web_manifest(&project, WebTarget::BuildDir(outside.path()))
                .expect_err("outside project")
                .0,
            2
        );
        std::os::unix::fs::symlink(outside.path(), build.join("loop")).expect("link");
        assert!(crate::universal_web::collect_static_source_files(&project, "output").is_empty());
    }

    #[test]
    fn the_summary_groups_unverified_cells_by_reason() {
        let cell = |status: &str, reason: Option<&str>| json!({"status": status, "reason": reason, "image": "x.png"});
        let report = json!({
            "browser": "test-browser",
            "coverage": {"planned": 5, "captured": 5, "verified": 1, "capturedRenderable": 5},
            "timings": {"wallMs": 12_300, "slowestPhase": "settle", "capturedCells": 5,
                        "totals": {"settleMs": 9_000}},
            "cells": [
                cell("verified", None),
                cell("unverified", Some("not-ready: h1 + unsettled: li#3 added")),
                cell("unverified", Some("not-ready: h1")),
                cell("unverified", Some("redirected: /a → /b")),
                cell("unverified", Some("api-error: 401 /api/me")),
            ],
        });
        assert_eq!(
            summary_line(&report).expect("line"),
            "dui map: 5 planned, 5 captured, 1/5 verified captured renderable in 12.3 s; slowest \
             phase settle (9.0 s over 5 captures); unverified after capture: 2 not-ready, 1 api-error, \
             1 redirected"
        );
        // A map without capture plans its cells and started no browser.
        let planned = json!({
            "browser": null,
            "coverage": {"planned": 2, "captured": 0, "verified": 0, "capturedRenderable": 0},
            "timings": {"wallMs": 1_000},
            "cells": [
                {"path": "/", "status": "unverified", "reason": "not-rendered"},
                {"path": "/", "status": "unverified", "reason": "not-rendered"},
            ],
        });
        assert_eq!(
            summary_line(&planned).expect("line"),
            "dui map: 1 screen, 2 planned without a browser, 0 captured, no captured renderable cells \
             in 1.0 s; capture them with --capture"
        );
        let android_planned = json!({
            "surface": dui_core::surface::SURFACE_ANDROID_MOBILE,
            "browser": null,
            "coverage": {"planned": 2, "captured": 0, "verified": 0, "capturedRenderable": 0},
            "timings": {"wallMs": 1_000},
            "cells": [
                {"path": "/settings", "status": "unverified", "reason": "not-rendered"},
                {"path": "/settings", "status": "unverified", "reason": "not-rendered"},
            ],
        });
        assert_eq!(
            summary_line(&android_planned).expect("line"),
            "dui map: 1 screen, 2 planned without an emulator, 0 captured, no captured renderable cells \
             in 1.0 s; capture them with --capture"
        );
    }

    #[test]
    fn a_package_manifest_alone_does_not_select_a_host_for_html_inputs() {
        let dir = tempfile::tempdir().expect("project");
        let root = dir.path();
        fs::write(
            root.join("index.html"),
            "<!doctype html><title>Page</title>",
        )
        .expect("entry");
        fs::write(
            root.join("dui.json"),
            r#"{"sourceInputs":{"states":{"default":{}}}}"#,
        )
        .expect("inputs");
        for (package, plain) in [
            (json!({}), true),
            (json!({"name":"orders","type":"module"}), true),
            (json!({"devDependencies":{"vite":"8"}}), false),
            (json!({"dependencies":{"next":"16"}}), false),
            (json!({"dependencies":{"vue":"3"}}), false),
            (json!({"dependencies":{"@sveltejs/kit":"2"}}), false),
            (json!({"dependencies":{"@angular/router":"22"}}), false),
        ] {
            fs::write(root.join("package.json"), package.to_string()).expect("package");
            assert_eq!(
                plain_html_with_inputs(root).expect("discovery"),
                plain,
                "{package}"
            );
        }
        fs::write(root.join("package.json"), "{}").expect("bare package");
        fs::write(root.join("vite.config.ts"), "export default {}").expect("Vite config");
        assert!(!plain_html_with_inputs(root).expect("configured host"));
    }

    #[test]
    fn detects_nextjs_and_static_projects_without_requiring_vite() {
        let next_dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            next_dir.path().join("package.json"),
            r#"{"name":"demo-next","dependencies":{"next":"16.4.6","react":"19.3.1"}}"#,
        )
        .expect("write package.json");
        let next_manifest = crate::surface::detect_map_surface(next_dir.path())
            .expect("detect next")
            .expect("detected next");
        assert_eq!(next_manifest["host"], "next");
        assert_eq!(next_manifest["routeSelector"], "a[href]");

        let static_dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            static_dir.path().join("index.html"),
            "<!doctype html><h1>Hello</h1>",
        )
        .expect("write index.html");
        let static_manifest = crate::surface::detect_map_surface(static_dir.path())
            .expect("detect static")
            .expect("detected static");
        assert_eq!(static_manifest["host"], "static");

        let vite_dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            vite_dir.path().join("package.json"),
            r#"{"name":"demo-vite","devDependencies":{"vite":"8.0.0"}}"#,
        )
        .expect("write package.json");
        assert!(
            crate::surface::detect_map_surface(vite_dir.path())
                .expect("detect vite")
                .is_none()
        );
    }

    #[test]
    fn non_vite_unproven_tsx_project_gives_entry_diagnostic_before_requiring_vite() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            dir.path().join("package.json"),
            r#"{"name":"browserify-no-bootstrap","devDependencies":{"browserify":"16.2.3"}}"#,
        )
        .expect("write package.json");
        fs::create_dir_all(dir.path().join("js")).expect("mkdir js");
        fs::write(
            dir.path().join("js/footer.tsx"),
            "export function Footer(){return <footer/>;}",
        )
        .expect("write footer");
        fs::write(
            dir.path().join("js/item.tsx"),
            "export function Item(){return <li/>;}",
        )
        .expect("write item");

        let (code, body) = capture(dir.path(), false).expect_err("should require --entry");
        assert_eq!(code, 2);
        assert_eq!(body["candidates"], json!(["js/footer.tsx", "js/item.tsx"]));
        let reason = body["reason"].as_str().expect("reason");
        assert!(reason.contains("--entry"));
        assert!(!reason.to_ascii_lowercase().contains("vite"));
    }

    #[test]
    fn nextjs_project_is_not_intercepted_by_tsx_entry_discovery() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(
            dir.path().join("package.json"),
            r#"{"name":"next-demo","dependencies":{"next":"16.4.6","react":"19.3.1"}}"#,
        )
        .expect("write package.json");
        fs::create_dir_all(dir.path().join("src")).expect("mkdir src");
        fs::write(
            dir.path().join("src/A.tsx"),
            "export function A(){return <main/>;}",
        )
        .expect("write A");
        fs::write(
            dir.path().join("src/B.tsx"),
            "export function B(){return <main/>;}",
        )
        .expect("write B");
        assert!(crate::surface::is_next_project(dir.path()));
        let detected = crate::surface::detect_map_surface(dir.path())
            .expect("detect next")
            .expect("next manifest");
        assert_eq!(detected["host"], "next");
    }

    #[test]
    fn resolve_profile_paths_normalizes_relative_mock_and_auth_paths_including_scenarios() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().canonicalize().expect("project");
        let abs_preload = project.join("already-abs.mjs");
        let mut profile = json!({
            "storageState": "auth/state.json",
            "mockPreload": abs_preload,
            "localesDir": "locales",
            "rulePacks": ["rules/custom.json"],
            "scenarios": [
                {
                    "path": "/alt",
                    "storageState": "auth/alt.json",
                    "mockPreload": "mocks/alt.mjs"
                }
            ]
        });
        resolve_profile_paths(&project, &mut profile);
        assert_eq!(
            profile["storageState"],
            json!(project.join("auth/state.json"))
        );
        assert_eq!(profile["mockPreload"], json!(abs_preload));
        assert_eq!(profile["localesDir"], json!(project.join("locales")));
        assert_eq!(
            profile["rulePacks"],
            json!([project.join("rules/custom.json")])
        );
        assert_eq!(
            profile["scenarios"][0]["storageState"],
            json!(project.join("auth/alt.json"))
        );
        assert_eq!(
            profile["scenarios"][0]["mockPreload"],
            json!(project.join("mocks/alt.mjs"))
        );

        let mut minimal = json!({"host": "next", "widths": [375, 1280]});
        resolve_profile_paths(&project, &mut minimal);
        assert!(minimal.get("scenarios").is_none());
        assert!(minimal.get("rulePacks").is_none());
    }

    #[test]
    fn summary_line_appends_mock_diagnostics_codes_when_present() {
        let report = json!({
            "browser": "test-browser",
            "coverage": {"planned": 1, "captured": 1, "verified": 0, "capturedRenderable": 1},
            "timings": {"wallMs": 1_500, "slowestPhase": "settle", "capturedCells": 1, "totals": {"settleMs": 1_200}},
            "mockDiagnostics": [
                {"code": "compiler-mocks-unavailable", "message": "unavailable"},
                {"code": "unreusable-mock-preload", "message": "preload"}
            ],
            "cells": [
                {"status": "unverified", "reason": "not-ready: main", "image": "a.png"}
            ],
        });
        let line = summary_line(&report).expect("summary line");
        assert!(
            line.ends_with(
                "; mock diagnostics: compiler-mocks-unavailable, unreusable-mock-preload"
            ),
            "unexpected summary line: {line}"
        );
    }
}
