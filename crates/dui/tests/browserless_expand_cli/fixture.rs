//! Fixture projects of the tests and the runs of `dui expand` over them.

use crate::expanded::report_json;
use serde_json::Value;
use std::{fs, path::Path, process::Command};

pub(crate) fn write_fixture(root: &Path, script: &str) {
    let project = root.join("project");
    fs::create_dir_all(project.join("dist/assets")).expect("project assets");
    fs::write(project.join("dist/assets/index.js"), script).expect("client module");
    fs::write(
        project.join("dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("client shell");
    fs::write(project.join("image.png"), base64_png()).expect("image");
    let model_dir = root.join("model");
    fs::create_dir_all(&model_dir).expect("model dir");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../dui-expand/tests/fixtures/obora-shaped-model.json");
    fs::copy(fixture, model_dir.join("source-model.json")).expect("source model");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("snapshot");
    fs::write(
        root.join("inputs.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {
                "slots": {},
                "expressions": {},
                "environment": {"language":"en-US","resources":{},"scrollbar":{"type":"overlay"}},
                "execution": {"url":"/demo"}
            }}
        }))
        .expect("inputs json"),
    )
    .expect("inputs");
}

pub(crate) fn set_fixture_scrollbar_environment(root: &Path, scrollbar: Value) {
    let path = root.join("inputs.json");
    let mut inputs: Value =
        serde_json::from_slice(&fs::read(&path).expect("inputs")).expect("json");
    inputs["states"]["default"]["environment"]["scrollbar"] = scrollbar;
    fs::write(&path, serde_json::to_vec(&inputs).expect("inputs json")).expect("inputs");
}

/// Document-app fixtures run without `--inputs` unless the test writes one. The
/// virtualization measurements need proven client geometry, so they pin the same
/// canonical overlay scrollbars the component fixtures use.
pub(crate) fn write_document_inputs_with_overlay_scrollbars(root: &Path) -> std::path::PathBuf {
    let path = root.join("doc-inputs.json");
    fs::write(
        &path,
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {
                "slots": {},
                "expressions": {},
                "environment": {"scrollbar": {"type": "overlay"}}
            }}
        }))
        .expect("inputs json"),
    )
    .expect("inputs");
    path
}

pub(crate) fn clear_fixture_scrollbar_environment(root: &Path) {
    let path = root.join("inputs.json");
    let mut inputs: Value =
        serde_json::from_slice(&fs::read(&path).expect("inputs")).expect("json");
    inputs["states"]["default"]["environment"]
        .as_object_mut()
        .expect("environment")
        .remove("scrollbar");
    fs::write(&path, serde_json::to_vec(&inputs).expect("inputs json")).expect("inputs");
}

pub(crate) fn write_static_fixture(root: &Path, script: &str, script_tag: &str) {
    write_static_heading_fixture(root, script, script_tag, "<h1>Example page</h1>");
}

pub(crate) fn write_static_heading_fixture(
    root: &Path,
    script: &str,
    script_tag: &str,
    headings: &str,
) {
    write_static_heading_fixture_with_head(root, script, script_tag, headings, "");
}

pub(crate) fn write_static_heading_fixture_with_head(
    root: &Path,
    script: &str,
    script_tag: &str,
    headings: &str,
    head_extra: &str,
) {
    let project = root.join("static-project");
    fs::create_dir_all(&project).expect("static project");
    fs::write(project.join("site.js"), script).expect("document script");
    fs::write(
        project.join("index.html"),
        format!(
            r#"<!doctype html><html lang="en"><head><title>Static fixture</title>{head_extra}</head><body><main><a href="./examples.html">Examples</a><button id="tab" aria-selected="false" style="margin-top: 10px">Static</button></main>{script_tag}</body></html>"#
        ),
    )
    .expect("static document");
    fs::write(
        project.join("examples.html"),
        format!(
            r#"<!doctype html><html lang="en"><head><title>Examples fixture</title>{head_extra}</head><body><main>{headings}<button id="tab" aria-selected="false" style="margin-top: 10px">Static</button></main>{script_tag}</body></html>"#
        ),
    )
    .expect("examples document");
    let model = dui_lang_html::extract(&project, Path::new("index.html")).expect("html model");
    let model_dir = root.join("static-model");
    fs::create_dir_all(&model_dir).expect("static model dir");
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec(&model).expect("model json"),
    )
    .expect("static source model");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("static snapshot");
    fs::write(
        root.join("static-inputs.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {"slots": {}, "expressions": {}}}
        }))
        .expect("inputs json"),
    )
    .expect("static inputs");
}

