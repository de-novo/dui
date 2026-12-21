use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn write(root: &Path, name: &str, contents: &str) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().expect("parent")).expect("directory");
    fs::write(path, contents).expect("source");
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn run_map(project: &Path, entry: &str) -> (Value, Value) {
    let home = tempfile::tempdir().expect("home tempdir");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .current_dir(project)
        .args(["map", ".", "--entry", entry, "--no-execute"])
        .env("HOME", home.path())
        .env("DUI_CHROMIUM", home.path().join("no-browser"))
        .output()
        .expect("run dui map");
    assert!(
        output.status.success(),
        "dui map failed: {}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("map report json");
    let archive = PathBuf::from(report["output"].as_str().expect("archive directory"));
    let model: Value = serde_json::from_slice(
        &fs::read(archive.join("source-model.json")).expect("source-model.json"),
    )
    .expect("source model json");
    (report, model)
}

#[test]
fn dui_map_typed_api_entry_discovers_mounted_shelf_screen() {
    let fixture = workspace_root().join("fixtures/typed-api");
    let (report, model) = run_map(&fixture, "main.tsx");
    assert_eq!(report["screenDiscovery"]["declared"], 1);
    let screens = model["screens"].as_array().expect("screens array");
    assert_eq!(screens.len(), 1, "screens: {screens:?}");
    assert_eq!(screens[0]["name"], "Shelf");
    assert_eq!(screens[0]["component"], "main.tsx#Shelf");
}

#[test]
fn dui_map_vite_style_bootstrap_discovers_imported_app_and_rejects_dynamic_mount() {
    let vite = tempfile::tempdir().expect("vite tempdir");
    write(
        vite.path(),
        "index.html",
        r#"<!doctype html><html><body><div id="root"></div><script type="module" src="/src/main.tsx"></script></body></html>"#,
    );
    write(
        vite.path(),
        "src/App.tsx",
        "export default function App() { return <main><h1>Vite</h1></main>; }",
    );
    write(
        vite.path(),
        "src/main.tsx",
        r#"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App.tsx";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
"#,
    );
    let (vite_report, vite_model) = run_map(vite.path(), "src/main.tsx");
    assert_eq!(vite_report["screenDiscovery"]["declared"], 1);
    let vite_screens = vite_model["screens"].as_array().expect("vite screens");
    assert_eq!(vite_screens.len(), 1, "screens: {vite_screens:?}");
    assert_eq!(vite_screens[0]["name"], "App");
    assert_eq!(vite_screens[0]["component"], "src/App.tsx#App");

    let dynamic = tempfile::tempdir().expect("dynamic tempdir");
    write(
        dynamic.path(),
        "src/App.tsx",
        "export default function App() { return <main><h1>Dynamic</h1></main>; }",
    );
    write(
        dynamic.path(),
        "src/main.tsx",
        r#"import { createRoot } from "react-dom/client";
declare function pickRoot(): JSX.Element;
createRoot(document.getElementById("root")!).render(pickRoot());
"#,
    );
    let (dyn_report, dyn_model) = run_map(dynamic.path(), "src/main.tsx");
    assert_eq!(dyn_report["screenDiscovery"]["declared"], 0);
    let dyn_screens = dyn_model
        .get("screens")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert!(dyn_screens.is_empty(), "screens: {dyn_screens:?}");
    let diagnostics = dyn_model["diagnostics"]
        .as_array()
        .expect("dynamic diagnostics");
    assert!(
        diagnostics
            .iter()
            .any(|d| d["code"] == "unresolved-bootstrap-mount"),
        "diagnostics: {diagnostics:?}"
    );
}

#[test]
fn early_exits_and_opaque_wrappers_do_not_promote_app() {
    for (mount, expected) in [
        (
            "function boot(){return;createRoot(el).render(<App/>);} boot();",
            None,
        ),
        (
            "function boot(){if(!enabled)return;createRoot(el).render(<App/>);} boot();",
            None,
        ),
        (
            "createRoot(el).render(<Shell><App/></Shell>);",
            Some("Shell"),
        ),
        (
            "createRoot(el).render(React.createElement(Shell,null,React.createElement(App)));",
            Some("Shell"),
        ),
    ] {
        let root = tempfile::tempdir().expect("project");
        write(
            root.path(),
            "App.tsx",
            "export default function App(){return <main>App</main>}",
        );
        write(
            root.path(),
            "Shell.tsx",
            "export default function Shell(){return <main>Shell only</main>}",
        );
        write(
            root.path(),
            "main.tsx",
            &format!(
                r#"import React from "react";
import {{createRoot}} from "react-dom/client";
import App from "./App";
import Shell from "./Shell";
const el=document.getElementById('root')!;
{mount}"#
            ),
        );
        let (report, model) = run_map(root.path(), "main.tsx");
        assert_eq!(
            report["screenDiscovery"]["declared"],
            usize::from(expected.is_some()),
            "{mount}"
        );
        assert_eq!(model["screens"][0]["name"].as_str(), expected, "{mount}");
        if expected.is_none() {
            assert!(
                model["diagnostics"]
                    .as_array()
                    .expect("diagnostics")
                    .iter()
                    .any(|d| d["code"] == "unresolved-bootstrap-mount")
            );
        }
    }
}

#[test]
fn bootstrap_exits_guard_only_mounts_reached_through_later_calls() {
    for (body, expected) in [
        ("return; mount();", 0),
        ("if (!enabled) return; mount();", 0),
        ("mount(); function mount() {}", 0),
        ("function mount() {} mount();", 0),
        ("if (!enabled) throw new Error(); mount();", 0),
        ("function unrelated() { throw new Error(); } mount();", 1),
        ("mount();", 1),
        ("function unrelated() { return; } mount();", 1),
        ("mount(); if (!enabled) return; unrelated();", 1),
    ] {
        let root = tempfile::tempdir().expect("project");
        write(
            root.path(),
            "main.tsx",
            &format!(
                r#"import {{createRoot}} from 'react-dom/client';
function App() {{ return <main>Hello</main> }}
function mount() {{ createRoot(document.getElementById('root')!).render(<App/>) }}
function unrelated() {{ return; }}
function boot() {{ {body} }}
boot();"#
            ),
        );
        let (report, model) = run_map(root.path(), "main.tsx");
        assert_eq!(report["screenDiscovery"]["declared"], expected, "{body}");
        if expected == 0 {
            assert!(
                model["screens"].as_array().is_none_or(Vec::is_empty),
                "{body}"
            );
            assert!(
                model["diagnostics"]
                    .as_array()
                    .expect("diagnostics")
                    .iter()
                    .any(|d| d["code"] == "unresolved-bootstrap-mount"),
                "{body}"
            );
        } else {
            assert_eq!(model["screens"][0]["component"], "main.tsx#App", "{body}");
        }
    }
}
