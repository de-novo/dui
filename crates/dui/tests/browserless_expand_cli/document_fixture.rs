//! Fixture apps whose screen is a document.

use serde_json::Value;
use std::{fs, path::Path, process::Command};

pub(crate) fn write_document_app_fixture(
    root: &Path,
    source_html: &str,
    built_html: &str,
    module_script: &str,
    extra_source_pages: &[(&str, &str)],
) {
    let project = root.join("doc-app");
    fs::create_dir_all(project.join("dist/assets")).expect("dist assets");
    fs::write(project.join("index.html"), source_html).expect("source index.html");
    for (name, contents) in extra_source_pages {
        fs::write(project.join(name), contents).expect("extra source html");
    }
    fs::write(project.join("dist/index.html"), built_html).expect("built index.html");
    fs::write(project.join("dist/assets/index.js"), module_script).expect("built module");

    let model = dui_lang_html::extract(&project, Path::new("index.html")).expect("html model");
    let model_dir = root.join("doc-model");
    fs::create_dir_all(&model_dir).expect("model dir");
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec(&model).expect("model json"),
    )
    .expect("source model");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("snapshot");
}

pub(crate) fn run_document_app_expand_viewport(
    root: &Path,
    component: &str,
    width: f64,
    out: &Path,
    extra: &[&str],
) -> (Value, String) {
    run_document_app_expand_size(root, component, width, 920.0, out, extra)
}

pub(crate) fn run_document_app_expand_size(
    root: &Path,
    component: &str,
    width: f64,
    height: f64,
    out: &Path,
    extra: &[&str],
) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(root.join("doc-model/source-model.json"))
        .arg("--component")
        .arg(component)
        .arg("--width")
        .arg(width.to_string())
        .arg("--height")
        .arg(height.to_string())
        .arg("--out")
        .arg(out)
        .arg("--execute")
        .arg("--execute-root")
        .arg(root.join("doc-app/dist"))
        .args(extra);
    let output = command.output().expect("dui expand runs");
    (
        serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
            serde_json::json!({
                "status":"not-json",
                "stderr":String::from_utf8_lossy(&output.stderr)
            })
        }),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

pub(crate) fn run_document_app_expand(
    root: &Path,
    component: &str,
    out: &Path,
    extra: &[&str],
) -> (Value, String) {
    run_document_app_expand_viewport(root, component, 1440.0, out, extra)
}

pub(crate) fn run_document_app_static_expand_viewport(
    root: &Path,
    component: &str,
    width: f64,
    out: &Path,
    extra: &[&str],
) -> (Value, String) {
    run_document_app_static_expand_size(root, component, Some(width), Some(920.0), out, extra)
}

pub(crate) fn run_document_app_static_expand_size(
    root: &Path,
    component: &str,
    width: Option<f64>,
    height: Option<f64>,
    out: &Path,
    extra: &[&str],
) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(root.join("doc-model/source-model.json"))
        .arg("--component")
        .arg(component);
    if let Some(width) = width {
        command.arg("--width").arg(width.to_string());
    }
    if let Some(height) = height {
        command.arg("--height").arg(height.to_string());
    }
    command.arg("--out").arg(out).args(extra);
    let output = command.output().expect("dui expand runs");
    (
        serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
            serde_json::json!({
                "status":"not-json",
                "stderr":String::from_utf8_lossy(&output.stderr)
            })
        }),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}