pub(crate) fn write_html_entry_execution_fixture(root: &Path, script: &str) {
    let project = root.join("html-entry-project");
    fs::create_dir_all(project.join("dist/assets")).expect("built assets");
    fs::create_dir_all(project.join("src")).expect("source entry directory");
    fs::write(project.join("src/main.js"), "// source entry\n").expect("source entry");
    fs::write(
        project.join("index.html"),
        r#"<!doctype html><html lang="en"><head><title>Source document</title><script type="module" src="/src/main.js"></script></head><body><div id="root"></div></body></html>"#,
    )
    .expect("source document");
    fs::write(
        project.join("dist/index.html"),
        r#"<!doctype html><html lang="en"><head><title>Built document</title><link rel="stylesheet" href="/assets/app.css"><script type="module" src="/assets/app.js"></script></head><body><div id="root"></div></body></html>"#,
    )
    .expect("built document");
    fs::write(
        project.join("dist/assets/app.css"),
        ".cascade-target { margin-top: 12px; color: rgb(1, 2, 3); }",
    )
    .expect("referenced built stylesheet");
    fs::write(
        project.join("dist/assets/lazy.css"),
        ".cascade-target { margin-top: 99px; color: rgb(9, 9, 9); }",
    )
    .expect("unreferenced lazy stylesheet");
    fs::write(
        project.join("dist/assets/runtime.css"),
        ".cascade-target { margin-top: 18px; }",
    )
    .expect("runtime inserted stylesheet");
    fs::write(project.join("dist/assets/app.js"), script).expect("client module");
    let model = dui_lang_html::extract(&project, Path::new("index.html")).expect("html model");
    let model_dir = root.join("html-entry-model");
    fs::create_dir_all(&model_dir).expect("html entry model dir");
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec(&model).expect("model json"),
    )
    .expect("html entry source model");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("html entry snapshot");
    fs::write(
        root.join("html-entry-inputs.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {"slots": {}, "expressions": {}}}
        }))
        .expect("inputs json"),
    )
    .expect("html entry inputs");
}

pub(crate) fn run_html_entry_expand(root: &Path, out: &Path) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(root.join("html-entry-model/source-model.json"))
        .arg("--component")
        .arg("index.html#document")
        .arg("--inputs")
        .arg(root.join("html-entry-inputs.json"))
        .arg("--width")
        .arg("390")
        .arg("--height")
        .arg("844")
        .arg("--out")
        .arg(out)
        .arg("--execute");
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

pub(crate) fn html_entry_target_script(extra: &str) -> String {
    format!(
        r#"
const mount = document.getElementById('root');
const target = document.createElement('main');
target.id = 'cascade-target';
target.className = 'cascade-target';
target.textContent = 'Executed cascade target';
target.style.paddingTop = '7px';
mount.appendChild(target);
const runtime = document.createElement('link');
runtime.rel = 'stylesheet';
runtime.href = '/assets/runtime.css';
document.head.appendChild(runtime);
{extra}
"#
    )
}

pub(crate) fn run_static_expand_component(
    root: &Path,
    component: &str,
    out: &Path,
    extra: &[&str],
) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(root.join("static-model/source-model.json"))
        .arg("--component")
        .arg(component)
        .arg("--inputs")
        .arg(root.join("static-inputs.json"))
        .arg("--width")
        .arg("390")
        .arg("--height")
        .arg("844")
        .arg("--out")
        .arg(out)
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

