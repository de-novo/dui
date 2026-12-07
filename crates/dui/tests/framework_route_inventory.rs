use dui_core::source_model as m;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/route-inventory")
        .join(name)
}

fn map_project(project: &Path, home: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_dui"))
        .args(["map", project.to_str().expect("utf8 path")])
        .env("HOME", home)
        .env("DUI_CHROMIUM", home.join("no-browser"))
        .output()
        .expect("run dui map")
}

fn successful_model(project: &Path) -> (Value, m::SourceModel, Value) {
    let temp = tempfile::tempdir().expect("temp home");
    let output = map_project(project, temp.path());
    assert!(
        output.status.success(),
        "dui map failed: status={:?}\nstderr={}\nstdout={}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout),
    );
    let report: Value = serde_json::from_slice(&output.stdout).expect("map report json");
    assert_eq!(report["browser"], Value::Null);
    assert_eq!(report["sourceModel"], "source-model.json");
    let artifact_dir = PathBuf::from(report["output"].as_str().expect("output directory"));
    let model_bytes = fs::read(artifact_dir.join("source-model.json")).expect("source-model.json");
    let model: m::SourceModel = serde_json::from_slice(&model_bytes).expect("parse source model");
    m::validate(&model).expect("extracted source model validates");
    let graph: Value =
        serde_json::from_slice(&fs::read(artifact_dir.join("graph.json")).expect("graph.json"))
            .expect("graph json");
    (report, model, graph)
}

#[test]
fn generated_filesystem_route_manifest_maps_routes_groups_templates_and_layouts() {
    let (_report, model, graph) = successful_model(&fixture_dir("sveltekit"));
    assert_eq!(model.screens.len(), 3);
    assert!(model.diagnostics.is_empty());
    assert!(
        model
            .files
            .iter()
            .all(|file| file.language == m::Language::Svelte)
    );

    let home = model
        .screens
        .iter()
        .find(|screen| screen.route.as_deref() == Some("/"))
        .expect("home screen");
    assert_eq!(home.component, "src/routes/(app)/+page.svelte#+page");
    assert_eq!(
        home.layout_chain,
        [
            "src/routes/+layout.svelte#+layout",
            "src/routes/(app)/+layout.svelte#+layout",
        ]
    );
    let detail = model
        .screens
        .iter()
        .find(|screen| screen.route_template.as_deref() == Some("/users/[id]"))
        .expect("dynamic user screen");
    assert_eq!(detail.route, None);
    assert_eq!(
        detail.component,
        "src/routes/(app)/users/[id]/+page.svelte#+page"
    );
    assert!(
        model
            .components
            .iter()
            .all(|component| !component.id.starts_with("unresolved-route:")),
        "fixture routes resolve to provable component files"
    );
    assert_eq!(graph["nodes"].as_array().expect("graph nodes").len(), 3);
    assert!(
        graph["nodes"]
            .as_array()
            .expect("graph nodes")
            .iter()
            .any(|node| {
                node["routeTemplate"] == "/users/[id]" && node["label"] == "/users/[id]"
            }),
        "dynamic graph node keeps its route template: {graph}"
    );
}

#[test]
fn executable_lazy_route_configuration_maps_components_templates_and_diagnostics() {
    let (_report, model, graph) = successful_model(&fixture_dir("angular"));
    assert_eq!(model.screens.len(), 3);
    assert!(
        model
            .components
            .iter()
            .all(|component| !component.id.starts_with("unresolved-route:")),
        "fixture lazy routes resolve to provable component files"
    );

    let dashboard = model
        .screens
        .iter()
        .find(|screen| screen.route.as_deref() == Some("/dashboard"))
        .expect("dashboard screen");
    assert_eq!(
        dashboard.component,
        "src/app/dashboard.component.ts#DashboardComponent"
    );
    assert_eq!(
        dashboard.layout_chain,
        ["src/app/layout/app-shell.component.ts#AppShellComponent"]
    );
    let detail = model
        .screens
        .iter()
        .find(|screen| screen.route_template.as_deref() == Some("/library/:id"))
        .expect("parameterized detail screen");
    assert_eq!(detail.route, None);
    assert_eq!(
        detail.component,
        "src/app/library/detail.component.ts#DetailComponent"
    );

    let mut redirects: Vec<_> = model
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "redirect-route")
        .map(|diagnostic| diagnostic.message.as_str())
        .collect();
    redirects.sort_unstable();
    assert_eq!(
        redirects,
        [
            "/ redirects to /dashboard",
            "/legacy redirects to /dashboard",
            "/library redirects to /library/list",
        ]
    );
    assert!(
        model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "unsupported-route" && diagnostic.message.contains("/**")
        }),
        "wildcard route remains an explicit diagnostic: {:?}",
        model.diagnostics
    );
    assert_eq!(graph["nodes"].as_array().expect("graph nodes").len(), 3);
}

fn failure_reason(project: &Path) -> String {
    let temp = tempfile::tempdir().expect("temp home");
    let output = map_project(project, temp.path());
    assert!(
        !output.status.success(),
        "dui map unexpectedly succeeded: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let body: Value = serde_json::from_slice(&output.stdout).expect("error report json");
    assert_eq!(body["status"], "error");
    body["reason"].as_str().expect("error reason").to_owned()
}

#[test]
fn missing_generated_route_manifest_fails_explicitly() {
    let temp = tempfile::tempdir().expect("temp project");
    fs::write(
        temp.path().join("package.json"),
        r#"{"private":true,"devDependencies":{"@sveltejs/kit":"0.0.0"}}"#,
    )
    .expect("package.json");
    let reason = failure_reason(temp.path());
    assert!(
        reason.contains("framework route inventory requires a completed project build"),
        "unexpected failure reason: {reason}"
    );
}

#[test]
fn missing_route_configuration_fails_explicitly() {
    let temp = tempfile::tempdir().expect("temp project");
    fs::write(
        temp.path().join("package.json"),
        r#"{"private":true,"dependencies":{"@angular/router":"0.0.0"}}"#,
    )
    .expect("package.json");
    let reason = failure_reason(temp.path());
    assert!(
        reason.contains("no route configuration entry was found"),
        "unexpected failure reason: {reason}"
    );
}