pub(crate) fn run_static_expand(root: &Path, out: &Path, extra: &[&str]) -> (Value, String) {
    run_static_expand_component(root, "index.html#document", out, extra)
}

pub(crate) fn base64_png() -> Vec<u8> {
    // 1x1 transparent PNG. The bytes are test fixture data, not executable code.
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\0\0\0\rIDATx\x9cc\xf8\xcfP\x0f\0\x03\x87\x01\x80Z4}k\0\0\0\0IEND\xaeB`\x82";
    PNG.to_vec()
}

pub(crate) fn run_expand_with_size(
    root: &Path,
    out: &Path,
    width: u32,
    height: u32,
    extra: &[&str],
) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(root.join("model/source-model.json"))
        .arg("--component")
        .arg("src/routes/login.tsx#LoginCard")
        .arg("--inputs")
        .arg(root.join("inputs.json"))
        .arg("--width")
        .arg(width.to_string())
        .arg("--height")
        .arg(height.to_string())
        .arg("--out")
        .arg(out)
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

pub(crate) fn run_expand(root: &Path, out: &Path, extra: &[&str]) -> (Value, String) {
    run_expand_with_size(root, out, 390, 844, extra)
}

pub(crate) fn successful_script() -> &'static str {
    r#"
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const strong = document.createElement('strong');
strong.textContent = 'Executed smoke';
main.appendChild(strong);
const img = document.createElement('img');
img.setAttribute('src', '/image.png');
img.setAttribute('alt', 'proof');
main.appendChild(img);
document.body.appendChild(main);
fetch('/api/unanswered').then(() => {});
"#
}

pub(crate) fn run_execute_with_report(root: &Path, out: &Path, report: &Path) -> (Value, String) {
    run_expand(
        root,
        out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
        ],
    )
}

pub(crate) fn execute_probe_fixture(
    css: &str,
    extra_js: &str,
) -> (tempfile::TempDir, Value, Value) {
    execute_probe_element_fixture("blockquote", css, extra_js)
}

pub(crate) fn execute_probe_element_fixture(
    tag: &str,
    css: &str,
    extra_js: &str,
) -> (tempfile::TempDir, Value, Value) {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = format!(
        r#"
const sheet = document.createElement('style');
sheet.textContent = {css};
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const probe = document.createElement({tag});
probe.className = 'probe';
probe.textContent = 'quoted';
{extra_js}
root.appendChild(probe);
document.body.appendChild(root);
void probe.getBoundingClientRect();
"#,
        css = serde_json::json!(css),
        tag = serde_json::json!(tag),
        extra_js = extra_js
    );
    write_fixture(directory.path(), &script);
    let out = directory.path().join("expanded.json");
    let report_path = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report_path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    (directory, response, report_json(&report_path))
}

/// `dui expand --execute --offline` with `DUI_REMOTE_CACHE` pointing at `cache`: remote
/// stylesheets and fonts come only from the seeded cache, never from the network.
pub(crate) fn run_expand_offline(
    root: &Path,
    out: &Path,
    cache: &Path,
    extra: &[&str],
) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .env("DUI_REMOTE_CACHE", cache)
        .arg("--offline")
        .arg("expand")
        .arg(root.join("model/source-model.json"))
        .arg("--component")
        .arg("src/routes/login.tsx#LoginCard")
        .arg("--inputs")
        .arg(root.join("inputs.json"))
        .arg("--width")
        .arg("390")
        .arg("--height")
        .arg("844")
        .arg("--out")
        .arg(out)
        .arg("--execute")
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

pub(crate) fn run_execute_at_time(
    root: &Path,
    out: &Path,
    report: &Path,
    time_ms: &str,
) -> (Value, String) {
    run_expand(
        root,
        out,
        &[
            "--execute",
            "--execute-time-ms",
            time_ms,
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
        ],
    )
}
