use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn write_fixture(root: &Path, script: &str) {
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

fn set_fixture_scrollbar_environment(root: &Path, scrollbar: Value) {
    let path = root.join("inputs.json");
    let mut inputs: Value =
        serde_json::from_slice(&fs::read(&path).expect("inputs")).expect("json");
    inputs["states"]["default"]["environment"]["scrollbar"] = scrollbar;
    fs::write(&path, serde_json::to_vec(&inputs).expect("inputs json")).expect("inputs");
}

/// Document-app fixtures run without `--inputs` unless the test writes one. The
/// virtualization measurements need proven client geometry, so they pin the same
/// canonical overlay scrollbars the component fixtures use.
fn write_document_inputs_with_overlay_scrollbars(root: &Path) -> std::path::PathBuf {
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

fn clear_fixture_scrollbar_environment(root: &Path) {
    let path = root.join("inputs.json");
    let mut inputs: Value =
        serde_json::from_slice(&fs::read(&path).expect("inputs")).expect("json");
    inputs["states"]["default"]["environment"]
        .as_object_mut()
        .expect("environment")
        .remove("scrollbar");
    fs::write(&path, serde_json::to_vec(&inputs).expect("inputs json")).expect("inputs");
}

fn write_static_fixture(root: &Path, script: &str, script_tag: &str) {
    write_static_heading_fixture(root, script, script_tag, "<h1>Example page</h1>");
}

fn write_static_heading_fixture(root: &Path, script: &str, script_tag: &str, headings: &str) {
    write_static_heading_fixture_with_head(root, script, script_tag, headings, "");
}

fn write_static_heading_fixture_with_head(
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

fn write_html_entry_execution_fixture(root: &Path, script: &str) {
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

fn run_html_entry_expand(root: &Path, out: &Path) -> (Value, String) {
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

fn html_entry_target_script(extra: &str) -> String {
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

fn html_entry_target(out: &Path) -> Value {
    let root = expanded_root(out, "index.html#document");
    find_element_by_tag(&root, "main")
        .expect("executed cascade target")
        .clone()
}

fn run_static_expand_component(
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

fn run_static_expand(root: &Path, out: &Path, extra: &[&str]) -> (Value, String) {
    run_static_expand_component(root, "index.html#document", out, extra)
}

fn expanded_text(node: &Value) -> String {
    if node.get("kind").and_then(Value::as_str) == Some("text") {
        return node
            .get("parts")
            .and_then(Value::as_array)
            .map(|parts| {
                parts
                    .iter()
                    .filter_map(|part| part.get("value").and_then(Value::as_str))
                    .collect::<String>()
            })
            .unwrap_or_default();
    }
    node.get("children")
        .and_then(Value::as_array)
        .map(|children| children.iter().map(expanded_text).collect::<String>())
        .unwrap_or_default()
}

fn expanded_element_text<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
    let element_id = node
        .get("props")
        .and_then(|props| props.get("id"))
        .and_then(|expression| expression.get("value"))
        .and_then(Value::as_str);
    if element_id == Some(id) {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| expanded_element_text(child, id))
}

fn expanded_text_by_id(expanded: &str, component: &str, id: &str) -> Option<String> {
    let model: Value = serde_json::from_str(expanded).ok()?;
    let root = model
        .get("components")?
        .as_array()?
        .iter()
        .find(|entry| entry.get("id").and_then(Value::as_str) == Some(component))?
        .get("root")?;
    expanded_element_text(root, id).map(expanded_text)
}

fn base64_png() -> Vec<u8> {
    // 1x1 transparent PNG. The bytes are test fixture data, not executable code.
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0\x1f\x15\xc4\x89\0\0\0\rIDATx\x9cc\xf8\xcfP\x0f\0\x03\x87\x01\x80Z4}k\0\0\0\0IEND\xaeB`\x82";
    PNG.to_vec()
}

fn run_expand_with_size(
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

fn run_expand(root: &Path, out: &Path, extra: &[&str]) -> (Value, String) {
    run_expand_with_size(root, out, 390, 844, extra)
}

#[test]
fn compact_expansion_keeps_the_model_summary_and_explicit_cascade_report() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(root, "");
    let out = root.join("model.json");
    let cascade = root.join("cascade.json");
    let flags = ["--cascade-report", cascade.to_str().expect("path")];
    let (mut full, stderr) = run_expand(root, &out, &flags);
    assert_eq!(full["status"], "ok", "{stderr}");
    assert!(
        full.as_object_mut()
            .expect("summary")
            .remove("report")
            .is_some_and(|r| r.is_object())
    );
    let original_model = fs::read(&out).expect("model");
    let original_cascade = fs::read(&cascade).expect("cascade");
    fs::remove_file(&out).expect("remove model");
    fs::remove_file(&cascade).expect("remove cascade");
    let (compact, stderr) =
        run_expand(root, &out, &[flags[0], flags[1], "--omit-expansion-report"]);
    assert_eq!(compact, full, "{stderr}");
    assert_eq!(fs::read(out).expect("compact model"), original_model);
    assert_eq!(
        fs::read(cascade).expect("explicit cascade"),
        original_cascade
    );
}

#[test]
fn compact_expansion_requires_output_and_preserves_labelled_failure() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(root, "throw new Error('fixture failure');");
    let invalid = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg("expand")
        .arg(root.join("model/source-model.json"))
        .args([
            "--component",
            "src/routes/login.tsx#LoginCard",
            "--omit-expansion-report",
        ])
        .output()
        .expect("expand");
    assert_eq!(invalid.status.code(), Some(2));
    let error: Value = serde_json::from_slice(&invalid.stdout).expect("structured error");
    assert_eq!(error["reason"], "--omit-expansion-report requires --out");
    let details = root.join("execution.json");
    let out = root.join("expanded.json");
    let (compact, stderr) = run_expand(
        root,
        &out,
        &[
            "--execute",
            "--omit-expansion-report",
            "--execution-report",
            details.to_str().expect("path"),
        ],
    );
    assert_eq!(compact["status"], "ok", "{stderr}");
    assert!(compact.get("report").is_none());
    assert_eq!(compact["execution"]["status"], "execution-failed");
    assert_eq!(compact["execution"]["fallback"], "static-labelled");
    assert!(compact["execution"]["reason"].is_string());
    assert!(out.is_file());
    assert!(details.is_file());
}

#[test]
fn verification_only_expansion_skips_only_the_rejected_output() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(root, "throw new Error('rejected');");
    let out = root.join("out.json");
    let details = root.join("details.json");
    let flags = [
        "--execute",
        "--omit-expansion-report",
        "--omit-static-fallback",
        "--execution-report",
        details.to_str().expect("path"),
    ];
    for invalid in [
        vec![flags[2]],
        vec![flags[0], flags[2]],
        vec![flags[1], flags[2]],
        vec![flags[0], flags[1], flags[2], "--cascade-report", "bad.json"],
    ] {
        let (response, _) = run_expand(root, &out, &invalid);
        assert!(
            response["reason"]
                .as_str()
                .is_some_and(|r| r.contains("--omit-static-fallback"))
        );
    }
    fs::write(&out, "previous model").expect("prior output");
    let (rejected, stderr) = run_expand(root, &out, &flags);
    assert_eq!(
        rejected["status"], "execution-failed",
        "{stderr} {rejected}"
    );
    assert_eq!(rejected["execution"]["status"], "execution-failed");
    assert_eq!(rejected["execution"]["fallback"], "omitted");
    assert!(rejected["execution"]["reason"].is_string());
    assert!(rejected["output"].is_null());
    assert_eq!(fs::read(&out).expect("previous"), b"previous model");
    assert!(details.is_file());
    write_fixture(root, successful_script());
    let (accepted, stderr) = run_expand(root, &out, &flags);
    assert_eq!(
        accepted["execution"]["status"], "executed",
        "{stderr} {accepted}"
    );
    assert_eq!(accepted["status"], "ok");
    assert!(read_expanded(&out)["components"].is_array());
}

fn successful_script() -> &'static str {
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

#[test]
fn live_range_reads_preserve_the_document_but_taint_verification() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const panel = document.body.appendChild(document.createElement('main'));
panel.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
panel.id = 'range-target';
panel.textContent = 'Measuring';
const range = document.createRange();
range.selectNodeContents(panel.firstChild);
const rect = range.getClientRects().item(0);
panel.textContent = Number.isNaN(rect.width) ? 'Unresolved' : 'Measured';
"#,
    );
    let out = directory.path().join("out.json");
    let (response, error) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{error} {response}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    assert_eq!(
        expanded_element_text(&model["components"][0]["root"], "range-target")
            .map(expanded_text)
            .as_deref(),
        Some("Unresolved")
    );
}

#[test]
fn script_animations_keep_the_executed_document_and_mark_it_unverified() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const panel = document.body.appendChild(document.createElement('main'));
panel.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
panel.id = 'effect-target';
panel.textContent = 'Starting';
panel.animate([{opacity:0},{opacity:1}],250).finished.then(() => panel.textContent = 'Mounted');
"#,
    );
    let out = directory.path().join("out.json");
    let (response, error) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{error} {response}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "script-animation-unverified"
    );
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    assert_eq!(
        expanded_element_text(&model["components"][0]["root"], "effect-target")
            .map(expanded_text)
            .as_deref(),
        Some("Mounted")
    );
}

#[test]
fn contrast_media_matches_runtime_css_and_geometry_across_cache_changes() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = `
  main { width:40px; height:20px }
  @media (prefers-contrast) { main { height:30px } }
  @media not (prefers-contrast) { main { height:24px } }
  @media not (prefers-contrast:no-preference) { main { height:32px } }
  @media (prefers-contrast:more) { main { width:60px } }
  @media (prefers-contrast:less) { main { width:50px } }
  @media (prefers-contrast:custom) { main { width:70px } }
  @media (forced-colors) { main { height:36px } }
  @media (forced-colors:active) and (prefers-contrast:custom) { main { width:88px } }
  @media not (forced-colors:none) { main { height:38px } }
`;
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.className = 'host';
document.body.appendChild(root);
const matches = ['(prefers-contrast)','(prefers-contrast:no-preference)',
  '( PREFERS-CONTRAST : MORE )','(prefers-contrast:less)','(prefers-contrast:custom)',
  '(prefers-contrast:high)','(prefers-contrast:more) and (prefers-contrast:less)',
  '(forced-colors)','(forced-colors:none)','( FORCED-COLORS : ACTIVE )','not (forced-colors:active)']
  .map(q=>Number(matchMedia(q).matches)).join('');
root.dataset.values = [matches,root.offsetWidth,root.offsetHeight].join(',');
"#,
    );
    let out = directory.path().join("expanded.json");
    for (selected, forced, expected) in [
        (None, None, "01000000101,40,24"),
        (Some("more"), None, "10100000101,60,32"),
        (Some("less"), None, "10010000101,50,32"),
        (Some("custom"), None, "10001000101,70,32"),
        (Some("custom"), Some("active"), "10001001010,88,38"),
        (None, Some("active"), "01000001010,40,38"),
        (Some("no-preference"), Some("none"), "01000000101,40,24"),
        (None, None, "01000000101,40,24"),
    ] {
        let mut args = vec!["--execute"];
        let contrast = selected.map(|v| format!("prefers-contrast={v}"));
        let colors = forced.map(|v| format!("forced-colors={v}"));
        for text in [contrast.as_deref(), colors.as_deref()]
            .into_iter()
            .flatten()
        {
            args.extend(["--media-env", text]);
        }
        let (response, stderr) = run_expand(directory.path(), &out, &args);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let host = find_element_by_class(&root, "host").expect("host");
        assert_eq!(
            host["props"]["data-values"]["value"], expected,
            "{selected:?} {}",
            host["style"]
        );
    }
    for (input, expected) in [
        (
            "prefers-contrast=high",
            "prefers-contrast=no-preference|more|less|custom",
        ),
        ("forced-colors=on", "forced-colors=none|active"),
    ] {
        let (response, stderr) =
            run_expand(directory.path(), &out, &["--execute", "--media-env", input]);
        assert_ne!(response["status"], "ok");
        assert!(format!("{response}{stderr}").contains(expected));
    }
}

#[test]
fn executed_color_preference_agrees_with_css_and_live_geometry_across_cache_changes() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = `
  html { color-scheme:dark }
  :root { --size:44px }
  @media (prefers-color-scheme:dark) { :root { --size:72px } }
  main { width:var(--size); height:20px }
  @media not (prefers-color-scheme:dark) { main {height:36px} }
`;
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.className = 'host';
document.body.appendChild(root);
const matches = ['(prefers-color-scheme)','(prefers-color-scheme:light)','( PREFERS-COLOR-SCHEME : DARK )','not (prefers-color-scheme:dark)','(prefers-color-scheme:sepia)','(prefers-color-scheme:light) and (prefers-color-scheme:dark)'].map(q=>Number(matchMedia(q).matches)).join('');
root.dataset.values = [matches,root.offsetWidth,root.offsetHeight].join(',');
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    for (selected, expected) in [
        (None, "110100,44,36"),
        (Some("dark"), "101000,72,20"),
        (Some("light"), "110100,44,36"),
        (None, "110100,44,36"),
    ] {
        let mut args = vec![
            "--execute",
            "--execution-report",
            report.to_str().expect("path"),
        ];
        let option = selected.map(|v| format!("prefers-color-scheme={v}"));
        if let Some(text) = option.as_deref() {
            args.extend(["--media-env", text]);
        }
        let (response, stderr) = run_expand(directory.path(), &out, &args);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let host = find_element_by_class(&root, "host").expect("host");
        let info = report_json(&report);
        assert_eq!(info["preferredColorScheme"], selected.unwrap_or("light"));
        assert_eq!(
            host["props"]["data-values"]["value"], expected,
            "{selected:?} {} {}",
            host["style"], info["measurementReads"]
        );
    }
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--media-env", "prefers-color-scheme=sepia"],
    );
    assert_ne!(response["status"], "ok");
    assert!(format!("{response}{stderr}").contains("prefers-color-scheme=light|dark"));
}

#[test]
fn executed_media_branches_follow_the_selected_viewport_across_cache_changes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const queries = [
  '(prefers-reduced-motion)', '(prefers-reduced-motion: reduce)',
  '( PREFERS-REDUCED-MOTION : no-preference )',
  'not (prefers-reduced-motion: reduce)',
  '(hover)', '(hover: hover)', '(hover:none)',
  '(pointer)', '(pointer:fine)', '(pointer:coarse)', '(pointer:none)',
  '(min-width: 400px) and (pointer:fine), (prefers-reduced-motion:reduce)',
  '(prefers-reduced-motion:reduce) and (prefers-reduced-motion:no-preference)',
  '(max-width: 390px) and (pointer:fine)',
];
main.textContent = queries.map(q => Number(matchMedia(q).matches)).join('');
const panel = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
panel.innerHTML = '<defs><clipPath id="entrance"><rect width="20" height="10"/></clipPath></defs><g clip-path="url(#entrance)"></g>';
const group = panel.querySelector('g');
main.appendChild(panel);
if (!matchMedia('(prefers-reduced-motion: reduce)').matches) {
  requestAnimationFrame(() => group.removeAttribute('clip-path'));
}
const cancelled = requestAnimationFrame(() => group.setAttribute('clip-path', 'url(#cancelled)'));
cancelAnimationFrame(cancelled);
document.body.appendChild(main);
"#,
    );
    let out = directory.path().join("out.json");
    for (media, expected) in [
        (vec![], "00111101100001"),
        (
            vec![
                "prefers-reduced-motion=reduce",
                "pointer=coarse",
                "hover=none",
            ],
            "11000011010100",
        ),
        (
            vec!["pointer=none", "prefers-reduced-motion=no-preference"],
            "00111100001000",
        ),
        (vec![], "00111101100001"),
    ] {
        let mut args = vec!["--execute"];
        for choice in media {
            args.extend(["--media-env", choice]);
        }
        let (response, error) = run_expand(directory.path(), &out, &args);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{error} {response}"
        );
        let model: Value =
            serde_json::from_slice(&fs::read(&out).expect("expanded")).expect("model");
        let tree = &model["components"][0]["root"];
        let serialized = tree.to_string();
        assert_eq!(
            serialized.contains("url(#entrance)"),
            args.contains(&"prefers-reduced-motion=reduce"),
            "{args:?}"
        );
        assert!(!serialized.contains("url(#cancelled)"));
        assert!(
            expanded_text(&model["components"][0]["root"]).contains(expected),
            "{args:?} {}",
            expanded_text(&model["components"][0]["root"])
        );
    }
}

#[test]
fn execute_is_explicit_deterministic_materializes_images_and_leaves_unknown_pending() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), successful_script());
    let static_out = directory.path().join("static.json");
    let (static_response, _) = run_expand(directory.path(), &static_out, &[]);
    assert_eq!(static_response["execution"]["status"], "off");
    let static_bytes = fs::read(&static_out).expect("static output");
    assert!(!String::from_utf8_lossy(&static_bytes).contains("data-dui-provenance"));

    let first = directory.path().join("executed-1.json");
    let report = directory.path().join("execution-report.json");
    let report_arg = format!("--execution-report={}", report.display());
    // This CLI uses separated flag values, not `--flag=value` forms.
    let (first_response, first_stderr) = run_expand(
        directory.path(),
        &first,
        &[
            "--execute",
            "--execution-report",
            report_arg
                .strip_prefix("--execution-report=")
                .expect("report prefix"),
        ],
    );
    assert_eq!(first_response["status"], "ok", "{first_stderr}");
    assert_eq!(first_response["execution"]["status"], "executed");
    let first_bytes = fs::read(&first).expect("first output");
    for index in 2..=4 {
        let repeated = directory.path().join(format!("executed-{index}.json"));
        let (response, stderr) = run_expand(directory.path(), &repeated, &["--execute"]);
        assert_eq!(response["status"], "ok", "{stderr}");
        assert_eq!(
            first_bytes,
            fs::read(&repeated).expect("repeated output"),
            "the same explicit execution input must produce byte-identical expanded output"
        );
    }
    let bytes = fs::read(&first).expect("executed output");
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        text.contains("asset-"),
        "executed image is materialized: {text}"
    );
    assert!(text.contains("data-dui-provenance"));
    let report: Value =
        serde_json::from_slice(&fs::read(report).expect("execution report")).expect("report json");
    assert_eq!(
        report["network"]["pending"].as_array().map(Vec::len),
        Some(2)
    );
    assert_eq!(report["settled"], true);
    assert_eq!(report["completedWithoutFatalError"], true);
}

#[test]
fn html_shell_module_scripts_execute_in_document_order() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), successful_script());
    fs::write(
        directory.path().join("project/dist/assets/last.js"),
        "document.querySelector('#executed-card')?.appendChild(Object.assign(document.createElement('span'), { textContent: 'last external module' }));",
    )
    .expect("last module");
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"></div><script type="module" src="/assets/index.js"></script><script type="module">document.querySelector('#executed-card')?.appendChild(Object.assign(document.createElement('em'), { textContent: 'inline module' }));</script><script type="module" src="/assets/last.js"></script></body></html>"#,
    )
    .expect("multi-module shell");
    let out = directory.path().join("multi-module-executed.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert_eq!(
        expanded_text_by_id(&expanded, "src/routes/login.tsx#LoginCard", "executed-card")
            .as_deref(),
        Some("Executed smokeinline modulelast external module"),
        "{expanded}"
    );
}

#[test]
fn concurrent_graphs_share_transitive_links_and_nested_evaluation_stays_live() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const main=document.body.appendChild(document.createElement('main'));
main.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
Promise.all([
  import('./a.js'),import('./b.js'),import('./common.js'),
  import('./bad.js').then(()=>false,()=>true),import('./nested.js')
]).then(([a,b,c,failed,nested])=>{
  main.textContent = [a.value,b.value,c.read(),failed,nested.value,globalThis.initCount].join('|');
}).catch(err=>{main.textContent='failed '+err.message;});
"#,
    );
    for (file, contents) in [
        (
            "a.js",
            "import {read} from './common.js'; export const value='a'+read();",
        ),
        (
            "b.js",
            "import {read} from './extra.js'; export const value='b'+read();",
        ),
        ("extra.js", "export {read} from './common.js';"),
        (
            "common.js",
            "import {child} from './child.js'; globalThis.initCount=(globalThis.initCount??0)+1; export const suffix='!'; export function read(){return child();}",
        ),
        (
            "child.js",
            "import {suffix} from './common.js'; export function child(){return 'shared'+suffix;}",
        ),
        (
            "bad.js",
            "import {absent} from './common.js'; export const x=absent;",
        ),
        (
            "nested.js",
            "export const value=(await import('./final.js')).value;",
        ),
        ("final.js", "export const value='done';"),
    ] {
        fs::write(root.join("project/dist/assets").join(file), contents).expect("chunk");
    }
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let html = report["html"].as_str().expect("html");
    assert!(
        html.contains("ashared!|bshared!|shared!|true|done|1"),
        "{html}"
    );
}

#[test]
fn detached_svg_factories_transform_points_without_layout_reads() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');
const matrix=svg.createSVGMatrix();
const point=svg.createSVGPoint();
point.x='4'; point.y=5;
matrix.e=3; matrix.f=-2;
const scaled=matrix.multiply(svg.createSVGMatrix().scale(2,3));
const mapped=point.matrixTransform(scaled);
const original=mapped.matrixTransform(scaled.inverse());
const independent=svg.createSVGPoint();
const results=[matrix instanceof DOMMatrix, svg.createSVGMatrix().isIdentity,
 point instanceof DOMPoint, mapped instanceof DOMPointReadOnly, point.x===4,
 independent.x===0, independent.w===1, mapped.x===11, mapped.y===13,
 original.x===4, Math.abs(original.y-5)<1e-9,
 DOMPoint.fromPoint(point).matrixTransform(matrix).x===7,
 matrix.transformPoint({x:4,y:5,w:0}).x===4];
const main=document.body.appendChild(document.createElement('main'));
main.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
main.textContent=results.every(Boolean)?'factories passed':results.join(',');
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let html = report["html"].as_str().expect("html");
    assert!(html.contains("factories passed"), "{html}");
    assert_eq!(report["measurementReads"]["count"], 0);
}

#[test]
fn circular_module_chunks_finish_linking_and_execute() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "// replaced below");
    fs::write(
        directory.path().join("project/dist/assets/index.js"),
        "import { report } from './shared-a.js'; const root = document.createElement('main'); root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard'); root.id = 'executed-card'; root.textContent = report(); document.body.appendChild(root);",
    )
    .expect("circular entry");
    fs::write(
        directory.path().join("project/dist/assets/shared-a.js"),
        "import { readB } from './shared-b.js'; export const a = 'a'; export function report() { return `circular ${readB()}`; }",
    )
    .expect("shared chunk a");
    fs::write(
        directory.path().join("project/dist/assets/shared-b.js"),
        "import { a } from './shared-a.js'; export function readB() { return `linked ${a}`; }",
    )
    .expect("shared chunk b");
    let out = directory.path().join("circular-module-executed.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{}",
        response["execution"]["reason"]
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("circular linked a"), "{expanded}");
}

#[test]
fn missing_client_html_shell_reports_client_only_boundary() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "// no html shell will remain");
    fs::remove_file(directory.path().join("project/dist/index.html")).expect("remove html shell");
    let out = directory.path().join("missing-html.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| {
                reason.contains("no HTML shell was found in the client build output")
                    && reason.contains("execution is client-only")
            }),
        "{}",
        response["execution"]["reason"]
    );
}

#[test]
fn evidenced_static_html_fragment_executes_document_module_scripts() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        "// static document behavior leaves shipped markup unchanged",
    );
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><main data-dui-component="src/routes/login.tsx#LoginCard"><strong>shipped static markup</strong></main><script type="module" src="/assets/index.js"></script><script type="module">document.documentElement.dataset.inlineModule = 'executed';</script></body></html>"#,
    )
    .expect("evidenced static html");
    let model_path = directory.path().join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("model")).expect("model json");
    let root = model["components"][0]["root"].clone();
    model["components"][0]["root"] = serde_json::json!({
        "kind": "fragment",
        "id": "src/routes/login.tsx#LoginCard#root",
        "location": {"file":"dist/index.html","line":1,"column":1,"start":0,"end":1},
        "children": [root]
    });
    fs::write(&model_path, serde_json::to_vec(&model).expect("model json")).expect("write model");
    let out = directory.path().join("evidenced-static-fragment.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let root = &expanded["components"][0]["root"];
    assert_eq!(root["tag"], "main", "{expanded}");
    assert!(
        expanded.to_string().contains("shipped static markup"),
        "{expanded}"
    );
}

#[test]
fn evidenced_static_html_runs_mixed_defer_and_module_scripts_in_document_order() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "window.__order.push('external-module');");
    fs::write(
        directory.path().join("project/dist/assets/defer.js"),
        "window.__order.push('defer-classic');",
    )
    .expect("deferred classic");
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><main data-dui-component="src/routes/login.tsx#LoginCard"><strong>shipped static markup</strong></main><script>window.__order=[];</script><script defer src="/assets/defer.js"></script><script type="module" src="/assets/index.js"></script><script type="module">window.__order.push('inline-module');</script><script type="module">window.addEventListener('pageshow',()=>{document.querySelector('main').dataset.order=window.__order.join(',');});</script></body></html>"#,
    )
    .expect("evidenced static html");
    let model_path = directory.path().join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("model")).expect("model json");
    let root = model["components"][0]["root"].clone();
    model["components"][0]["root"] = serde_json::json!({
        "kind": "fragment",
        "id": "src/routes/login.tsx#LoginCard#root",
        "location": {"file":"dist/index.html","line":1,"column":1,"start":0,"end":1},
        "children": [root]
    });
    fs::write(&model_path, serde_json::to_vec(&model).expect("model json")).expect("write model");
    let out = directory.path().join("evidenced-static-mixed.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let expanded: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    assert!(
        expanded
            .to_string()
            .contains("defer-classic,external-module,inline-module"),
        "{expanded}"
    );
}

#[test]
fn executed_dom_preserves_whitespace_only_text_nodes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.id = 'whitespace-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.appendChild(document.createTextNode('캡처 후 미검증'));
main.appendChild(document.createTextNode(' '));
main.appendChild(document.createTextNode('2'));
document.body.appendChild(main);
"#,
    );
    let out = directory.path().join("executed-whitespace.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert_eq!(
        expanded_text_by_id(
            &expanded,
            "src/routes/login.tsx#LoginCard",
            "whitespace-card"
        )
        .as_deref(),
        Some("캡처 후 미검증 2"),
        "{expanded}"
    );
}

#[test]
fn inner_text_setter_replaces_children_with_spec_line_breaks() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const structure = (host) => [...host.childNodes]
  .map((node) => node.nodeType === 3 ? 'text:' + node.data : node.localName)
  .join('|');
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const plain = document.createElement('div');
plain.id = 'plain-target';
const bold = document.createElement('b');
bold.textContent = 'old content';
plain.appendChild(bold);
main.appendChild(plain);
const breaks = document.createElement('div');
breaks.id = 'break-target';
main.appendChild(breaks);
const plainReport = document.createElement('output');
plainReport.id = 'plain-structure';
const breakReport = document.createElement('output');
breakReport.id = 'break-structure';
main.append(plainReport, breakReport);
document.body.appendChild(main);
plain.innerText = 'replacement text';
breaks.innerText = 'alpha\nbeta\r\ngamma\rdelta';
plainReport.textContent = structure(plain);
breakReport.textContent = structure(breaks);
"#,
    );
    let out = directory.path().join("out.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    let root = &model["components"][0]["root"];
    assert_eq!(
        expanded_element_text(root, "plain-structure")
            .map(expanded_text)
            .as_deref(),
        Some("text:replacement text"),
    );
    assert_eq!(
        expanded_element_text(root, "break-structure")
            .map(expanded_text)
            .as_deref(),
        Some("text:alpha|br|text:beta|br|text:gamma|br|text:delta"),
    );
    // The replaced children are gone from the executed tree itself.
    assert_eq!(
        expanded_element_text(root, "plain-target")
            .map(expanded_text)
            .as_deref(),
        Some("replacement text"),
    );
}

#[test]
fn outer_text_replaces_the_element_and_merges_adjacent_text_nodes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const structure = (host) => [...host.childNodes]
  .map((node) => node.nodeType === 3 ? 'text:' + node.data : node.localName)
  .join('|');
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const host = document.createElement('div');
host.id = 'outer-host';
host.appendChild(document.createTextNode('before'));
const target = document.createElement('span');
target.textContent = 'old';
host.appendChild(target);
host.appendChild(document.createTextNode('after'));
main.appendChild(host);
const report = document.createElement('output');
report.id = 'outer-structure';
main.appendChild(report);
document.body.appendChild(main);
target.outerText = 'mid\nlines';
report.textContent = structure(host) + ':' + !host.contains(target);
"#,
    );
    let out = directory.path().join("out.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    assert_eq!(
        expanded_element_text(&model["components"][0]["root"], "outer-structure")
            .map(expanded_text)
            .as_deref(),
        Some("text:beforemid|br|text:linesafter:true"),
    );
}

#[test]
fn inner_text_getter_answers_proven_cases_and_marks_rendered_reads_unknown() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const visible = document.createElement('div');
visible.textContent = 'visible text';
main.appendChild(visible);
const detachedReport = document.createElement('output');
detachedReport.id = 'detached-result';
main.appendChild(detachedReport);
const visibleReport = document.createElement('output');
visibleReport.id = 'visible-result';
main.appendChild(visibleReport);
document.body.appendChild(main);
const detached = document.createElement('div');
const inner = document.createElement('span');
inner.textContent = 'inside';
detached.appendChild(document.createTextNode('a'));
detached.appendChild(inner);
detachedReport.textContent = detached.innerText;
visibleReport.textContent = visible.innerText;
"#,
    );
    let out = directory.path().join("out.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    // The rendered read is an unresolved layout read, never a textContent stand-in.
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    let root = &model["components"][0]["root"];
    assert_eq!(
        expanded_element_text(root, "detached-result")
            .map(expanded_text)
            .as_deref(),
        Some("ainside"),
    );
    assert_eq!(
        expanded_element_text(root, "visible-result")
            .map(expanded_text)
            .as_deref(),
        Some(""),
    );
}

#[test]
fn inner_text_getter_answers_hidden_elements_once_layout_proves_no_box() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const hidden = document.createElement('div');
hidden.style.display = 'none';
const inner = document.createElement('span');
inner.textContent = 'hidden text';
hidden.appendChild(inner);
main.appendChild(hidden);
const report = document.createElement('output');
report.id = 'hidden-result';
main.appendChild(report);
document.body.appendChild(main);
report.textContent = hidden.innerText;
"#,
    );
    let out = directory.path().join("out.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    // Once feedback proves the element has no box, the answer is exact and untainted.
    assert!(
        response["execution"].get("verification").is_none()
            || response["execution"]["verification"].is_null(),
        "{response}"
    );
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    assert_eq!(
        expanded_element_text(&model["components"][0]["root"], "hidden-result")
            .map(expanded_text)
            .as_deref(),
        Some("hidden text"),
    );
}

#[test]
fn unimplemented_accessor_writes_are_recorded_in_missing_browser_apis() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const span = document.createElement('span');
span.textContent = 'content';
main.appendChild(span);
document.body.appendChild(main);
span.inert = true;
span.innerText = 'implemented';
span.accessKey = 'k';
span.title = 'reflected';
const observer = new IntersectionObserver(() => {}, { root: span, threshold: 0.5 });
observer.observe(span);
const echo = document.createElement('output');
echo.id = 'accessor-echo';
echo.textContent = `inert=${span.inert} root=${observer.root === span} margin=${observer.rootMargin} len=${observer.thresholds.length}`;
main.appendChild(echo);
"#,
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report path"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let info: Value =
        serde_json::from_slice(&fs::read(report).expect("report")).expect("report json");
    let missing: Vec<&str> = info["missingBrowserApis"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        missing.contains(&"HTMLElement.inert"),
        "inert write must be recorded: {missing:?}"
    );
    for forbidden in [
        "HTMLElement.innerText",
        "HTMLElement.accessKey",
        "HTMLElement.title",
    ] {
        assert!(
            !missing.contains(&forbidden),
            "{forbidden} is implemented and must not be recorded: {missing:?}"
        );
    }
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    assert!(
        expanded_text(&model["components"][0]["root"]).contains("implemented"),
        "the implemented innerText setter still applies"
    );
    let echo = expanded_element_text(&model["components"][0]["root"], "accessor-echo")
        .map(expanded_text)
        .expect("accessor echo element");
    assert_eq!(
        echo, "inert=true root=true margin=0px len=1",
        "accessor writes keep their pre-probe expando semantics and runtime implementations are undisturbed"
    );
    for forbidden in [
        "IntersectionObserver.root",
        "IntersectionObserver.rootMargin",
        "IntersectionObserver.thresholds",
    ] {
        assert!(
            !missing.contains(&forbidden),
            "{forbidden} is established by the runtime implementation, not by application code: {missing:?}"
        );
    }
}

#[test]
fn client_shell_that_never_mounts_fails_closed_with_static_fallback() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "// the entry evaluates but never mounts");
    let out = directory.path().join("never-mounted.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("execution-mount-unproven")),
        "{}",
        response["execution"]["reason"]
    );
    let bytes = fs::read(out).expect("fallback output");
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("static expansion used as the labelled fallback"));
    assert!(!text.contains("data-dui-provenance"));
}

#[test]
fn shell_script_mutations_do_not_count_as_client_mount() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "// the entry evaluates but never mounts");
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"></div><script>document.getElementById('root').appendChild(document.createElement('main'));</script><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("shell with pre-entry mutation");
    let out = directory.path().join("shell-mutation.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("execution-mount-unproven")),
        "{}",
        response["execution"]["reason"]
    );
}

#[test]
fn server_rendered_client_shell_executes_when_boot_contract_and_root_marker_are_present() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        "// hydration module evaluates without changing matching markup",
    );
    fs::create_dir_all(directory.path().join("project/dist/demo")).expect("route shell directory");
    fs::write(
        directory.path().join("project/dist/demo/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><main data-dui-component="src/routes/login.tsx#LoginCard"><form><label>Email address</label></form></main></div><script type="application/json" id="boot-data">{"route":"/demo"}</script><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("server-rendered shell");
    let out = directory.path().join("ssr-executed.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let bytes = fs::read(out).expect("executed output");
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("data-dui-provenance"));
    assert!(text.contains("component-marker"), "{text}");
    assert!(text.contains("Email address"), "{text}");
}

#[test]
fn server_rendered_shell_without_boot_data_fails_closed() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "// hydration module evaluates");
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><main data-dui-component="src/routes/login.tsx#LoginCard">server markup</main></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("server-rendered shell without boot data");
    let out = directory.path().join("ssr-no-boot.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("serialized boot-data contract")),
        "{}",
        response["execution"]["reason"]
    );
}

#[test]
fn premount_placeholder_replaced_on_mount_executes_without_boot_data() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.getElementById('root');
root.replaceChildren();
const main = document.createElement('main');
main.id = 'mounted-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const strong = document.createElement('strong');
strong.textContent = 'Mounted after placeholder';
main.appendChild(strong);
root.appendChild(main);
"#,
    );
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><noscript>Enable JavaScript</noscript><div id="root"><div class="placeholder-wrap"><div class="placeholder-inner">Initial placeholder</div></div></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("shell with pre-mount placeholder");
    let out = directory.path().join("placeholder-replaced.json");
    let report_path = directory.path().join("placeholder-replaced-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert_eq!(
        expanded_text_by_id(&expanded, "src/routes/login.tsx#LoginCard", "mounted-card").as_deref(),
        Some("Mounted after placeholder"),
        "{expanded}"
    );
    assert!(!expanded.contains("Initial placeholder"), "{expanded}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["mount"]["shellHasInitialMarkup"], true, "{report}");
    assert_eq!(
        report["mount"]["initialShellMarkupNodeCount"], 1,
        "{report}"
    );
    assert_eq!(
        report["mount"]["removedShellMarkupNodeCount"], 1,
        "{report}"
    );
    assert_eq!(
        report["mount"]["survivingShellMarkupNodeCount"], 0,
        "{report}"
    );
    assert_eq!(
        report["mount"]["initialShellMarkupReplaced"], true,
        "{report}"
    );
    assert_eq!(report["mount"]["shellHasServerMarkup"], false, "{report}");
    assert_eq!(report["mount"]["clientMounted"], true, "{report}");

    let text_directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        text_directory.path(),
        r#"
const root = document.getElementById('root');
const main = document.createElement('main');
main.id = 'mounted-text-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.textContent = 'Replaced text placeholder';
root.replaceChildren(main);
"#,
    );
    fs::write(
        text_directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root">Initial text</div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("shell with text pre-mount placeholder");
    let text_out = text_directory.path().join("text-placeholder-replaced.json");
    let (text_response, text_stderr) = run_expand(text_directory.path(), &text_out, &["--execute"]);
    assert_eq!(
        text_response["status"], "ok",
        "{text_stderr} {text_response}"
    );
    assert_eq!(
        text_response["execution"]["status"], "executed",
        "{text_response}"
    );
    let text_expanded = fs::read_to_string(&text_out).expect("expanded output");
    assert_eq!(
        expanded_text_by_id(
            &text_expanded,
            "src/routes/login.tsx#LoginCard",
            "mounted-text-card"
        )
        .as_deref(),
        Some("Replaced text placeholder"),
        "{text_expanded}"
    );
}

#[test]
fn shell_with_adopted_or_untouched_markup_still_requires_boot_data() {
    let adopted_dir = tempfile::tempdir().expect("tempdir");
    write_fixture(
        adopted_dir.path(),
        r#"
const main = document.querySelector('main');
main.setAttribute('data-hydrated', 'true');
const badge = document.createElement('span');
badge.textContent = 'adopted child';
main.appendChild(badge);
"#,
    );
    fs::write(
        adopted_dir.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><main data-dui-component="src/routes/login.tsx#LoginCard">server markup</main></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("adopted server-rendered shell");
    let adopted_out = adopted_dir.path().join("adopted-no-boot.json");
    let (adopted_response, adopted_stderr) =
        run_expand(adopted_dir.path(), &adopted_out, &["--execute"]);
    assert_eq!(
        adopted_response["status"], "ok",
        "{adopted_stderr} {adopted_response}"
    );
    assert_eq!(
        adopted_response["execution"]["status"], "execution-failed",
        "{adopted_response}"
    );
    assert!(
        adopted_response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("serialized boot-data contract")),
        "{}",
        adopted_response["execution"]["reason"]
    );

    let untouched_dir = tempfile::tempdir().expect("tempdir");
    write_fixture(
        untouched_dir.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.textContent = 'Appended elsewhere';
document.body.appendChild(main);
"#,
    );
    fs::write(
        untouched_dir.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><div class="existing">Untouched shell markup</div></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("untouched shell markup");
    let untouched_out = untouched_dir.path().join("untouched-no-boot.json");
    let (untouched_response, untouched_stderr) =
        run_expand(untouched_dir.path(), &untouched_out, &["--execute"]);
    assert_eq!(
        untouched_response["status"], "ok",
        "{untouched_stderr} {untouched_response}"
    );
    assert_eq!(
        untouched_response["execution"]["status"], "execution-failed",
        "{untouched_response}"
    );
    assert!(
        untouched_response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("serialized boot-data contract")),
        "{}",
        untouched_response["execution"]["reason"]
    );
}

#[test]
fn static_document_classic_scripts_use_the_first_preceding_base_href() {
    for (label, tags, expected) in [
        (
            "first",
            r#"<base target="_self"><template><base href="/ignored/"></template><base href="./assets/"><base href="/later/"><script src="site.js"></script>"#,
            "Bound to assets",
        ),
        (
            "root",
            r#"<base href="./assets/"><script src="/site.js"></script>"#,
            "Bound to root",
        ),
        (
            "late",
            r#"<script src="site.js"></script><base href="./assets/">"#,
            "Bound to root",
        ),
        (
            "empty",
            r#"<base href=""><base href="./assets/"><script src="site.js"></script>"#,
            "Bound to root",
        ),
        (
            "encoded",
            r#"<base href="&#47;assets/"><script src="site.js"></script>"#,
            "Bound to assets",
        ),
        (
            "mounted",
            r#"<base href="/site/v1/assets/"><script src="site.js"></script>"#,
            "Bound to assets",
        ),
    ] {
        let dir = tempfile::tempdir().expect("fixture");
        write_static_fixture(
            dir.path(),
            "document.querySelector('#tab').textContent='Bound to root';",
            tags,
        );
        let project = dir.path().join("static-project");
        fs::create_dir(project.join("assets")).expect("assets");
        fs::write(
            project.join("assets/site.js"),
            "document.querySelector('#tab').textContent='Bound to assets';",
        )
        .expect("script");
        let report = dir.path().join("report.json");
        let out = dir.path().join("out.json");
        let mut args = vec![
            "--execute",
            "--execution-report",
            report.to_str().expect("report"),
        ];
        if label == "mounted" {
            args.extend(["--execute-asset-prefix", "/site/v1/"]);
        }
        let (response, stderr) = run_static_expand(dir.path(), &out, &args);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{label} {stderr} {}",
            response["execution"]["reason"]
        );
        let expanded = fs::read_to_string(&out).expect("expanded");
        assert!(expanded.contains(expected), "{label} {expected}");
        let evidence: Value =
            serde_json::from_slice(&fs::read(report).expect("report")).expect("json");
        let script = evidence["network"]["answered"]
            .as_array()
            .expect("network")
            .iter()
            .find(|row| row["type"] == "script")
            .expect("script answer");
        let path = if label == "mounted" {
            "/site/v1/assets/site.js"
        } else if expected == "Bound to assets" {
            "/assets/site.js"
        } else {
            "/site.js"
        };
        assert_eq!(
            url::Url::parse(script["url"].as_str().expect("url"))
                .expect("resolved")
                .path(),
            path,
            "{label} {script}"
        );
    }
}

#[test]
fn static_document_base_never_licenses_external_or_missing_classic_scripts() {
    for (href, reason) in [
        (
            "https://other.invalid/assets/",
            "outside the document origin",
        ),
        ("./missing/", "absent from the artifact root"),
        ("https://user@dui.local/", "credentialed script URL"),
    ] {
        let dir = tempfile::tempdir().expect("fixture");
        write_static_fixture(
            dir.path(),
            "throw new Error('wrong local copy');",
            &format!(r#"<base href="{href}"><script src="site.js"></script>"#),
        );
        let out = dir.path().join("out.json");
        let (response, stderr) = run_static_expand(dir.path(), &out, &["--execute"]);
        let execution = &response["execution"];
        assert_eq!(
            execution["status"], "execution-failed",
            "{href} {stderr} {execution}"
        );
        assert!(
            execution["reason"]
                .as_str()
                .is_some_and(|s| s.contains(reason)),
            "{href} {execution}"
        );
        assert_eq!(execution["fallback"], "static-labelled");
    }
}

#[test]
fn static_document_base_change_cannot_substitute_another_local_script() {
    let dir = tempfile::tempdir().expect("fixture");
    write_static_fixture(
        dir.path(),
        "document.querySelector('#tab').textContent='Original';",
        r#"<base href="./"><script>document.querySelector('base').href='./other/'</script><script src="site.js"></script>"#,
    );
    let other = dir.path().join("static-project/other");
    fs::create_dir(&other).expect("other directory");
    fs::write(
        other.join("site.js"),
        "document.querySelector('#tab').textContent='Substitution';",
    )
    .expect("decoy");
    let report = dir.path().join("report.json");
    let (result, _) = run_static_expand(
        dir.path(),
        &dir.path().join("out.json"),
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report"),
        ],
    );
    assert_eq!(result["execution"]["status"], "execution-failed");
    let value: Value = serde_json::from_slice(&fs::read(report).expect("report")).expect("json");
    assert_eq!(value["documentScripts"]["executedExternalScriptCount"], 0);
    assert_eq!(
        value["documentScripts"]["failures"][0]["reason"],
        "script-url-changed"
    );
}

#[test]
fn static_document_executes_same_origin_classic_scripts_without_boot_data() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        r#"const tab = document.querySelector('#tab');
tab.setAttribute('aria-selected', 'true');
tab.textContent = 'Executed static document';"#,
        r#"<script src="./site.js"></script>"#,
    );
    let out = directory.path().join("static-executed.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("Executed static document"), "{expanded}");
    assert!(expanded.contains("margin-top: 10px"), "{expanded}");
    assert!(expanded.contains("static-html-document"), "{expanded}");
    assert!(expanded.contains("data-dui-provenance"), "{expanded}");

    let examples_out = directory.path().join("examples-executed.json");
    let (examples_response, examples_stderr) = run_static_expand_component(
        directory.path(),
        "examples.html#document",
        &examples_out,
        &["--execute"],
    );
    assert_eq!(examples_response["status"], "ok", "{examples_stderr}");
    let examples_expanded = fs::read_to_string(&examples_out).expect("examples output");
    assert!(
        examples_expanded.contains("Example page"),
        "{examples_expanded}"
    );
    assert!(
        examples_expanded.contains("static-html-document"),
        "{examples_expanded}"
    );
}

#[test]
fn static_block_image_in_inline_content_lazy_loads_after_measurement_feedback() {
    let directory = tempfile::tempdir().expect("tempdir");
    let project = directory.path().join("lazy-static-project");
    fs::create_dir_all(&project).expect("static project");
    fs::write(project.join("photo.png"), base64_png()).expect("image fixture");
    fs::write(
        project.join("index.html"),
        r#"<!doctype html><html lang="en"><head><title>Lazy static fixture</title></head><body><main><p><img src="/photo.png" width="100" height="50" loading="lazy" style="display:block"></p></main></body></html>"#,
    )
    .expect("static document");
    let model = dui_lang_html::extract(&project, Path::new("index.html")).expect("html model");
    let model_dir = directory.path().join("lazy-static-model");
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
    fs::write(
        directory.path().join("lazy-static-inputs.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {"slots": {}, "expressions": {}}}
        }))
        .expect("inputs json"),
    )
    .expect("inputs");
    let out = directory.path().join("lazy-static-executed.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(model_dir.join("source-model.json"))
        .arg("--component")
        .arg("index.html#document")
        .arg("--inputs")
        .arg(directory.path().join("lazy-static-inputs.json"))
        .arg("--width")
        .arg("390")
        .arg("--height")
        .arg("844")
        .arg("--out")
        .arg(&out)
        .arg("--execute");
    let output = command.output().expect("dui expand runs");
    let response: Value = serde_json::from_slice(&output.stdout).expect("expand json");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "index.html#document");
    let image = find_element_by_tag(&root, "img").expect("expanded lazy image");
    let prop = |name: &str| {
        image
            .get("props")
            .and_then(|props| props.get(name))
            .and_then(|value| value.get("value"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    assert_eq!(prop("data-dui-image-status"), "loaded", "{image}");
    assert_eq!(
        prop("data-dui-lazy-intersection"),
        "intersecting",
        "{image}"
    );
}

#[test]
fn static_shaped_document_with_a_hydration_entry_still_requires_boot_data() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        "// this file is the classic script payload, not the module entry",
        r#"<script type="module" src="./site.js"></script>"#,
    );
    let out = directory.path().join("static-shaped-hydration.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("serialized boot-data contract")),
        "{}",
        response["execution"]["reason"]
    );
}

#[test]
fn static_document_reinsertions_keep_identity_and_clones_never_inherit_it() {
    for (script, expected, moved, connected, detached) in [
        (
            "document.body.append(document.querySelector('#tab'));",
            "executed",
            1,
            0,
            0,
        ),
        (
            "document.querySelector('main').prepend(document.querySelector('#tab'));",
            "executed",
            1,
            0,
            0,
        ),
        (
            "const s=document.createElement('span');s.className='badge';document.querySelector('#tab').append(s);setTimeout(()=>{const b=document.querySelector('#tab');const w=document.createElement('div');w.className='wrap';b.parentElement.insertBefore(w,b);w.append(b);},0);",
            "executed",
            1,
            2,
            0,
        ),
        (
            "const b = document.querySelector('#tab'); b.replaceWith(b.cloneNode(true));",
            "execution-failed",
            0,
            1,
            0,
        ),
        (
            "const b = document.createElement('span');document.body.append(b);b.remove();",
            "executed",
            0,
            0,
            1,
        ),
        (
            "const b = document.querySelector('#tab'); b.remove(); b.append(document.createElement('span')); document.body.append(b);",
            "execution-failed",
            1,
            1,
            0,
        ),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(dir.path(), script, r#"<script src="./site.js"></script>"#);
        let out = dir.path().join("result.json");
        let report = dir.path().join("report.json");
        let (response, stderr) = run_static_expand(
            dir.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], expected,
            "{script} {response} {stderr}"
        );
        let raw: Value = serde_json::from_slice(&fs::read(report).expect("report")).expect("json");
        let counts = &raw["documentScripts"];
        assert_eq!(counts["reinsertedElementCount"], moved, "{script} {counts}");
        assert_eq!(
            counts["connectedGeneratedCount"], connected,
            "{script} {counts}"
        );
        assert_eq!(
            counts["detachedGeneratedCount"], detached,
            "{script} {counts}"
        );
        if expected == "executed" {
            let button = find_element_by_tag(&raw["tree"], "button").expect("button");
            assert_eq!(button["shippedXpath"], "/html[1]/body[1]/main[1]/button[1]");
            let root = expanded_root(&out, "index.html#document");
            let executed = find_element_by_tag(&root, "button").expect("live button");
            assert_eq!(
                executed["props"]["data-dui-execution-xpath"]["value"],
                button["xpath"]
            );
        }
    }
}

#[test]
fn static_document_selector_probes_require_temporary_control_free_ownership() {
    for (name, setup, steps, expected) in [
        ("empty", "", "p.id='probe';p.remove()", true),
        (
            "box",
            "",
            "p.append(document.createElement('div'));p.remove()",
            true,
        ),
        (
            "customized",
            "p=document.createElement('fieldset',{is:'x-widget'});",
            "p.remove()",
            false,
        ),
        (
            "disabled",
            "",
            "p.disabled=true;p.disabled=false;p.remove()",
            false,
        ),
        (
            "removed nested control",
            "const d=document.createElement('div');d.append(document.createElement('input'));p.append(d);",
            "d.firstChild.remove();p.remove()",
            false,
        ),
        (
            "active",
            "p.append(document.createElement('script'));",
            "p.remove()",
            false,
        ),
        ("connected", "", "p.id='probe'", false),
        ("survived", "", "queueMicrotask(()=>p.remove())", false),
        (
            "control",
            "p.append(document.createElement('input'));",
            "p.remove()",
            false,
        ),
        (
            "removed control",
            "p.append(document.createElement('input'));",
            "p.firstChild.remove();p.remove()",
            false,
        ),
        ("cloned root", "p=p.cloneNode(false);", "p.remove()", false),
        (
            "cloned child",
            "p.append(document.createElement('div').cloneNode(false));",
            "p.remove()",
            false,
        ),
        (
            "shipped child",
            "p.append(document.querySelector('#tab'));",
            "p.remove()",
            false,
        ),
        (
            "shadow",
            "const host=document.createElement('div');host.attachShadow({mode:'closed'});p.append(host);",
            "p.remove()",
            false,
        ),
        ("text", "", "p.textContent='visible';p.remove()", false),
        (
            "form association",
            "p.setAttribute('form','app');",
            "p.remove()",
            false,
        ),
    ] {
        let dir = tempfile::tempdir().expect("fixture");
        let script = format!(
            "let p=document.createElement('fieldset');{setup}document.body.append(p);{steps};document.querySelector('main').setAttribute('data-finished','yes');"
        );
        write_static_fixture(dir.path(), &script, r#"<script src="./site.js"></script>"#);
        let out = dir.path().join("out.json");
        let report = dir.path().join("report.json");
        let (response, stderr) = run_static_expand(
            dir.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("path"),
            ],
        );
        let raw = read_expanded(&report);
        assert_eq!(
            raw["documentScripts"]["failures"],
            serde_json::json!([]),
            "{name}"
        );
        assert_eq!(
            response["execution"]["status"],
            if expected {
                "executed"
            } else {
                "execution-failed"
            },
            "{name}: {response} {stderr}"
        );
        if expected {
            assert!(find_element_by_tag(&raw["tree"], "fieldset").is_none());
            let main = find_element_by_tag(&raw["tree"], "main").expect("main");
            assert_eq!(main["shippedXpath"], "/html[1]/body[1]/main[1]");
            assert_eq!(main["attributes"]["data-finished"], "yes");
        } else {
            assert_eq!(response["execution"]["fallback"], "static-labelled");
        }
    }
}

#[test]
fn static_document_omitted_row_group_keeps_child_selectors_and_cell_source() {
    // A supported write to another node preserves the cell's source.
    // An opaque document mutation must not acquire that provenance.
    for (script, proven) in [
        (
            "document.getElementById('tab').setAttribute('data-seen','yes');",
            true,
        ),
        (
            "document.querySelector('table > tbody > tr > td + td').setAttribute('data-seen', 'yes');",
            false,
        ),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            script,
            r#"<style>table > tbody > tr > td {width:73px} table > tr > td {width:11px}</style><table><tr><td style="padding-top: 5px">Total</td><td style="padding-top: 8px">10</td></tr></table><script src="./site.js"></script>"#,
        );
        let out = dir.path().join("result.json");
        let (response, stderr) = run_static_expand(dir.path(), &out, &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{response} {stderr}"
        );
        let root = expanded_root(&out, "index.html#document");
        let cell = find_element_by_tag(&root, "td").expect("cell");
        let row = find_element_by_tag(&root, "tr").expect("row");
        let changed = if proven {
            find_element_by_tag(&root, "button").expect("button")
        } else {
            &row["children"][1]
        };
        assert_eq!(changed["props"]["data-seen"]["value"], "yes");
        assert_eq!(
            cell["props"]["data-dui-execution-xpath"]["value"],
            "/html[1]/body[1]/table[1]/tbody[1]/tr[1]/td[1]"
        );
        let widths = style_entries(cell, "width");
        assert!(
            widths
                .iter()
                .any(|d| d["value"]["value"].as_f64() == Some(73.0)),
            "{cell}"
        );
        assert!(
            !widths
                .iter()
                .any(|d| d["value"]["value"].as_f64() == Some(11.0))
        );
        let html =
            fs::read_to_string(dir.path().join("static-project/index.html")).expect("original");
        let start = html.find("<td style").expect("cell start");
        let end = html.find(">Total").expect("cell end");
        let padding = style_entries(cell, "paddingTop");
        let entry = padding
            .iter()
            .find(|d| d["value"]["value"].as_f64() == Some(5.0))
            .expect("first cell padding");
        let location = &entry["from"]["location"];
        if proven {
            assert_eq!(location["file"], "index.html");
            assert!(
                location["start"]
                    .as_u64()
                    .is_some_and(|at| (start as u64..end as u64).contains(&at)),
                "{cell}"
            );
        } else {
            assert_eq!(location["file"], "browserless-dom.json");
        }
    }
}

#[test]
fn static_document_removing_same_tag_sibling_preserves_the_survivor_source() {
    let dir = tempfile::tempdir().expect("dir");
    write_static_fixture(
        dir.path(),
        "document.querySelector('p').remove();",
        r#"<style>p:first-of-type{width:73px}</style><p style="margin-top: 5px">first</p><p style="margin-top: 5px" data-dui-execution-xpath="/html[1]/body[1]/p[9]">second</p><script src="./site.js"></script>"#,
    );
    let out = dir.path().join("result.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_static_expand(
        dir.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    let raw: Value = serde_json::from_slice(&fs::read(report).expect("report")).expect("json");
    let p = find_element_by_tag(&raw["tree"], "p").expect("survivor");
    assert_eq!(p["xpath"], "/html[1]/body[1]/p[1]");
    assert_eq!(p["shippedXpath"], "/html[1]/body[1]/p[2]");
    let root = expanded_root(&out, "index.html#document");
    let live = find_element_by_tag(&root, "p").expect("live p");
    assert_eq!(
        live["props"]["data-dui-execution-xpath"]["value"],
        p["xpath"]
    );
    let html = fs::read_to_string(dir.path().join("static-project/index.html")).expect("original");
    assert!(
        style_entries(live, "width")
            .iter()
            .any(|d| d["value"]["value"].as_f64() == Some(73.0)),
        "{live}"
    );
    let second = html.rfind("<p ").expect("second p");
    assert!(
        live["style"]
            .as_array()
            .expect("inline style")
            .iter()
            .any(|d| d["from"]["location"]["start"]
                .as_u64()
                .is_some_and(|v| v >= second as u64)),
        "{live}"
    );
}

#[test]
fn static_document_script_counts_follow_the_selected_time() {
    for (before, after, present) in [
        ("document.head.append(sheet);", "sheet.remove()", true),
        ("", "document.head.append(sheet)", false),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        let script = format!(
            "const sheet = document.createElement('style'); sheet.textContent='#tab{{width:37px}}'; {before} setTimeout(()=>{{{after}}},1500);"
        );
        write_static_fixture(dir.path(), &script, r#"<script src="./site.js"></script>"#);
        for (time, visible) in [("500", present), ("1500", !present)] {
            let report = dir.path().join(format!("{time}.json"));
            let out = dir.path().join(format!("out-{time}.json"));
            let (response, stderr) = run_static_expand(
                dir.path(),
                &out,
                &[
                    "--execute",
                    "--execute-time-ms",
                    time,
                    "--execution-report",
                    report.to_str().expect("path"),
                ],
            );
            assert_eq!(
                response["execution"]["status"], "executed",
                "{time} {script} {response} {stderr}"
            );
            let raw: Value =
                serde_json::from_slice(&fs::read(&report).expect("report")).expect("json");
            assert_eq!(
                raw["documentScripts"]["connectedGeneratedCount"],
                u64::from(visible)
            );
            assert_eq!(
                raw["documentScripts"]["addedElementCount"],
                u64::from(present || visible)
            );
            let expanded = expanded_root(&out, "index.html#document");
            let tab = find_element_by_tag(&expanded, "button").expect("tab");
            assert_eq!(
                style_entries(tab, "width")
                    .iter()
                    .any(|x| x["value"]["value"].as_f64() == Some(37.0)),
                visible,
                "{time} {tab}"
            );
        }
    }
}

#[test]
fn static_document_cssom_changes_replace_selector_results_but_keep_inline_style() {
    for (script, width) in [
        (
            "document.styleSheets[0].insertRule('#tab {width: 81px}', 1)",
            Some(81.0),
        ),
        ("document.styleSheets[0].disabled=true", None),
        (
            "const adopted = new CSSStyleSheet(); adopted.insertRule('#tab {width: 52px}', 0); document.adoptedStyleSheets = [adopted]",
            Some(52.0),
        ),
        ("document.body.classList.add('active')", Some(27.0)),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            script,
            r#"<style>#tab{width:27px}</style><script src="./site.js"></script>"#,
        );
        let out = dir.path().join("out.json");
        let (response, stderr) = run_static_expand(dir.path(), &out, &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{response} {stderr}"
        );
        let expanded = expanded_root(&out, "index.html#document");
        let tab = find_element_by_tag(&expanded, "button").expect("tab");
        let widths = style_entries(tab, "width");
        assert_eq!(widths.len(), usize::from(width.is_some()), "{script} {tab}");
        assert_eq!(
            widths.first().and_then(|d| d["value"]["value"].as_f64()),
            width,
            "{script} {tab}"
        );
        assert!(
            style_entries(tab, "marginTop")
                .iter()
                .any(|d| d["value"]["value"].as_f64() == Some(10.0)),
            "{script} {tab}"
        );
    }
}

#[test]
fn static_document_generated_css_requires_a_readable_head_owner() {
    for (script, expected) in [
        (
            "const s=document.createElement('style'); s.textContent='#tab{color:rgb(1,2,3)}';document.head.append(s);",
            "executed",
        ),
        (
            "const s=document.createElement('style'); s.textContent='#tab{color:red}';document.body.append(s);",
            "execution-failed",
        ),
        (
            "const s=document.createElement('script'); s.type='application/json';document.head.append(s);",
            "execution-failed",
        ),
        (
            "const n=document.createElement('div'); document.body.append(n);setTimeout(()=>n.remove(), 15);",
            "execution-failed",
        ),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(dir.path(), script, r#"<script src="./site.js"></script>"#);
        let out = dir.path().join("out.json");
        let (response, stderr) = run_static_expand(dir.path(), &out, &["--execute"]);
        assert_eq!(
            response["execution"]["status"], expected,
            "{script} {response} {stderr}"
        );
        if expected == "executed" {
            let root = expanded_root(&out, "index.html#document");
            let button = find_element_by_tag(&root, "button").expect("button");
            assert!(
                button["style"].as_array().is_some_and(|v| v
                    .iter()
                    .any(|d| d["property"] == "color" && d["value"]["kind"] == "color")),
                "{button}"
            );
        }
    }
}

#[test]
fn static_document_distinguishes_runtime_leaves_from_shipped_content() {
    let dir = tempfile::tempdir().expect("dir");
    let script = r#"
        const meta = document.createElement('meta');
        meta.name='theme-color';meta.content='#123456';document.head.append(meta);
        const box = document.createElement('div');
        box.style.cssText='position:fixed;inset:0;background:red';document.body.append(box);
    "#;
    write_static_fixture(dir.path(), script, r#"<script src="./site.js"></script>"#);
    let out = dir.path().join("expanded.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_static_expand(
        dir.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("path"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    assert_eq!(
        response["execution"]["verification"]["status"], "unverified",
        "{response}"
    );
    let evidence: Value = serde_json::from_slice(&fs::read(report).expect("report")).expect("json");
    assert_eq!(evidence["documentScripts"]["runtimeOnlyLeafCount"], 2);
    let expanded = expanded_root(&out, "index.html#document");
    let leaf = find_element_by_tag(&expanded, "div").expect("visible runtime overlay");
    assert_eq!(leaf["location"]["file"], "browserless-dom.json", "{leaf}");
    assert!(leaf.to_string().contains("fixed"), "{leaf}");
    assert!(expanded_text(&expanded).contains("Static"));
}

#[test]
fn static_document_accepts_runtime_resource_hint_links_in_head_only() {
    const LEAF: &str = "const d=document.createElement('div');d.setAttribute('style','width:1px');document.body.append(d);";
    // (script, status, resource hints, runtime-only leaves)
    for (script, expected, hints, leaves) in [
        (
            "const l=document.createElement('link');l.rel='prefetch';l.setAttribute('href','/other.html');document.head.append(l);".to_owned(),
            "executed",
            1,
            0,
        ),
        (
            "const l=document.createElement('link');l.rel='Preconnect dns-prefetch';l.setAttribute('href','https://cdn.example');l.setAttribute('crossorigin','');document.head.append(l);".to_owned(),
            "executed",
            1,
            0,
        ),
        (
            format!("const l=document.createElement('link');l.rel='prefetch';l.setAttribute('href','/examples.html');document.head.append(l);{LEAF}"),
            "executed",
            1,
            1,
        ),
        (
            "const l=document.createElement('link');l.rel='prefetch stylesheet';l.setAttribute('href','/other.css');document.head.append(l);".to_owned(),
            "execution-failed",
            0,
            0,
        ),
        (
            "const l=document.createElement('link');l.rel='prefetch';l.setAttribute('href','/other.html');l.media='print';document.head.append(l);".to_owned(),
            "execution-failed",
            0,
            0,
        ),
        (
            "const l=document.createElement('link');l.rel='prefetch';l.setAttribute('href','/other.html');document.body.append(l);".to_owned(),
            "execution-failed",
            0,
            0,
        ),
        // A pending hint request still leaves other runtime additions unproven.
        (
            format!("const l=document.createElement('link');l.rel='prefetch';l.setAttribute('href','/other.html');document.head.append(l);{LEAF}"),
            "execution-failed",
            0,
            0,
        ),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(dir.path(), &script, r#"<script src="./site.js"></script>"#);
        let out = dir.path().join("out.json");
        let report = dir.path().join("report.json");
        let (response, stderr) = run_static_expand(
            dir.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("path"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], expected,
            "{script} {response} {stderr}"
        );
        if expected == "executed" {
            let evidence: Value =
                serde_json::from_slice(&fs::read(report).expect("report")).expect("json");
            let scripts = &evidence["documentScripts"];
            assert_eq!(scripts["runtimeResourceHintCount"], hints, "{script}");
            assert_eq!(scripts["runtimeOnlyLeafCount"], leaves, "{script}");
            // A link is never rendered, so only the drawn leaf can leave the screen unverified.
            assert_eq!(
                response["execution"]["verification"]["reason"].as_str(),
                (leaves > 0).then_some("runtime-only-document-elements"),
                "{script} {response}"
            );
            let pending = evidence["network"]["pending"].as_array().expect("pending");
            let answered = evidence["network"]["answered"].as_array().expect("answered");
            if script.contains("/other.html") {
                assert!(
                    pending.iter().any(|entry| entry["type"] == "prefetch"
                        && entry["url"].as_str().is_some_and(|url| url.ends_with("/other.html"))),
                    "{script} {evidence}"
                );
            }
            if script.contains("/examples.html") {
                assert!(pending.is_empty(), "{script} {evidence}");
                assert!(
                    answered.iter().any(|entry| entry["type"] == "prefetch"
                        && entry["source"] == "local-file"),
                    "{script} {evidence}"
                );
            }
            assert!(
                expanded_text(&expanded_root(&out, "index.html#document")).contains("Static"),
                "{script}"
            );
        }
    }
}

const ADD_ACCESSIBILITY: &str = r#"
    const group = document.createElement('nav');
    const link = document.createElement('a');
    link.href='#tab';link.textContent='Go to tab';
    group.append(link);document.body.prepend(group);
    const statusBox = document.createElement('div');
    statusBox.setAttribute('role','status');statusBox.setAttribute('aria-live','polite');
    document.body.append(statusBox);
"#;

#[test]
fn static_document_keeps_runtime_fragment_navigation_and_live_status_without_source_claims() {
    let dir = tempfile::tempdir().expect("directory");
    write_static_fixture(
        dir.path(),
        ADD_ACCESSIBILITY,
        r#"<style>#tab{width:27px}</style><script src="./site.js"></script>"#,
    );
    let out = dir.path().join("out.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_static_expand(
        dir.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report"),
        ],
    );
    let raw = read_expanded(&report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr} {}",
        raw["documentScripts"]
    );
    assert_eq!(
        response["execution"]["verification"]["status"],
        "unverified"
    );
    assert_eq!(raw["documentScripts"]["runtimeAccessibilityCount"], 3);
    let root = expanded_root(&out, "index.html#document");
    let nav = find_element_by_tag(&root, "nav").expect("nav");
    let link = find_element_by_tag(nav, "a").expect("runtime link");
    assert_eq!(expanded_text(link), "Go to tab");
    assert_eq!(link["location"]["file"], "browserless-dom.json");
    let original = find_element_by_tag(&root, "button").expect("button");
    // Static extraction marks attributes opaque when scripts can change them.
    // The worker can prove identity without attributing runtime CSS to HTML.
    let button = find_element_by_tag(&raw["tree"], "button").expect("shipped button");
    assert_eq!(button["shippedXpath"], "/html[1]/body[1]/main[1]/button[1]");
    let generated = find_element_by_tag(&raw["tree"], "nav").expect("generated nav");
    assert!(generated["shippedXpath"].is_null());
    assert_eq!(generated["provenance"]["runtimeOnly"], true);
    assert_eq!(button["provenance"]["label"], "static-html-document");
    assert!(
        style_entries(original, "marginTop")
            .iter()
            .any(|d| d["value"]["value"].as_f64() == Some(10.0)
                && d["from"]["location"]["file"] == "browserless-dom.json"),
        "{original}"
    );
    assert_eq!(
        find_element_by_tag(&root, "div").expect("status")["props"]["role"]["value"],
        "status"
    );
}

#[test]
fn static_document_accessibility_metadata_cannot_authorize_other_additions() {
    for edit in [
        "link.href='/elsewhere#tab'",
        "link.setAttribute('target','_blank')",
        "link.setAttribute('onclick','return false')",
        "link.setAttribute('data-dui-component','forged')",
        "group.append(document.createElement('button'))",
        "group.append(document.querySelector('main a'))",
        "group.append(link.cloneNode(true))",
        "group.append('other content')",
        "statusBox.textContent='new content'",
        "statusBox.attachShadow({mode:'closed'})",
        "document.querySelector('main').remove()",
        "fetch('/missing').catch(()=>{})",
    ] {
        let dir = tempfile::tempdir().expect("directory");
        write_static_fixture(
            dir.path(),
            &format!("{ADD_ACCESSIBILITY}{edit}"),
            r#"<script src="./site.js"></script>"#,
        );
        let (response, stderr) =
            run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{edit}: {response} {stderr}"
        );
        assert_eq!(response["execution"]["fallback"], "static-labelled");
    }
}

#[test]
fn dependent_rectangle_is_retained_when_optional_siblings_exceed_the_reply_limit() {
    check_large_rectangle_reply(3600, true);
}

#[test]
fn dependent_rectangle_in_the_same_document_survives_an_oversized_reply() {
    check_large_rectangle_reply(1800, false);
}

fn check_large_rectangle_reply(count: usize, mutate: bool) {
    let dir = tempfile::tempdir().expect("dir");
    let siblings = "<div></div>".repeat(count);
    let update = if mutate {
        "next.style.width = (first.width + 5) + 'px';"
    } else {
        ""
    };
    write_static_fixture(
        dir.path(),
        &format!(
            r#"
        const ctx = document.getElementById('chart').getContext('2d');
        const first = document.getElementById('first').getBoundingClientRect();
        ctx.createLinearGradient(0, 0, first.width, first.height);
        const next = document.getElementById('second');
        {update}
        const second = next.getBoundingClientRect();
        ctx.createLinearGradient(0, 0, second.width, second.height);
        document.getElementById('tab').textContent = 'Measured ' + second.width;
        "#
        ),
        &format!(
            r#"<style>#first{{width:123px;height:41px}} #second{{width:92px;height:20px}}</style><div id="first"><canvas id="chart"></canvas></div><div id="second"></div>{siblings}<script src="./site.js"></script>"#
        ),
    );
    let out = dir.path().join("out.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_static_expand(
        dir.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("path"),
        ],
    );
    let raw = read_expanded(&report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {} {}",
        response["execution"]["reason"], raw["layoutBridge"]
    );
    assert_eq!(raw["layoutBridge"]["recoveredRectangleSites"], 2);
    let root = expanded_root(&out, "index.html#document");
    assert_eq!(
        expanded_text(find_element_by_tag(&root, "button").expect("tab")),
        if mutate {
            "Measured 128"
        } else {
            "Measured 92"
        }
    );
}

#[test]
fn dependent_size_reads_are_measured_before_mutation_and_confirmed_independently() {
    for (css, success) in [("", true), ("content-visibility:auto", false)] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            r#"
            const ctx = document.querySelector('canvas').getContext('2d');
            const first = document.getElementById('first').getBoundingClientRect();
            ctx.createLinearGradient(0,0,first.width,first.height);
            const next = document.getElementById('next');
            next.style.width = (first.width + 1) + 'px';
            const sizes = [next.offsetWidth, next.offsetHeight, next.clientWidth, next.clientHeight];
            next.style.width = '200px';
            sizes.push(next.offsetWidth);
            ctx.createLinearGradient(...sizes.slice(0,4));
            document.getElementById('tab').textContent = sizes.join(',');
            "#,
            &format!(
                r#"<style>#first{{width:120px;height:20px}} #next{{height:23px;{css}}}</style><div id="first"><canvas></canvas></div><div id="next"></div><script src="./site.js"></script>"#
            ),
        );
        let out = dir.path().join("out.json");
        let report = dir.path().join("report.json");
        let (response, stderr) = run_static_expand(
            dir.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("path"),
            ],
        );
        let raw = read_expanded(&report);
        let bridge = &raw["layoutBridge"];
        if success {
            assert_eq!(
                response["execution"]["status"], "executed",
                "{stderr} {response} {bridge}"
            );
            assert_eq!(bridge["recoveredRectangleSites"], 1);
            assert_eq!(bridge["recoveredSizeReads"], 5);
            let root = expanded_root(&out, "index.html#document");
            assert_eq!(
                expanded_text(find_element_by_tag(&root, "button").expect("tab")),
                "121,23,121,23,200"
            );
        } else {
            assert_eq!(response["execution"]["status"], "execution-failed");
            assert!(bridge.get("recoveredSizeReads").is_none());
            assert_eq!(bridge["rectangleRetry"]["confirmedSites"], 1);
        }
    }
}

#[test]
fn dependent_rectangle_reads_need_fresh_evidence_for_each_path() {
    for (second, repeats, success) in [
        ("width:97px", 1, true),
        ("width:97px;content-visibility:auto", 1, false),
        ("width:97px", 7, false),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            &format!(
                r#"
            const ctx = document.getElementById('chart').getContext('2d');
            const first = document.getElementById('first').getBoundingClientRect();
            ctx.createLinearGradient(0,0,first.width,first.height);
            const next = document.getElementById('second');
            let second;
            for (let i = 0; i < {repeats}; i++) {{
                next.style.height = (first.height + 7 + i) + 'px';
                if (i === 5) {{
                    next.setAttribute('data-new', '1');
                    next.getBoundingClientRect();
                    next.removeAttribute('data-new');
                    next.style.height = (first.height + 7) + 'px';
                    // Restoring a known document must still recover its box.
                    const restored = next.getBoundingClientRect();
                    ctx.createLinearGradient(0,0,restored.width,restored.height);
                    next.style.height = (first.height + 7 + i) + 'px';
                }}
                second = next.getBoundingClientRect();
                ctx.createLinearGradient(0,0,second.width,second.height);
            }}
            document.getElementById('tab').textContent='Measured '+first.width+' '+second.width+' '+second.height;
            "#
            ),
            &format!(
                r#"<style>#first{{width:123px;height:41px}} #second{{{second}}}</style><div id="first"><canvas id="chart"></canvas></div><div id="second"></div><script src="./site.js"></script>"#
            ),
        );
        let out = dir.path().join("out.json");
        let report = dir.path().join("report.json");
        let (response, stderr) = run_static_expand(
            dir.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("path"),
            ],
        );
        let raw = read_expanded(&report);
        if success {
            assert_eq!(
                response["execution"]["status"], "executed",
                "{stderr} {response}"
            );
            assert_eq!(raw["layoutBridge"]["recoveredRectangleSites"], 2);
            let root = expanded_root(&out, "index.html#document");
            assert_eq!(
                expanded_text(find_element_by_tag(&root, "button").expect("tab")),
                "Measured 123 97 48"
            );
        } else {
            assert_eq!(response["execution"]["status"], "execution-failed");
            let retry = &raw["layoutBridge"]["rectangleRetry"];
            let misses = &retry["rectangleMisses"];
            assert_eq!(misses["noReply"], 0, "{retry}");
            if repeats > 6 {
                assert_eq!(retry["snapshots"], 6);
                assert_eq!(misses["layoutLimit"], 2, "{retry}");
                assert_eq!(misses["missingBox"], 0, "{retry}");
                assert_eq!(retry["unresolvedDependentSnapshots"], 0, "{retry}");
            } else {
                assert_eq!(misses["layoutLimit"], 0, "{retry}");
                assert_eq!(misses["missingBox"], 1, "{retry}");
                assert_eq!(retry["unresolvedDependentSnapshots"], 1, "{retry}");
                assert_eq!(retry["unresolvedSiteSnapshots"], 0, "{retry}");
                assert!(
                    retry["layoutIssues"]
                        .as_array()
                        .is_some_and(|issues| !issues.is_empty()),
                    "{retry}"
                );
            }
            assert!(raw["layoutBridge"].get("recoveredRectangleSites").is_none());
        }
    }
}

#[test]
fn static_document_retries_script_failures_only_with_live_finite_rectangles() {
    for (css, extra, recovered) in [
        ("#panel {width:124px;height:52px}", "", true),
        (
            "#panel {width:124px;height:52px;content-visibility:auto}",
            "",
            false,
        ),
        (
            "#panel {width:124px;height:52px}",
            "throw Error('unrelated');",
            false,
        ),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            &format!(
                r#"
            // These insertions precede the mutation observer checkpoint.
            const statusBox=document.createElement('div');
            statusBox.setAttribute('role','status');
            document.body.append(statusBox);
            const overlay=document.createElement('div');
            overlay.className='overlay';
            document.querySelector('main').append(overlay);
            const panel=document.getElementById('panel');
            const bounds=panel.getBoundingClientRect();
            const ctx=document.getElementById('chart').getContext('2d');
            ctx.createLinearGradient(0,0,bounds.width,bounds.height);
            panel.style.width='217px';
            {extra}
            document.getElementById('tab').textContent='Measured '+bounds.width+' by '+bounds.height;
        "#
            ),
            &format!(
                r#"<style>{css}</style><div id="panel"><canvas id="chart"></canvas></div><script src="./site.js"></script>"#
            ),
        );
        let out = dir.path().join("out.json");
        let report = dir.path().join("report.json");
        let (response, stderr) = run_static_expand(
            dir.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        );
        let raw = read_expanded(&report);
        if recovered {
            assert_eq!(
                response["execution"]["status"], "executed",
                "{response} {stderr} {}",
                raw["measurementReads"]
            );
            assert_eq!(raw["layoutBridge"]["recoveredRectangleSites"], 1);
            assert!(raw["layoutBridge"].get("rectangleRetry").is_none());
            assert_eq!(raw["documentScripts"]["runtimeContainerCount"], 1);
            assert_eq!(raw["documentScripts"]["runtimeAccessibilityCount"], 1);
            assert_eq!(
                response["execution"]["verification"]["reason"],
                "runtime-only-document-elements"
            );
            assert_eq!(raw["documentScripts"]["failures"], serde_json::json!([]));
            let root = expanded_root(&out, "index.html#document");
            assert_eq!(
                expanded_text(find_element_by_tag(&root, "button").expect("tab")),
                "Measured 124 by 52"
            );
        } else {
            assert_eq!(
                response["execution"]["status"], "execution-failed",
                "{css} {extra} {response}"
            );
            assert_eq!(response["execution"]["fallback"], "static-labelled");
            assert!(raw["layoutBridge"]["recoveredRectangleSites"].is_null());
            let retry = &raw["layoutBridge"]["rectangleRetry"];
            assert_eq!(retry["requestedSites"], 1, "{retry}");
            assert_eq!(retry["probeSucceeded"], false, "{retry}");
            assert_eq!(
                retry["confirmedSites"],
                u64::from(!extra.is_empty()),
                "{retry}"
            );
            assert_eq!(
                retry["nonFiniteAnswers"],
                u64::from(extra.is_empty()),
                "{retry}"
            );
            assert!(
                raw["documentScripts"]["failures"][0]["message"]
                    .as_str()
                    .is_some_and(|s| s.contains("createLinearGradient"))
            );
            assert!(!retry.to_string().contains("unrelated"));
        }
    }
}

#[test]
fn static_document_standard_additive_mutations_keep_execution_proof() {
    let dir = tempfile::tempdir().expect("dir");
    write_static_heading_fixture_with_head(
        dir.path(),
        r#"const progressContainer = document.createElement('div');
progressContainer.className = 'progress-container';
const progressBar = document.createElement('div');
progressBar.className = 'progress-bar';
progressBar.id = 'progress-value';
progressContainer.appendChild(progressBar);
document.body.appendChild(progressContainer);

for (const heading of document.querySelectorAll('#article h2')) {
  heading.classList.add('group');
  const link = document.createElement('a');
  link.className = 'heading-link';
  link.href = `#${heading.id}`;
  const span = document.createElement('span');
  span.ariaHidden = 'true';
  span.textContent = '#';
  link.appendChild(span);
  heading.appendChild(link);
}

for (const codeBlock of document.querySelectorAll('pre')) {
  const copyButton = document.createElement('button');
  copyButton.className = 'copy-code';
  copyButton.innerHTML = 'Copy';
  codeBlock.setAttribute('tabindex', '0');
  codeBlock.appendChild(copyButton);

  const wrapper = document.createElement('div');
  wrapper.style.position = 'relative';
  codeBlock.parentNode.insertBefore(wrapper, codeBlock);
  wrapper.appendChild(codeBlock);
}

document.documentElement.setAttribute('data-theme', 'light');
document.documentElement.classList.toggle('dark', false);
document.querySelector("meta[name='theme-color']")?.setAttribute('content', 'rgb(255, 255, 255)');"#,
        r#"<article id="article"><h1>Generated post</h1><h2 id="section-1">Section 1</h2><p>Copied text 1.</p><pre><code><span>const one = 1;</span></code></pre><h2 id="section-2">Section 2</h2><p>Copied text 2.</p><pre><code><span>const two = 2;</span></code></pre></article><script src="./site.js"></script>"#,
        "<h1>Example page</h1>",
        r#"<meta name="theme-color" content="white">"#,
    );
    let out = dir.path().join("out.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_static_expand(
        dir.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report"),
        ],
    );
    let raw = read_expanded(&report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr} {}",
        raw["documentScripts"]
    );
    let counts = &raw["documentScripts"];
    assert_eq!(counts["unprovenMutationCount"], 0, "{counts}");
    assert_eq!(counts["connectedGeneratedCount"], 10, "{counts}");
    assert_eq!(counts["runtimeContainerCount"], 10, "{counts}");
    assert_eq!(counts["addedElementCount"], 16, "{counts}");
    assert_eq!(counts["reinsertedElementCount"], 6, "{counts}");
    assert_eq!(counts["removedElementCount"], 8, "{counts}");
    assert_eq!(counts["detachedShippedElementCount"], 0, "{counts}");
    assert_eq!(counts["reinsertedGeneratedElementCount"], 0, "{counts}");

    let site_out = dir.path().join("site-out.json");
    let site_report = dir.path().join("site-report.json");
    let (site_response, site_stderr) = run_static_expand_component(
        dir.path(),
        "index.html#document",
        &site_out,
        &[
            "--execute",
            "--execute-root",
            dir.path().join("static-project").to_str().expect("project"),
            "--execute-site-prefix",
            "/site/v2/",
            "--execution-report",
            site_report.to_str().expect("site report"),
        ],
    );
    let site_raw = read_expanded(&site_report);
    assert_eq!(
        site_response["execution"]["status"], "executed",
        "{site_response} {site_stderr} {}",
        site_raw["documentScripts"]
    );
    assert_eq!(
        site_raw["routing"]["documentBinding"]["retainedBody"], true,
        "{site_raw}"
    );

    let root = expanded_root(&out, "index.html#document");
    let progress = expanded_element_by_id(&root, "progress-value").expect("progress");
    assert_eq!(progress["tag"], "div");
    assert_eq!(expanded_text(progress), "");
    let article = expanded_element_by_id(&root, "article").expect("article");
    let links: Vec<&Value> = article["children"]
        .as_array()
        .expect("article children")
        .iter()
        .filter_map(|child| {
            if child["tag"] == "h2" {
                child["children"]
                    .as_array()?
                    .iter()
                    .find(|n| n["tag"] == "a")
            } else {
                None
            }
        })
        .collect();
    assert_eq!(links.len(), 2, "{article}");
    assert!(links.iter().all(|link| expanded_text(link) == "#"));
    let buttons = collect_elements_by_tag(&root, "button");
    assert!(
        buttons.iter().any(|button| expanded_text(button) == "Copy"),
        "{root}"
    );
    let pres = collect_elements_by_tag(&root, "pre");
    assert_eq!(pres.len(), 2, "{root}");
    assert!(
        pres.iter()
            .all(|pre| pre["props"]["tabindex"]["value"] == "0"),
        "{pres:?}"
    );
}

#[test]
fn static_document_additive_mutations_still_reject_replacement_unknown_provenance_and_resources() {
    for (name, extra) in [
        (
            "replacement",
            "const first=document.querySelector('pre');first.replaceWith(first.cloneNode(true));",
        ),
        (
            "unknown provenance",
            "const foreign=document.createElement('div');foreign.innerHTML='<span>unproven</span>';document.body.append(foreign);",
        ),
        (
            "unresolved resource",
            "fetch('/missing-resource').catch(()=>{})",
        ),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        let script = format!(
            "const wrapper=document.createElement('div');const codeBlock=document.querySelector('pre');codeBlock.parentNode.insertBefore(wrapper,codeBlock);wrapper.appendChild(codeBlock);{extra}"
        );
        write_static_fixture(
            dir.path(),
            &script,
            r#"<article id="article"><h1>Generated post</h1><pre><code>const one = 1;</code></pre></article><script src="./site.js"></script>"#,
        );
        let (response, stderr) =
            run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{name}: {response} {stderr}"
        );
        assert_eq!(
            response["execution"]["fallback"], "static-labelled",
            "{name}"
        );
    }
}

#[test]
fn static_document_preserves_runtime_container_markup_without_shipped_claims() {
    let dir = tempfile::tempdir().expect("dir");
    write_static_fixture(
        dir.path(),
        r#"const panel=document.getElementById('panel');
           panel.innerHTML='<p class="label">Total <strong>42</strong></p><p><code>ok</code></p>';
           const overlay = document.createElement('div');
           overlay.className='shade';
           document.querySelector('main').append(overlay);"#,
        r#"<div id="panel"></div><script src="./site.js"></script>"#,
    );
    let out = dir.path().join("out.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_static_expand(
        dir.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report"),
        ],
    );
    let raw = read_expanded(&report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr} {}",
        raw["documentScripts"]
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "runtime-only-document-elements"
    );
    assert_eq!(raw["documentScripts"]["runtimeContainerCount"], 5);
    let strong = find_element_by_tag(&raw["tree"], "strong").expect("strong");
    assert!(strong["shippedXpath"].is_null());
    assert_eq!(strong["provenance"]["runtimeOnly"], true);
    assert_eq!(strong["provenance"]["mechanism"], "innerHTML");
    assert_eq!(
        strong["provenance"]["runtimeOwner"],
        "/html[1]/body[1]/div[1]"
    );
    let root = expanded_root(&out, "index.html#document");
    let amount = find_element_by_tag(&root, "strong").expect("amount");
    assert_eq!(expanded_text(amount), "42");
    assert_eq!(amount["location"]["file"], "browserless-dom.json");
    assert_eq!(
        expanded_text(find_element_by_tag(&root, "code").expect("code")),
        "ok"
    );
    assert_eq!(
        expanded_text(find_element_by_tag(&root, "button").expect("button")),
        "Static"
    );
}

fn run_vector_fixture(change: &str, expected: bool) {
    let dir = tempfile::tempdir().expect("dir");
    let program = format!(
        r#"
        const old = document.querySelector('i'), owner=old.parentElement;
        const ns = 'http://www.w3.org/2000/svg';
        const svg = document.createElementNS(ns, 'svg');
        svg.setAttribute('viewBox','0 0 16 16');
        svg.setAttribute('aria-hidden','true');
        svg.setAttribute('focusable','false');
        svg.setAttribute('role','img');
        const path = document.createElementNS(ns,'path');
        path.setAttribute('fill','currentColor');
        path.setAttribute('d','M0 0L12 5L1 6Z');
        svg.append(path);
        {change}
    "#
    );
    write_static_fixture(
        dir.path(),
        &program,
        r#"<button class="vector-owner">Return <i class="symbol"></i><span>home</span></button><p>Elsewhere</p><script src="./site.js"></script>"#,
    );
    let out = dir.path().join("out.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_static_expand(
        dir.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report"),
        ],
    );
    let raw = read_expanded(&report);
    if !expected {
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{change} {response} {stderr}"
        );
        assert_eq!(response["execution"]["fallback"], "static-labelled");
        return;
    }
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr} {}",
        raw["documentScripts"]
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "runtime-only-document-elements"
    );
    assert_eq!(raw["documentScripts"]["runtimeIconCount"], 1);
    let svg = find_element_by_tag(&raw["tree"], "svg").expect("svg");
    assert_eq!(
        svg["provenance"]["replaced"],
        "/html[1]/body[1]/button[1]/i[1]"
    );
    let root = expanded_root(&out, "index.html#document");
    let parent = find_element_by_class(&root, "vector-owner").expect("button");
    assert_eq!(
        parent["props"]["data-dui-provenance"]["value"],
        "static-html-document"
    );
    assert!(expanded_text(parent).contains("home"));
    for tag in ["svg", "path"] {
        let node = find_element_by_tag(parent, tag).expect("generated vector");
        assert_eq!(
            node["props"]["data-dui-provenance"]["value"],
            "runtime-created"
        );
        assert_ne!(node["id"], parent["id"]);
    }
    assert!(find_element_by_tag(parent, "i").is_none());
}

#[test]
fn decorative_vector_replacement_keeps_runtime_identity() {
    run_vector_fixture("old.replaceWith(svg)", true);
    run_vector_fixture("owner.insertBefore(svg,old);old.remove()", true);
}

#[test]
fn decorative_vector_replacement_rejects_ambiguous_or_active_subtrees() {
    for change in [
        "old.replaceWith(svg.cloneNode(true))",
        "owner.append(svg);old.remove()",
        "old.replaceWith(svg);document.querySelector('p').append(svg)",
        "old.replaceWith(svg);document.querySelector('p').remove()",
        "old.replaceWith(svg);svg.setAttribute('onclick','x()')",
        "old.replaceWith(svg);path.setAttribute('fill','url(#external)')",
        "old.replaceWith(svg);svg.setAttribute('data-dui-execution-xpath','/fake')",
        "old.replaceWith(svg);svg.setAttribute('focusable','true')",
        "old.replaceWith(svg);svg.append(document.createElementNS(ns,'use'))",
        "old.replaceWith(svg);svg.append(document.createElementNS(ns,'foreignObject'))",
        "old.replaceWith(svg);svg.firstChild.append('unaccounted')",
        "old.replaceWith(svg);fetch('/missing').catch(()=>{})",
        "old.replaceWith(svg);old.textContent='lost'",
    ] {
        run_vector_fixture(change, false);
    }
}

#[test]
fn runtime_annotations_preserve_shipped_text_and_keep_runtime_locations() {
    let dir = tempfile::tempdir().expect("dir");
    write_static_fixture(
        dir.path(),
        r#"for (const owner of document.querySelectorAll('label,legend,h2,figcaption,th')) {
          const hint = document.createElement(owner.localName === 'label' ? 'span' : 'small');
          hint.className = 'note';
          hint.textContent = ' (optional)';
          owner.append(hint);
        }"#,
        r##"<fieldset><legend>Shipping</legend><label>Name <span>here</span> <a href="#help">Help</a></label></fieldset>
        <h2>Address</h2><figure><figcaption>Map</figcaption></figure>
        <table><tr><th>City</th></tr></table><script src="./site.js"></script>"##,
    );
    let out = dir.path().join("out.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_static_expand(
        dir.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report"),
        ],
    );
    let raw = read_expanded(&report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr} {}",
        raw["documentScripts"]
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "runtime-only-document-elements"
    );
    assert_eq!(raw["documentScripts"]["runtimeContainerCount"], 5);
    let label = find_element_by_tag(&raw["tree"], "label").expect("label");
    let last = label["children"]
        .as_array()
        .expect("children")
        .last()
        .expect("note");
    assert_eq!(last["provenance"]["runtimeOwner"], label["shippedXpath"]);
    assert_eq!(last["provenance"]["runtimeAnnotation"], true);
    assert!(last["shippedXpath"].is_null());
    let root = expanded_root(&out, "index.html#document");
    let label = find_element_by_tag(&root, "label").expect("label");
    let text = expanded_text(label);
    assert!(
        text.contains("Name") && text.contains("Help") && text.contains("(optional)"),
        "{text}"
    );
    let hint = find_element_by_class(label, "note").expect("note");
    assert_eq!(hint["location"]["file"], "browserless-dom.json");
    assert_eq!(
        label["props"]["data-dui-provenance"]["value"],
        "static-html-document"
    );
    assert_eq!(
        hint["props"]["data-dui-provenance"]["value"],
        "runtime-created"
    );
    assert_ne!(label["id"], hint["id"]);
}

#[test]
fn runtime_annotation_rejects_replacements_ambiguous_owners_and_active_content() {
    for change in [
        "owner.firstChild.data='Edited';owner.append(hint)",
        "owner.textContent='Original';owner.append(hint)",
        "owner.prepend(hint)",
        "owner.append(hint.cloneNode(true))",
        "hint.innerHTML='<em>Other</em>';owner.append(hint)",
        "hint.setAttribute('onclick','return false');owner.append(hint)",
        "hint.setAttribute('data-dui-execution-xpath','/html[1]');owner.append(hint)",
        "owner.append(hint);hint.attachShadow({mode:'closed'})",
        "owner.append(hint);fetch('/absent').catch(()=>{})",
        "owner.append(Object.assign(document.createElement('button'),{textContent:'Go'}))",
        "owner.append(hint);document.querySelector('h2').append(hint)",
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            &format!(
                "const owner=document.querySelector('label'),hint=document.createElement('span');hint.textContent='Hint';{change}"
            ),
            r#"<label>Original</label><h2>Other</h2><script src="./site.js"></script>"#,
        );
        let (response, stderr) =
            run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{change}: {response} {stderr}"
        );
        assert_eq!(response["execution"]["fallback"], "static-labelled");
    }
}

#[test]
fn static_document_runtime_container_cannot_hide_changes_or_active_content() {
    for change in [
        "existing.innerHTML='<b>Replacement</b>'",
        "panel.innerHTML='<p><button>Submit</button></p>'",
        "panel.innerHTML='<p><span onclick=\"alert(1)\">Go</span></p>'",
        "panel.innerHTML='<p data-dui-execution-xpath=\"/html[1]\">Pretend</p>'",
        "panel.innerHTML='<p><img src=\"missing.png\"></p>'",
        "panel.innerHTML='<p>One</p>';panel.firstChild.attachShadow({mode:'closed'})",
        "panel.innerHTML='<p>One</p>';panel.append(panel.firstChild.cloneNode(true))",
        "panel.innerHTML='<p>One</p>';existing.append(panel.firstChild)",
        "panel.innerHTML='<p>One</p>';panel.innerHTML='<p>Two</p>'",
        "panel.innerHTML='<p>One</p>';fetch('/pending').catch(()=>{})",
        "const box=document.createElement('div');box.className='box';box.innerText='New';box.textContent='New';existing.append(box)",
        "const box=document.createElement('div');box.className='box';existing.append(box.cloneNode(true))",
        "const box=document.createElement('div');box.className='box';box.setAttribute('tabindex','0');existing.append(box)",
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            &format!(
                "const panel=document.getElementById('panel'),existing=document.querySelector('main');{change}"
            ),
            r#"<div id="panel"></div><script src="./site.js"></script>"#,
        );
        let (response, stderr) =
            run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{change}: {response} {stderr}"
        );
        assert_eq!(response["execution"]["fallback"], "static-labelled");
    }
}

#[test]
fn static_document_runtime_leaves_cannot_prove_new_content_or_replacements() {
    for change in [
        "box.textContent='new content'",
        "box.attachShadow({mode:'closed'}).textContent='hidden from light DOM'",
        "box.attachShadow({mode:'open'}).textContent='shadow content'",
        "Promise.resolve().then(()=>box.remove())",
        "box.setAttribute('data-dui-component','pretend')",
        "document.getElementById('tab').replaceWith(box)",
        "document.body.append(box.cloneNode(true))",
        "box.append(document.createElement('script'))",
        "document.body.append(document.createElement('iframe'))",
        "const meta=document.createElement('meta');meta.httpEquiv='refresh';meta.content='0';document.head.append(meta)",
        "fetch('/unrecorded').catch(()=>{})",
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            &format!(
                "const box=document.createElement('div');box.style.width='3px';document.body.append(box);{change}"
            ),
            r#"<script src="./site.js"></script>"#,
        );
        let out = dir.path().join("out.json");
        let (response, stderr) = run_static_expand(dir.path(), &out, &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{change}: {response} {stderr}"
        );
        assert_eq!(response["execution"]["fallback"], "static-labelled");
    }
}

#[test]
fn shadow_projection_requires_the_exact_default_slot_and_preserves_light_children() {
    let dir = tempfile::tempdir().expect("dir");
    write_static_fixture(
        dir.path(),
        "const host=document.querySelector('main');host.attachShadow({mode:'open'}).append(document.createElement('slot'));",
        r#"<script src="./site.js"></script>"#,
    );
    let out = dir.path().join("out.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_static_expand(
        dir.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("path"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    let raw = read_expanded(&report);
    assert_eq!(raw["documentScripts"]["shadowHostCount"], 1);
    let main = find_element_by_tag(&raw["tree"], "main").expect("main");
    assert_eq!(main["shadowBoundary"]["projection"], "default-slot");
    assert_eq!(main["shadowBoundary"]["assigned"], 2);
    let root = expanded_root(&out, "index.html#document");
    let button = expanded_element_by_id(&root, "tab").expect("button");
    assert_eq!(expanded_text(button), "Static");
    assert!(find_element_by_tag(&root, "slot").is_none());
    let main = find_element_by_tag(&root, "main").expect("expanded main");
    let shadow = &main["shadowRoot"];
    assert_eq!(shadow["projection"], "default-slot");
    assert_eq!(shadow["children"][0]["tag"], "slot");
    assert_eq!(shadow["slots"][0]["slot"], shadow["children"][0]["id"]);
    let light_ids = main["children"]
        .as_array()
        .expect("light children")
        .iter()
        .map(|child| child["id"].clone())
        .collect::<Vec<_>>();
    let assigned_ids = shadow["slots"][0]["assigned"]
        .as_array()
        .expect("assigned nodes")
        .iter()
        .map(|assigned| assigned["node"].clone())
        .collect::<Vec<_>>();
    assert_eq!(assigned_ids, light_ids);
    assert!(!shadow.to_string().contains("data-dui-provenance-source"));
}

#[test]
fn empty_assigned_text_suppresses_slot_fallback_without_a_node_reference() {
    let dir = tempfile::tempdir().expect("dir");
    write_fixture(
        dir.path(),
        &runtime_style_script(
            r#"
const host=document.createElement('div');
const visible=document.createElement('span');
visible.textContent='Visible light';
host.append(document.createTextNode(''),visible,document.createTextNode(''));
const root=host.attachShadow({mode:'open'});
root.innerHTML='<slot>Fallback evidence</slot>';
window.__duiTarget=host;
"#,
        ),
    );
    let out = dir.path().join("out.json");
    let (response, stderr) = run_expand(dir.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "shadow-root-unresolved",
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = element_with_shadow_root(&root).expect("shadow host");
    assert_eq!(
        host["children"]
            .as_array()
            .expect("visible light children")
            .len(),
        1
    );
    let assigned = host["shadowRoot"]["slots"][0]["assigned"]
        .as_array()
        .expect("assigned entries");
    assert_eq!(assigned.len(), 3, "{assigned:?}");
    assert_eq!(assigned[0]["kind"], "text");
    assert!(assigned[0].get("node").is_none(), "{assigned:?}");
    assert_eq!(assigned[1]["kind"], "element");
    assert_eq!(assigned[1]["node"], host["children"][0]["id"]);
    assert_eq!(assigned[2]["kind"], "text");
    assert!(assigned[2].get("node").is_none(), "{assigned:?}");
    assert_eq!(
        expanded_text(&host["shadowRoot"]["children"][0]),
        "Fallback evidence"
    );
}

#[test]
fn shadow_link_stylesheet_evidence_preserves_owner_order_and_readability() {
    let dir = tempfile::tempdir().expect("dir");
    write_fixture(
        dir.path(),
        &runtime_style_script(
            r#"
const host=document.createElement('div');
host.innerHTML='<span>Linked light</span>';
const root=host.attachShadow({mode:'open'});
root.innerHTML='<link rel="stylesheet" href="/shadow.css" media="screen"><slot></slot>';
window.__duiTarget=host;
"#,
        ),
    );
    fs::write(
        dir.path().join("project/dist/shadow.css"),
        ".scoped { color: rgb(8, 7, 6); }",
    )
    .expect("shadow stylesheet");
    let out = dir.path().join("out.json");
    let (response, stderr) = run_expand(dir.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "shadow-root-unresolved",
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = element_with_shadow_root(&root).expect("shadow host");
    let sheet = &host["shadowRoot"]["styleSheets"][0];
    assert_eq!(sheet["kind"], "link", "{sheet}");
    assert_eq!(
        sheet["owner"], host["shadowRoot"]["children"][0]["id"],
        "{sheet}"
    );
    assert_eq!(sheet["href"], "/shadow.css", "{sheet}");
    assert_eq!(sheet["media"], "screen", "{sheet}");
    assert_eq!(sheet["status"], "readable", "{sheet}");
    assert!(
        sheet["cssText"]
            .as_str()
            .is_some_and(|css| css.contains("rgb(8, 7, 6)")),
        "{sheet}"
    );
}

#[test]
fn missing_service_responses_do_not_contaminate_exact_shadow_tree_evidence() {
    let dir = tempfile::tempdir().expect("dir");
    write_fixture(
        dir.path(),
        &runtime_style_script(
            r#"
const host=document.createElement('div');
host.innerHTML='<span>First</span><span>Second</span>';
host.attachShadow({mode:'open'}).append(document.createElement('slot'));
window.__duiTarget=host;
fetch('/api/unanswered').then(() => {});
"#,
        ),
    );
    let out = dir.path().join("out.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_expand(
        dir.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("path"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    let raw = read_expanded(&report);
    let host = find_element_by_tag(&raw["tree"], "main").expect("mount")["children"][0].clone();
    assert_eq!(
        host["shadowBoundary"]["projection"], "default-slot",
        "{host}"
    );
    assert_eq!(host["shadowBoundary"]["assigned"], 2, "{host}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = element_with_shadow_root(&root).expect("shadow host");
    assert_eq!(host["shadowRoot"]["projection"], "default-slot");
    assert_ne!(
        response["execution"]["verification"]["reason"], "shadow-root-unresolved",
        "{response}"
    );
}

#[test]
fn shadow_content_is_preserved_as_unverified_boundary_evidence() {
    for (mode, change) in [
        ("closed", "root.textContent='private-content'"),
        ("open", "root.innerHTML='<slot name=x></slot>'"),
        ("open", "root.innerHTML='<slot>fallback</slot>'"),
        (
            "open",
            "root.innerHTML='<slot></slot><style>:host{display:none}</style>'",
        ),
        (
            "open",
            "root.innerHTML='<slot></slot>';root.adoptedStyleSheets=[new CSSStyleSheet()]",
        ),
        (
            "open",
            "root.innerHTML='<slot></slot>';host.firstChild.slot='other'",
        ),
        (
            "open",
            "root.innerHTML='<div></div>';root.firstChild.attachShadow({mode:'closed'})",
        ),
        ("open", "root.innerHTML='<span></span>'.repeat(2049)"),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_fixture(
            dir.path(),
            &runtime_style_script(&format!(
                "const host=document.createElement('div');host.innerHTML='<span>Light</span>';const root=host.attachShadow({{mode:'{mode}'}});{change};window.__duiTarget=host;"
            )),
        );
        let out = dir.path().join("out.json");
        let report = dir.path().join("report.json");
        let (response, stderr) = run_expand(
            dir.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("path"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{change}: {response} {stderr}"
        );
        assert_eq!(
            response["execution"]["verification"]["reason"], "shadow-root-unresolved",
            "{change}: {response}"
        );
        let raw = read_expanded(&report);
        let boundary = &find_element_by_tag(&raw["tree"], "main").expect("mount")["children"][0]["shadowBoundary"];
        assert_eq!(boundary["mode"], mode);
        if mode == "closed" {
            assert_eq!(boundary["projection"], "omitted");
            assert_eq!(boundary["omittedCause"], "closed");
            assert_eq!(boundary.as_object().expect("boundary").len(), 5);
            assert!(!raw.to_string().contains("private-content"));
            assert!(
                !fs::read_to_string(&out)
                    .expect("expanded")
                    .contains("private-content")
            );
        } else if change.contains("2049") {
            assert_eq!(boundary["projection"], "omitted");
            assert_eq!(boundary["omittedCause"], "truncated");
            assert_eq!(boundary["truncated"], true);
            assert!(boundary.get("children").is_none());
        } else {
            assert_eq!(boundary["projection"], "represented", "{change}");
            assert!(boundary["children"].is_array(), "{change}: {boundary}");
        }
        if change.contains("attachShadow") {
            assert_eq!(boundary["nestedHosts"], 1);
        }
        if change.contains("adoptedStyleSheets") {
            assert_eq!(boundary["adoptedSheets"], 1);
            assert_eq!(boundary["styleSheets"][0]["kind"], "adopted");
        }

        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let host = element_with_shadow_root(&root).expect("shadow host in model");
        let model_boundary = &host["shadowRoot"];
        assert_eq!(model_boundary["mode"], mode);
        assert_eq!(model_boundary["projection"], boundary["projection"]);
        assert!(
            !model_boundary
                .to_string()
                .contains("data-dui-provenance-source")
        );
        if change.contains("slot name=x") {
            assert_eq!(model_boundary["slots"][0]["name"], "x");
            let assigned = &model_boundary["slots"][0]["assigned"];
            assert!(
                assigned.is_null() || assigned.as_array().is_some_and(Vec::is_empty),
                "{assigned}"
            );
        }
        if change.contains("fallback") {
            let slot = &model_boundary["children"][0];
            assert_eq!(slot["tag"], "slot");
            assert_eq!(expanded_text(slot), "fallback");
        }
        if change.contains("<style>") {
            assert_eq!(model_boundary["styleSheets"][0]["kind"], "style");
            assert_eq!(model_boundary["styleSheets"][0]["status"], "readable");
            assert!(
                model_boundary["styleSheets"][0]["cssText"]
                    .as_str()
                    .is_some_and(|css| css.contains(":host"))
            );
        }
        if change.contains("adoptedStyleSheets") {
            assert_eq!(model_boundary["styleSheets"][0]["kind"], "adopted");
        }
        if change.contains("attachShadow") {
            assert_eq!(
                model_boundary["children"][0]["shadowRoot"]["omittedCause"], "closed",
                "{change}: {model_boundary}"
            );
        }
    }
}

#[test]
fn shadow_boundary_controls_are_consistent_on_mobile_and_desktop() {
    let dir = tempfile::tempdir().expect("dir");
    write_fixture(
        dir.path(),
        &runtime_style_script(
            r#"
const controls=document.createElement('div');
function control(name, setup) {
  const host=document.createElement('div');
  host.dataset.control=name;
  controls.appendChild(host);
  setup(host);
  return host;
}
control('exact', (host) => {
  host.innerHTML='<span>Exact light</span>';
  host.append(document.createComment('not slottable'));
  host.attachShadow({mode:'open'}).append(document.createElement('slot'));
});
control('named', (host) => {
  host.innerHTML='<span>Unnamed light</span><span slot="named">Named light</span>';
  const root=host.attachShadow({mode:'open'});
  root.innerHTML='<slot name="named"></slot><slot></slot>';
});
control('nested', (host) => {
  const root=host.attachShadow({mode:'open'});
  const inner=document.createElement('div');
  inner.innerHTML='<span>Nested light</span>';
  inner.attachShadow({mode:'open'}).append(document.createElement('slot'));
  root.appendChild(inner);
});
control('closed', (host) => {
  host.attachShadow({mode:'closed'}).textContent='closed-secret';
});
control('scoped', (host) => {
  host.innerHTML='<span class="scoped">Scoped light</span>';
  const root=host.attachShadow({mode:'open'});
  root.innerHTML='<style>.scoped { color: rgb(9, 8, 7); }</style><slot></slot><span class="scoped shadow-only-target" data-shadow-control="scoped-shadow">Shadow evidence</span>';
  const adopted=new CSSStyleSheet();
  adopted.replaceSync(':host { outline-color: rgb(4, 3, 2); }');
  root.adoptedStyleSheets=[adopted];
});
control('none', (host) => {
  host.textContent='No shadow';
});
const documentStyle=document.createElement('style');
documentStyle.textContent='.shadow-only-target { color: rgb(1, 2, 3); }';
document.head.appendChild(documentStyle);
window.__duiTarget=controls;
"#,
        ),
    );
    for (width, height) in [(390, 844), (1440, 920)] {
        let out = dir.path().join(format!("shadow-{width}.json"));
        let report = dir.path().join(format!("shadow-report-{width}.json"));
        let (response, stderr) = run_expand_with_size(
            dir.path(),
            &out,
            width,
            height,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("path"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{width}: {response} {stderr}"
        );
        assert_eq!(
            response["execution"]["verification"]["reason"], "shadow-root-unresolved",
            "{width}: {response}"
        );
        let raw = read_expanded(&report);
        let document_sheets = raw["stylesheets"].to_string();
        assert!(
            !document_sheets.contains("rgb(9, 8, 7)"),
            "{width}: {document_sheets}"
        );
        assert!(
            !document_sheets.contains(":host"),
            "{width}: {document_sheets}"
        );

        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let exact = element_with_literal_prop(&root, "data-control", "exact").expect("exact host");
        assert_eq!(exact["shadowRoot"]["projection"], "default-slot", "{width}");
        let exact_light_ids = exact["children"]
            .as_array()
            .expect("exact light children")
            .iter()
            .map(|child| child["id"].clone())
            .collect::<Vec<_>>();
        let exact_assigned = exact["shadowRoot"]["slots"][0]["assigned"]
            .as_array()
            .expect("exact assignments")
            .iter()
            .map(|assigned| assigned["node"].clone())
            .collect::<Vec<_>>();
        assert_eq!(exact_assigned, exact_light_ids, "{width}");

        let named = element_with_literal_prop(&root, "data-control", "named").expect("named host");
        assert_eq!(named["shadowRoot"]["projection"], "represented", "{width}");
        let slots = named["shadowRoot"]["slots"]
            .as_array()
            .expect("slot records");
        assert_eq!(slots.len(), 2, "{width}: {slots:?}");
        assert_eq!(slots[0]["name"], "named", "{width}");
        assert_eq!(slots[1]["name"], "", "{width}");
        assert_eq!(
            slots[0]["assigned"][0]["node"], named["children"][1]["id"],
            "{width}"
        );
        assert_eq!(
            slots[1]["assigned"][0]["node"], named["children"][0]["id"],
            "{width}"
        );

        let nested =
            element_with_literal_prop(&root, "data-control", "nested").expect("nested host");
        assert_eq!(nested["shadowRoot"]["projection"], "represented", "{width}");
        assert_eq!(
            nested["shadowRoot"]["children"][0]["shadowRoot"]["projection"], "default-slot",
            "{width}: {}",
            nested["shadowRoot"]
        );
        assert_eq!(
            nested["shadowRoot"]["children"][0]["shadowRoot"]["slots"][0]["assigned"][0]["node"],
            nested["shadowRoot"]["children"][0]["children"][0]["id"],
            "{width}: {}",
            nested["shadowRoot"]
        );

        let closed =
            element_with_literal_prop(&root, "data-control", "closed").expect("closed host");
        assert_eq!(closed["shadowRoot"]["projection"], "omitted", "{width}");
        assert_eq!(closed["shadowRoot"]["omittedCause"], "closed", "{width}");
        assert!(closed["shadowRoot"].get("children").is_none(), "{width}");

        let scoped =
            element_with_literal_prop(&root, "data-control", "scoped").expect("scoped host");
        assert_eq!(scoped["shadowRoot"]["projection"], "represented", "{width}");
        let sheets = scoped["shadowRoot"]["styleSheets"]
            .as_array()
            .expect("scoped sheets");
        assert_eq!(sheets[0]["kind"], "style", "{width}: {sheets:?}");
        assert_eq!(sheets[1]["kind"], "adopted", "{width}: {sheets:?}");
        assert_eq!(
            sheets[0]["owner"], scoped["shadowRoot"]["children"][0]["id"],
            "{width}"
        );
        assert!(
            sheets[0]["cssText"]
                .as_str()
                .is_some_and(|css| css.contains("rgb(9, 8, 7)")),
            "{width}"
        );
        assert!(
            sheets[1]["cssText"]
                .as_str()
                .is_some_and(|css| css.contains(":host")),
            "{width}"
        );
        let light_scoped = &scoped["children"][0];
        assert!(
            style_entries(light_scoped, "color").is_empty(),
            "{width}: {light_scoped}"
        );
        let shadow_target = element_with_literal_prop_including_shadow(
            scoped,
            "data-shadow-control",
            "scoped-shadow",
        )
        .expect("shadow target");
        assert!(
            style_entries(shadow_target, "color").is_empty(),
            "{width}: {shadow_target}"
        );

        let none = element_with_literal_prop(&root, "data-control", "none").expect("ordinary host");
        assert!(
            none.get("shadowRoot").is_none() || none["shadowRoot"].is_null(),
            "{width}"
        );
        let expanded = fs::read_to_string(&out).expect("expanded");
        assert!(!expanded.contains("closed-secret"), "{width}");
    }
}

#[test]
fn only_an_empty_clipped_live_region_can_be_omitted_from_an_empty_host() {
    for (change, expected) in [
        ("", "executed"),
        ("region.textContent='Saved'", "execution-failed"),
        ("region.style.clip='auto'", "execution-failed"),
        ("region.style.position='relative'", "execution-failed"),
        ("region.style.transform='scale(2)'", "execution-failed"),
        ("region.style.paddingLeft='5px'", "execution-failed"),
        ("host.textContent='Unassigned'", "execution-failed"),
        ("region.setAttribute('tabindex','0')", "execution-failed"),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_fixture(
            dir.path(),
            &runtime_style_script(&format!(
                r#"
            const host=document.createElement('section');
            const root=host.attachShadow({{mode:'open'}});
            const region=document.createElement('span');
            region.setAttribute('role','status');
            region.setAttribute('aria-live','polite');
            region.id='private-identifier';
            region.style.cssText='clip:rect(0px, 0px, 0px, 0px); width:1px; height:1px; margin:-1px; padding:0; border:0; overflow:hidden; position:absolute';
            root.append(region);
            {change};
            window.__duiTarget=host;
        "#
            )),
        );
        let report = dir.path().join("report.json");
        let (response, stderr) = run_expand(
            dir.path(),
            &dir.path().join("out.json"),
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("path"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{change}: {response} {stderr}"
        );
        let raw = read_expanded(&report);
        let host = find_element_by_tag(&raw["tree"], "section").expect("host");
        if expected == "executed" {
            assert_eq!(host["shadowBoundary"]["projection"], "empty-live-region");
            assert_eq!(host["shadowBoundary"]["region"]["live"], "polite");
            assert!(
                response["execution"].get("verification").is_none()
                    || response["execution"]["verification"].is_null(),
                "{change}: {response}"
            );
        } else {
            assert_eq!(host["shadowBoundary"]["projection"], "represented");
            assert_eq!(
                response["execution"]["verification"]["reason"], "shadow-root-unresolved",
                "{change}: {response}"
            );
        }
    }
}

#[test]
fn transient_shadow_content_cannot_borrow_a_settled_light_child_box() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}div{height:20px;width:75px}</style></head><body><main><div></div></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
const light = host.firstChild;
const root = host.attachShadow({mode:'open'});
root.textContent='No slot yet';
host.dataset.borrowed=String(light.getBoundingClientRect().width === 75);
root.replaceChildren(document.createElement('slot'));
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(
        document.contains("data-borrowed=\"false\""),
        "{document} {response} {stderr}"
    );
}

#[test]
fn shadow_projection_is_bound_to_the_selected_virtual_time() {
    let dir = tempfile::tempdir().expect("dir");
    write_fixture(
        dir.path(),
        &runtime_style_script(
            r#"
        const host=document.createElement('div');
        host.innerHTML='First<span>Second</span>';
        const root=host.attachShadow({mode:'open'});
        root.append(document.createElement('slot'));
        setTimeout(()=>root.textContent='Different',3000);
        window.__duiTarget=host;
    "#,
        ),
    );
    for (time, expected) in [("500", "executed"), ("3000", "executed")] {
        let out = dir.path().join(format!("time-{time}.json"));
        let (response, stderr) =
            run_expand(dir.path(), &out, &["--execute", "--execute-time-ms", time]);
        assert_eq!(
            response["execution"]["status"], expected,
            "{time} {response} {stderr}"
        );
        if time == "500" {
            let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
            assert_eq!(
                expanded_text(find_element_by_tag(&tree, "main").expect("main")),
                "FirstSecond"
            );
            assert!(
                response["execution"].get("verification").is_none()
                    || response["execution"]["verification"].is_null(),
                "{response}"
            );
        } else {
            assert_eq!(
                response["execution"]["verification"]["reason"], "shadow-root-unresolved",
                "{response}"
            );
        }
    }
}

#[test]
fn static_document_closed_shadow_on_shipped_host_is_not_light_dom_evidence() {
    let dir = tempfile::tempdir().expect("dir");
    write_static_fixture(
        dir.path(),
        "document.body.attachShadow({mode:'closed'}).textContent='replacement'",
        r#"<script src="./site.js"></script>"#,
    );
    let (response, stderr) =
        run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "shadow-root-unresolved",
        "{response}"
    );
}

#[test]
fn static_document_scripts_that_add_elements_fail_closed() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        "const added = document.createElement('section'); added.textContent = 'runtime addition'; document.body.appendChild(added);",
        r#"<script src="./site.js"></script>"#,
    );
    let out = directory.path().join("static-addition.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("only mutate the shipped markup")),
        "{}",
        response["execution"]["reason"]
    );
}

#[test]
fn static_document_executes_inline_scripts_with_javascript_mime_types() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        "// the external file is unused by this inline-script fixture",
        r#"<script type="application/javascript">document.querySelector('#tab').textContent = 'Inline MIME script executed';</script>"#,
    );
    let out = directory.path().join("static-inline-mime.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(
        expanded.contains("Inline MIME script executed"),
        "{expanded}"
    );
}

#[test]
fn static_document_executes_inline_scripts_without_a_javascript_file() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        "// removed before execution",
        r#"<script>document.querySelector('#tab').textContent = 'Inline-only static document';</script>"#,
    );
    fs::remove_file(directory.path().join("static-project/site.js")).expect("remove unused script");
    let out = directory.path().join("static-inline-only.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(
        expanded.contains("Inline-only static document"),
        "{expanded}"
    );
}

#[test]
fn static_document_nomodule_classic_scripts_do_not_execute() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        "// modern engines do not execute nomodule scripts",
        r#"<script nomodule>document.querySelector('#tab').textContent = 'Executed nomodule script';</script><script src="./site.js"></script>"#,
    );
    let out = directory.path().join("static-nomodule.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "tab").as_deref(),
        Some("Static"),
        "{expanded}"
    );
}

#[test]
fn static_document_changed_inline_style_does_not_copy_stale_evidence() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        "document.querySelector('#tab').style.marginTop = '25px';",
        r#"<script src="./site.js"></script>"#,
    );
    let out = directory.path().join("static-changed-inline-style.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(
        !expanded.contains("margin-top: 10px"),
        "stale source inline evidence must not survive the runtime change: {expanded}"
    );
}

#[test]
fn static_document_classic_scripts_share_global_lexical_bindings() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        "let sharedStaticValue = 'shared across classic scripts';",
        r#"<script src="./site.js"></script><script>document.querySelector('#tab').textContent = sharedStaticValue;</script>"#,
    );
    let out = directory.path().join("static-shared-lexical.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(
        expanded.contains("shared across classic scripts"),
        "{expanded}"
    );
}

fn script_record(
    root: &Path,
    url: &str,
    code: &[u8],
) -> (std::path::PathBuf, std::path::PathBuf, Value) {
    use sha2::{Digest, Sha256};
    let project = root.join("static-project");
    let folder = project.join("dui-scripts");
    fs::create_dir_all(&folder).expect("archive");
    let html = fs::read(project.join("index.html")).expect("html");
    let html_hash = format!("{:x}", Sha256::digest(&html));
    let digest = format!("{:x}", Sha256::digest(code));
    let file = folder.join(format!("{digest}.js"));
    let manifest = folder.join(format!("{html_hash}.json"));
    let value = serde_json::json!({
        "version":1, "htmlSha256":html_hash, "responses":[{
            "url":url, "finalUrl":url, "sha256":digest, "status":200, "redirected":false,
            "contentType":"application/javascript; charset=utf-8", "accessControlAllowOrigin":"*"
        }]
    });
    fs::write(&file, code).expect("js");
    fs::write(&manifest, value.to_string()).expect("record");
    (manifest, file, value)
}

#[test]
fn static_document_recorded_scripts_keep_order_and_revalidate_bytes() {
    use base64::Engine;
    use sha2::{Digest, Sha384};
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let url = "https://assets.invalid/lib.js?v=2";
    let code = b"window.order += document.currentScript.src.endsWith('?v=2') ? 'B' : 'wrong';";
    let sri = base64::engine::general_purpose::STANDARD.encode(Sha384::digest(code));
    let scripts = format!(
        r#"<script>window.order='A'</script><script crossorigin="anonymous" integrity="sha384-{sri}" src="{url}"></script><script src="./site.js"></script>"#
    );
    write_static_fixture(
        root,
        "document.querySelector('#tab').textContent=window.order+'C';",
        &scripts,
    );
    let (manifest, file, record) = script_record(root, url, code);
    let out = root.join("screen.json");
    let report = root.join("execution.json");
    let (response, stderr) = run_static_expand(
        root,
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "tab").as_deref(),
        Some("ABC")
    );
    let raw = read_expanded(&report);
    let hit = raw["network"]["answered"]
        .as_array()
        .expect("answered")
        .iter()
        .find(|r| r["source"] == "recorded-script")
        .expect("recorded response");
    assert_eq!(hit["url"], url);
    assert_eq!(hit["sha256"], record["responses"][0]["sha256"]);
    let run = || run_static_expand(root, &out, &["--execute"]).0["execution"]["status"].clone();
    assert_eq!(run(), "executed");
    fs::write(&file, vec![b' '; code.len()]).expect("replace");
    assert_eq!(run(), "execution-failed");
    fs::write(&file, code).expect("restore");
    assert_eq!(run(), "executed");
    fs::write(&manifest, "{}").expect("remove proof");
    assert_eq!(run(), "execution-failed");
}

#[test]
fn static_document_recorded_scripts_require_exact_public_anonymous_inputs() {
    let url = "https://assets.invalid/lib.js";
    for (name, attr, field, invalid) in [
        (
            "integrity",
            r#"integrity="sha384-mismatch""#,
            "",
            Value::Null,
        ),
        ("order", "async", "", Value::Null),
        ("defer", "defer", "", Value::Null),
        ("mime", "", "contentType", Value::from("text/html")),
        (
            "origin",
            "",
            "accessControlAllowOrigin",
            Value::from("https://elsewhere.invalid"),
        ),
        (
            "query",
            "",
            "url",
            Value::from("https://assets.invalid/lib.js?q"),
        ),
        (
            "destination",
            "",
            "finalUrl",
            Value::from("https://other.invalid/lib.js"),
        ),
        ("redirect", "", "redirected", Value::Bool(true)),
        ("status", "", "status", Value::from(404)),
        ("path", "", "sha256", Value::from("../site")),
        ("oversized", "", "", Value::Null),
        ("unmatched", "", "", Value::Null),
        ("duplicate", "", "", Value::Null),
        ("credentials", "", "", Value::Null),
        ("html", "", "", Value::Null),
        ("missing", "", "", Value::Null),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let cors = if name == "credentials" {
            "use-credentials"
        } else {
            "anonymous"
        };
        let scripts = format!(
            r#"<script>throw Error("must not execute partial inputs")</script><script crossorigin="{cors}" {attr} src="{url}"></script>"#
        );
        write_static_fixture(root, "", &scripts);
        let (manifest, file, mut record) = script_record(root, url, b"throw Error('unexpected');");
        if !field.is_empty() {
            record["responses"][0][field] = invalid;
        }
        if name == "duplicate" {
            let duplicate = record["responses"][0].clone();
            record["responses"]
                .as_array_mut()
                .expect("responses")
                .push(duplicate);
        }
        if name == "html" {
            record["htmlSha256"] = Value::from("wrong");
        }
        if name == "oversized" {
            fs::File::create(&file)
                .expect("create")
                .set_len(2 * 1024 * 1024 + 1)
                .expect("size");
        }
        if name == "unmatched" {
            record["responses"][0]["url"] = Value::from("https://assets.invalid/lib.js?other");
            record["responses"][0]["finalUrl"] = record["responses"][0]["url"].clone();
        }
        if name == "missing" {
            fs::remove_file(file).expect("remove body");
        }
        fs::write(manifest, record.to_string()).expect("record");
        let report = root.join("report.json");
        let (response, stderr) = run_static_expand(
            root,
            &root.join("out.json"),
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{name}: {response} {stderr}"
        );
        assert_eq!(
            response["execution"]["fallback"], "static-labelled",
            "{name}"
        );
        if report.exists() {
            let raw = read_expanded(&report);
            assert_eq!(raw["errors"], serde_json::json!([]), "{name}");
            assert_eq!(
                raw["documentScripts"]["failures"][0]["type"], "external-script-unavailable",
                "{name}: {}",
                raw["documentScripts"]
            );
        }
    }
}

#[test]
fn static_document_recorded_scripts_never_follow_mutated_requests() {
    let url = "https://assets.invalid/lib.js";
    for change in [
        "s.remove()",
        "s.src='./site.js'",
        "s.crossOrigin='use-credentials'",
        "s.removeAttribute('integrity')",
    ] {
        use base64::Engine;
        use sha2::{Digest, Sha256};
        let root = tempfile::tempdir().expect("directory");
        let code = b"window.changed=true";
        let digest = base64::engine::general_purpose::STANDARD.encode(Sha256::digest(code));
        let tags = format!(
            r#"<script>const s=document.querySelector('#external');{change}</script><script id="external" src="{url}" crossorigin="anonymous" integrity="sha256-{digest}"></script>"#
        );
        write_static_fixture(root.path(), "throw Error('substituted')", &tags);
        script_record(root.path(), url, code);
        let report = root.path().join("report.json");
        let (response, stderr) = run_static_expand(
            root.path(),
            &root.path().join("out.json"),
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{change}: {response} {stderr}"
        );
        let raw = read_expanded(&report);
        assert_eq!(
            raw["documentScripts"]["executedExternalScriptCount"], 0,
            "{change}"
        );
        assert_eq!(raw["errors"], serde_json::json!([]), "{change}");
    }
}

#[test]
fn static_document_script_blockers_are_structured_redacted_and_do_not_change_order() {
    for (scripts, expected) in [
        (
            r#"<script async src="https://other.invalid/secret.js"></script><script defer src="absent.js"></script><script type="importmap">{}</script>"#,
            serde_json::json!([
                "script-file",
                "script-import-map",
                "script-order",
                "script-origin"
            ]),
        ),
        (
            r#"<script src="/private; script src is outside the document origin: fake"></script><script src="/missing.js"></script>"#,
            serde_json::json!(["script-file"]),
        ),
        (
            r#"<script async src="https://elsewhere.invalid/private"></script>"#,
            serde_json::json!(["script-order", "script-origin"]),
        ),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        write_static_fixture(dir.path(), "throw Error('must not run')", scripts);
        let (response, stderr) =
            run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{response} {stderr}"
        );
        assert_eq!(response["execution"]["fallback"], "static-labelled");
        assert_eq!(
            response["execution"]["evidence"]["scriptBlockers"], expected,
            "{response}"
        );
        assert_eq!(
            response["execution"]["evidence"]["primaryScriptBlocker"],
            if scripts.contains("async") {
                "script-order"
            } else {
                "script-file"
            }
        );
        if scripts.contains("async") {
            assert!(response["execution"]["reason"].as_str().is_some_and(|r| r.starts_with("execution-input-missing: static document script evidence is unsupported: an asynchronous")));
        }
    }
}

#[test]
fn static_document_sync_classics_observe_readiness_and_apply_load_styles_once() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    write_static_fixture(
        root,
        r#"const phases = [document.readyState];
           document.currentScript.onload = () => phases.push("external");
           Promise.resolve().then(() => phases.push("micro"));
           document.addEventListener("DOMContentLoaded", () => phases.push(document.readyState));
           window.addEventListener("load", () => {
             phases.push(document.readyState);
             const tab = document.getElementById("tab");
             tab.style.display = "none";
             tab.textContent = phases.join("/");
           });"#,
        r#"<style>#tab { display: flex }</style>
           <script src="site.js"></script><script>phases.push("inline")</script>"#,
    );
    let out = root.join("out.json");
    let (response, stderr) = run_static_expand(root, &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    let expanded = fs::read_to_string(&out).expect("model");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "tab").as_deref(),
        Some("loading/micro/external/inline/interactive/complete")
    );
    let tree = expanded_root(&out, "index.html#document");
    let tab = element_with_id(&tree, "tab").expect("load target");
    let display = style_entries(tab, "display");
    assert_eq!(display.len(), 1);
    assert_eq!(display[0]["value"]["value"], "none", "{display:?}");
    assert_eq!(display[0]["from"]["syntax"], "inline");
}

#[test]
fn static_document_sync_microtask_cannot_change_a_pending_script() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    write_static_fixture(
        root,
        "document.title='stale'",
        r#"<script>
         Promise.resolve().then(()=>document.getElementById('next').removeAttribute('src'));
       </script><script id="next" src="site.js"></script>"#,
    );
    let (response, stderr) = run_static_expand(root, &root.join("out.json"), &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response} {stderr}"
    );
}

#[test]
fn static_document_deferred_classics_follow_sync_scripts_and_precede_readiness() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    write_static_fixture(
        root,
        r#"log.push(document.currentScript.id,document.readyState);
           Promise.resolve().then(()=>Promise.resolve()).then(()=>log.push('micro'));"#,
        r#"<script defer src="site.js" id="first"></script>
           <script async defer>const log=[document.readyState];</script>
           <script defer src="second.js" id="second"></script>
           <script>
             log.push('sync');
             document.addEventListener('readystatechange',()=>log.push(document.readyState));
             document.addEventListener('DOMContentLoaded',()=>log.push('dom'));
             window.addEventListener('load',()=>document.getElementById('tab').textContent=log.join('/'));
           </script>"#,
    );
    fs::write(root.join("static-project/second.js"),
        "log.push(document.currentScript.id); document.currentScript.onload=()=>log.push('loaded');").expect("second script");
    let out = root.join("out.json");
    let report = root.join("report.json");
    let (response, stderr) = run_static_expand(
        root,
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("path"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    let expanded = fs::read_to_string(out).expect("expanded");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "tab").as_deref(),
        Some("loading/sync/interactive/first/interactive/micro/second/loaded/dom/complete")
    );
    let evidence = &read_expanded(&report)["documentScripts"];
    assert_eq!(evidence["executedDeferredScriptCount"], 2);
    assert_eq!(evidence["executedExternalScriptCount"], 2);
    assert_eq!(evidence["executedInlineScriptCount"], 2);
}

#[test]
fn static_document_deferred_classic_integrity_tracks_the_bytes_across_cache_hits() {
    use base64::Engine;
    use sha2::{Digest, Sha256};

    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    let code = "document.getElementById('tab').textContent='checked'";
    let digest = base64::engine::general_purpose::STANDARD.encode(Sha256::digest(code));
    write_static_fixture(
        root,
        code,
        &format!(r#"<script defer src="site.js" integrity="sha256-{digest}"></script>"#),
    );
    let out = root.join("out.json");
    let run = || run_static_expand(root, &out, &["--execute"]).0["execution"]["status"].clone();
    assert_eq!(run(), "executed");
    assert_eq!(run(), "executed");
    fs::write(root.join("static-project/site.js"), format!("{code};")).expect("change bytes");
    assert_eq!(run(), "execution-failed");
}

#[test]
fn static_document_deferred_classics_reject_ambiguous_or_changed_inputs() {
    for markup in [
        r#"<script async defer src="site.js"></script>"#,
        r#"<script>document.querySelector('#s').defer=true</script><script id="s" src="site.js"></script>"#,
        r#"<script defer src="site.js"></script><script async src="site.js"></script>"#,
        r#"<script type="module"></script><script defer src="site.js"></script>"#,
        r#"<script defer src="https://example.invalid/site.js"></script>"#,
        r#"<script defer src="missing.js"></script>"#,
        r#"<script defer src="site.js" integrity="sha256-YQ=="></script>"#,
        r#"<script defer src="site.js" charset="windows-1252"></script>"#,
        r#"<script id="s" defer src="site.js"></script><script>document.querySelector('#s').removeAttribute('defer')</script>"#,
        r#"<script id="s" defer src="site.js"></script><script>Promise.resolve().then(()=>document.querySelector('#s').src='other.js')</script>"#,
        r#"<script id="s" defer src="site.js"></script><script>document.querySelector('#s').remove()</script>"#,
    ] {
        let dir = tempfile::tempdir().expect("fixture");
        write_static_fixture(
            dir.path(),
            "document.querySelector('#tab').textContent='unexpected';",
            markup,
        );
        let (response, stderr) =
            run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{markup} {response} {stderr}"
        );
        assert_eq!(
            response["execution"]["fallback"], "static-labelled",
            "{markup}"
        );
    }
}

#[test]
fn timeout_marks_execution_failed_and_static_fallback_is_labelled() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), "while (true) {}");
    let out = directory.path().join("fallback.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execute-timeout-ms", "150"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.starts_with("timeout-exceeded: cpu time")),
        "{}",
        response["execution"]["reason"]
    );
    // A spent work budget is labelled as a resource limit, never read as a model change.
    assert_eq!(response["execution"]["resourceLimit"], "cpu-time");
    assert_eq!(response["execution"]["fallback"], "static-labelled");
    let bytes = fs::read(out).expect("fallback output");
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("execution-failed"));
    assert!(text.contains("static expansion used as the labelled fallback"));
    assert!(!text.contains("data-dui-provenance"));
}

/// `script`, then a block of the worker thread that uses no CPU, the way a loaded machine or
/// a cold disk stalls it. The block comes last so the script's own source positions do not
/// move.
fn stalled(milliseconds: u32, script: &str) -> String {
    format!(
        "{script}\nAtomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, {milliseconds});\n"
    )
}

#[test]
fn a_stalled_worker_inside_its_cpu_budget_still_executes() {
    // Before #948 the limit was wall-clock time: this worker spends 2.5 s of wall clock per
    // run, past a 2 s budget, while using far less CPU. It must complete, with the same
    // model an unstalled run gives.
    let budget = ["--execute", "--execute-timeout-ms", "2000"];
    let stalled_dir = tempfile::tempdir().expect("tempdir");
    write_fixture(stalled_dir.path(), &stalled(2500, successful_script()));
    let stalled_out = stalled_dir.path().join("stalled.json");
    let (response, stderr) = run_expand(stalled_dir.path(), &stalled_out, &budget);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{}",
        response["execution"]
    );
    assert!(response["execution"].get("resourceLimit").is_none());
    let evidence = &response["execution"]["evidence"];
    let cpu = evidence["cpuMs"]
        .as_u64()
        .expect("worker cpu time evidence");
    assert!(cpu < 2000, "cpu {cpu} ms is inside the budget");
    assert!(
        evidence["wallMs"]
            .as_f64()
            .is_some_and(|wall| wall >= 2500.0),
        "the worker really stalled: {evidence}"
    );

    let plain_dir = tempfile::tempdir().expect("tempdir");
    write_fixture(plain_dir.path(), successful_script());
    let plain_out = plain_dir.path().join("plain.json");
    let (plain, stderr) = run_expand(plain_dir.path(), &plain_out, &budget);
    assert_eq!(plain["execution"]["status"], "executed", "{stderr} {plain}");
    let tree = |path: &Path| {
        let mut model: Value =
            serde_json::from_slice(&fs::read(path).expect("model")).expect("json");
        model["components"].take()
    };
    assert_eq!(tree(&stalled_out), tree(&plain_out));
}

#[test]
fn a_worker_that_never_progresses_hits_the_labelled_wall_clock_backstop() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &stalled(600_000, successful_script()));
    let out = directory.path().join("blocked.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execute-timeout-ms", "1500"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert_eq!(response["execution"]["resourceLimit"], "wall-clock");
    assert!(
        response["execution"]["reason"].as_str().is_some_and(
            |reason| reason.starts_with("timeout-exceeded: wall-clock backstop 9000 ms")
        ),
        "{}",
        response["execution"]["reason"]
    );
}

#[test]
fn memory_cap_marks_execution_failed_and_static_fallback_is_labelled() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        "globalThis.keep=[]; for (let i=0;i<24;i+=1) { const bytes=new Uint8Array(8*1024*1024); bytes.fill(1); keep.push(bytes); }",
    );
    let out = directory.path().join("memory-fallback.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execute-memory-mb", "192"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("memory-cap-exceeded")),
        "the worker memory checkpoint must report the measured heap and the cap: {}",
        response["execution"]["reason"]
    );
    assert_eq!(response["execution"]["resourceLimit"], "memory");
    let bytes = fs::read(out).expect("fallback output");
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("execution-failed"));
}

#[test]
fn memory_cap_reclaims_temporary_external_buffers_before_the_verdict() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
        (() => {
            const scratch = new Uint8Array(128 * 1024 * 1024);
            scratch[0] = 17;
            const main = document.createElement('main');
            main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
            main.textContent = String(scratch[0]);
            document.getElementById('root').appendChild(main);
        })();
        "#,
    );
    let out = directory.path().join("released.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execute-memory-mb", "128"],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
}

#[test]
fn memory_cap_decision_is_deterministic_for_the_same_input() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        "globalThis.keep=[]; for (let i=0;i<24;i+=1) { const bytes=new Uint8Array(8*1024*1024); bytes.fill(1); keep.push(bytes); }",
    );
    let mut decisions = Vec::new();
    for _ in 0..2 {
        let out = directory.path().join("memory-determinism.json");
        let (response, stderr) = run_expand(
            directory.path(),
            &out,
            &["--execute", "--execute-memory-mb", "192"],
        );
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        let reason = response["execution"]["reason"]
            .as_str()
            .expect("memory reason");
        assert!(
            reason.contains("heap+external ")
                && reason.contains(" bytes exceeds 201326592 bytes")
                && reason.contains("checkpoint module-evaluated"),
            "memory failure must name the measured heap+external bytes, cap, and fixed checkpoint: {reason}"
        );
        decisions.push((
            response["execution"]["status"].clone(),
            response["execution"]["resourceLimit"].clone(),
            reason.starts_with("memory-cap-exceeded:"),
        ));
    }
    assert_eq!(
        decisions[0], decisions[1],
        "same input changed the memory-cap decision"
    );
}

#[test]
fn executed_images_above_the_individual_asset_bound_are_not_materialized() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        "const main=document.createElement('main'); main.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard'); const img=document.createElement('img'); img.setAttribute('src','/big.png'); img.setAttribute('alt','too large'); main.appendChild(img); document.body.appendChild(main);",
    );
    let mut big_png = base64_png();
    big_png.resize(8 * 1024 * 1024 + 1, 0);
    fs::write(directory.path().join("project/big.png"), big_png).expect("large image");
    let out = directory.path().join("bounded-executed.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let text = expanded.to_string();
    assert!(text.contains("too large"), "{text}");
    assert!(
        !text.contains("\"assetSrc\""),
        "an image over 8 MiB must stay unmaterialized: {text}"
    );
}

fn report_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("execution report")).expect("report json")
}

fn run_execute_with_report(root: &Path, out: &Path, report: &Path) -> (Value, String) {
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

fn query_container_report(container: &str, css: &str) -> Value {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
const sheet = document.createElement('style');
sheet.textContent = '.panel{display:flex}CONTAINER.item{box-sizing:border-box;display:flex;width:24px;height:18px;flex-shrink:0;padding:2px;border:1px solid}EXTRA';
document.head.appendChild(sheet);
const panel = document.createElement('main');
panel.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
panel.className = 'panel';
panel.innerHTML = '<div class="item"></div><div class="automatic"></div>';
document.body.appendChild(panel);
const item = panel.firstElementChild;
void item.offsetWidth;
void item.offsetHeight;
void item.getBoundingClientRect();
void item.getClientRects();
void item.offsetTop;
void item.scrollWidth;
void item.clientWidth;
void panel.lastElementChild.offsetWidth;
new ResizeObserver(([entry]) => {
  panel.setAttribute('data-observed', String(entry.contentRect.width));
}).observe(item);
"#.replace("CONTAINER", container).replace("EXTRA", css);
    write_fixture(directory.path(), &script);
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
    let report = report_json(&report);
    assert_eq!(report["layoutBridge"]["converged"], true);
    report
}

#[test]
fn query_container_fixed_item_proves_geometry_when_container_rules_are_decided() {
    let report = query_container_report(
        ".panel{container:panel/inline-size}",
        "@container panel (width > 10px){:is(.unused > *, .absent){width:30px}}",
    );
    let last = report["layoutBridge"]["rounds"]
        .as_array()
        .expect("rounds")
        .last()
        .expect("round");
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert_eq!(last["sizeOnlyBoxes"], 0, "{reads:?}");
    assert!(
        last["unresolvedMeasurementEvidence"]
            .as_array()
            .expect("evidence")
            .iter()
            .all(|entry| entry["sizeOnly"] != true),
        "{reads:?}"
    );
    assert_eq!(reads[0]["answer"], 24);
    assert_eq!(reads[1]["answer"], 18);
    for read in [&reads[2], &reads[3]] {
        assert_eq!(read["status"], "known", "{read}");
        assert_eq!(read["answer"]["x"], 8, "{read}");
        assert_eq!(read["answer"]["y"], 8, "{read}");
        assert_eq!(read["answer"]["width"], 24, "{read}");
        assert_eq!(read["answer"]["height"], 18, "{read}");
    }
    assert_eq!(reads[4]["status"], "unknown", "{reads:?}");
    for read in &reads[5..8] {
        assert_eq!(read["status"], "known", "{read}");
    }
    assert_eq!(reads[5]["answer"], 22);
    assert_eq!(reads[6]["answer"], 22);
    assert_eq!(reads[7]["answer"], 0);
    let resize = reads
        .iter()
        .find(|r| r["api"] == "ResizeObserver")
        .expect("observer");
    assert_eq!(resize["answer"]["width"], 18);
    assert_eq!(resize["answer"]["height"], 12);
    assert_eq!(report["measurementReads"]["pendingResizes"], 0);
}

#[test]
fn query_container_sibling_keeps_position_uncertain_but_not_a_fixed_size() {
    let report = query_container_report(".automatic{container-type:inline-size}", "");
    let reads = &report["measurementReads"]["reads"];
    assert_eq!(reads[0]["answer"], 24, "{reads}");
    assert_eq!(reads[1]["answer"], 18);
    assert_eq!(reads[2]["status"], "unknown");
    assert_eq!(reads[7]["status"], "unknown");
}

#[test]
fn query_container_measurement_proof_separates_geometry_from_uncertainty() {
    for (css, border_width, content_width) in [
        (".item{width:auto}", 6.0, 0.0),
        (".item{width:23.5px}", 23.5, 17.5),
        (".item{width:var(--missing)}", 6.0, 0.0),
        (".item{flex-grow:1}", 374.0, 368.0),
        (".item{width:50%}", 187.0, 181.0),
        (".item{flex-shrink:1}", 24.0, 18.0),
        (".item{padding:5%}", 39.4, 0.0),
    ] {
        let report = query_container_report(".panel{container:panel/inline-size}", css);
        let reads = report["measurementReads"]["reads"]
            .as_array()
            .expect("reads")
            .clone();
        for (index, read) in reads.iter().enumerate() {
            if index == 4 {
                assert_eq!(read["status"], "unknown", "{css}: {read}");
            } else {
                assert_eq!(read["status"], "known", "{css}: {read}");
            }
        }
        for read in [&reads[2], &reads[3]] {
            let width = read["answer"]["width"].as_f64().expect("rect width");
            assert!(
                (width - border_width).abs() < 0.001,
                "{css}: expected {border_width}, got {width} in {read}"
            );
            assert_eq!(read["answer"]["x"], 8, "{css}: {read}");
            assert_eq!(read["answer"]["y"], 8, "{css}: {read}");
        }
        let resize = reads
            .iter()
            .find(|read| read["api"] == "ResizeObserver")
            .expect("observer");
        let resize_width = resize["answer"]["width"].as_f64().expect("resize width");
        assert!(
            (resize_width - content_width).abs() < 0.001,
            "{css}: expected content width {content_width}, got {resize_width} in {resize}"
        );
        assert_eq!(
            report["measurementReads"]["pendingResizes"], 0,
            "{css}: {reads:?}"
        );
    }

    for css in [
        ".panel{content-visibility:auto}",
        ".automatic{content-visibility:auto}",
        ".panel{container-type:size}",
    ] {
        let report = query_container_report(".panel{container:panel/inline-size}", css);
        let reads = &report["measurementReads"]["reads"];
        assert!(
            reads
                .as_array()
                .expect("reads")
                .iter()
                .all(|read| read["status"] == "unknown"),
            "{css}: {reads}"
        );
        assert_eq!(
            report["measurementReads"]["pendingResizes"], 1,
            "{css}: {reads}"
        );
    }

    for (css, width, height, content_width, content_height) in [
        (
            "@container panel (min-width:10px){:is(.absent, .item){width:20px}}",
            20.0,
            18.0,
            14.0,
            12.0,
        ),
        (
            "@container (min-width:10px){:not(.absent){height:40px}}",
            24.0,
            40.0,
            18.0,
            34.0,
        ),
        (
            "@container panel (min-width:10px){@container (min-width:20px){.item{height:40px}}}",
            24.0,
            40.0,
            18.0,
            34.0,
        ),
    ] {
        let report = query_container_report(".panel{container:panel/inline-size}", css);
        let reads = report["measurementReads"]["reads"]
            .as_array()
            .expect("reads")
            .clone();
        assert_eq!(reads[0]["answer"].as_f64(), Some(width), "{css}: {reads:?}");
        assert_eq!(
            reads[1]["answer"].as_f64(),
            Some(height),
            "{css}: {reads:?}"
        );
        for read in [&reads[2], &reads[3]] {
            assert_eq!(read["status"], "known", "{css}: {read}");
            assert_eq!(read["answer"]["x"], 8, "{css}: {read}");
            assert_eq!(read["answer"]["y"], 8, "{css}: {read}");
            assert_eq!(
                read["answer"]["width"].as_f64(),
                Some(width),
                "{css}: {read}"
            );
        }
        assert_eq!(reads[4]["status"], "unknown", "{css}: {reads:?}");
        for read in &reads[5..8] {
            assert_eq!(read["status"], "known", "{css}: {read}");
        }
        let resize = reads
            .iter()
            .find(|read| read["api"] == "ResizeObserver")
            .expect("observer");
        assert_eq!(
            resize["answer"]["width"].as_f64(),
            Some(content_width),
            "{css}: {resize}"
        );
        assert_eq!(
            resize["answer"]["height"].as_f64(),
            Some(content_height),
            "{css}: {resize}"
        );
        assert_eq!(
            report["measurementReads"]["pendingResizes"], 0,
            "{css}: {reads:?}"
        );
    }
}

#[test]
fn layout_bridge_converges_and_measurement_reads_are_recorded() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const box = document.createElement('div');
box.style.width = '100px';
box.style.height = '40px';
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.appendChild(box);
document.body.appendChild(root);
const measure = () => {
  const rect = box.getBoundingClientRect();
  box.setAttribute('data-measure', String(rect.width));
};
measure();
const observer = new ResizeObserver((entries) => {
  box.setAttribute('data-observer', String(entries[0].contentRect.width));
});
observer.observe(box);
"#,
    );
    let out = directory.path().join("measured.json");
    let report = directory.path().join("measured-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("data-measure"), "{expanded}");
    assert!(expanded.contains("\"value\": \"100\""), "{expanded}");
    let report = report_json(&report);
    let bridge = &report["layoutBridge"];
    assert_eq!(bridge["maxRounds"], 4);
    assert_eq!(bridge["converged"], true);
    assert_eq!(bridge["rounds"].as_array().map(Vec::len), Some(2));
    assert!(
        bridge.to_string().contains("getBoundingClientRect"),
        "{bridge}"
    );
    assert!(bridge.to_string().contains("ResizeObserver"), "{bridge}");
}

#[test]
fn resize_observer_uses_the_ratio_items_final_cross_size() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '.row{display:flex;align-items:center;width:326px}.wide{width:406px}.frame{display:flex;flex:1;aspect-ratio:1;max-height:192px}.probe{width:100%;height:100%}.label{width:168px;height:50px}.flat{height:0}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.className = 'observations';
document.body.appendChild(root);
for (const name of ['small','wide','flat']) {
  const row = document.createElement('div');
  row.className = name === 'wide' ? 'row wide' : 'row';
  row.innerHTML = '<div class="frame"><div class="probe"></div></div><div class="label"></div>';
  root.appendChild(row);
  if (name === 'flat') row.firstElementChild.className = 'frame flat';
  new ResizeObserver(([entry]) => {
    root.setAttribute('data-' + name, String(entry.contentRect.height));
  }).observe(row.firstElementChild.firstElementChild);
}
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(evidence["measurementReads"]["pendingResizes"], 0);
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let observations = find_element_by_class(&root, "observations").expect("observer output");
    for (name, expected) in [
        ("data-small", "158"),
        ("data-wide", "192"),
        ("data-flat", "0"),
    ] {
        assert_eq!(
            observations["props"][name]["value"], expected,
            "{name}: {}",
            evidence["measurementReads"]
        );
    }
}

#[test]
fn pending_resize_never_writes_a_non_finite_track_or_claims_verification() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const box = document.createElement('section');
box.style.cssText = 'width: 40px; height: 20px; content-visibility: auto';
root.appendChild(box);
document.body.appendChild(root);
new ResizeObserver(([entry]) => {
  root.style.setProperty('--track', 'minmax(0px, ' + entry.contentRect.width + 'px)');
  root.setAttribute('data-delivered', 'yes');
  // A consumer retries positioning when its rectangle has no usable width.
  for (let attempt = 0; attempt < 8; attempt++) {
    if (box.getBoundingClientRect().width === box.offsetWidth) break;
  }
}).observe(box);
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    let reads = &report["measurementReads"];
    assert_eq!(reads["pendingResizes"], 1, "{reads}");
    assert_eq!(
        reads["count"], 1,
        "a withheld callback must not start retries"
    );
    assert_eq!(reads["reads"][0]["api"], "ResizeObserver");
    assert_eq!(reads["nonFiniteAnswers"]["count"], 0);
    assert_eq!(reads["reads"][0]["status"], "unknown");
    assert!(reads["nonFiniteDimensions"].is_null());
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
    assert!(
        !report["html"]
            .as_str()
            .expect("html")
            .contains("data-delivered=")
    );
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn dimension_write_trace_distinguishes_order_from_causality_and_tracks_moved_nodes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const box = document.createElement('div');
box.style.cssText = 'width:40px; height:20px; content-visibility:auto';
root.appendChild(box);
document.body.appendChild(root);
root.style.setProperty('--initial', 'NaNpx');
root.style.setProperty('--quoted', '"NaNpx"');
root.style.setProperty('--finite', 'minmax(0, 42px)');
root.style.setProperty('--unsupported', 'calc(1px + 1cqw)');
const size = box.getBoundingClientRect().width;
void document.documentElement.clientWidth;
box.style.setProperty('--track', 'minmax(0px, ' + size + 'px)');
root.prepend(document.createElement('div'));
for (let i = 0; i < 35; i++) root.style.setProperty('--test' + i, '-Infinityrem');
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    let reads = &report["measurementReads"];
    let evidence = &reads["nonFiniteDimensions"];
    let writes = evidence["writes"].as_array().expect("writes");
    assert_eq!(writes.len(), 32);
    assert_eq!(evidence["truncated"], 5);
    assert_eq!(writes[0]["property"], "--initial");
    assert_eq!(writes[0]["afterRead"], 0);
    assert!(writes[0]["precedingNonFiniteRead"].is_null());
    assert_eq!(writes[1]["property"], "--track");
    assert_eq!(writes[1]["afterRead"], 2);
    assert_eq!(writes[1]["precedingNonFiniteRead"], 1);
    assert_eq!(
        writes[1]["snapshotXpath"],
        reads["reads"][0]["settledXpath"]
    );
    assert!(
        writes[1]["snapshotXpath"]
            .as_str()
            .expect("path")
            .ends_with("/div[2]")
    );
    assert_eq!(reads["nonFiniteAnswers"]["count"], 1);
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
}

#[test]
fn a_proven_resize_delivers_only_after_layout_without_an_invalid_first_write() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const box = document.createElement('section');
box.style.cssText = 'width:48px; height:20px; padding:3px; border:none';
root.appendChild(box);
document.body.appendChild(root);
new ResizeObserver(([entry]) => {
  root.style.setProperty('--track', 'minmax(0px, ' + entry.contentRect.width + 'px)');
  root.setAttribute('data-received', String(entry.contentRect.width));
}).observe(box);
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    let rounds = report["layoutBridge"]["rounds"].as_array().expect("rounds");
    assert_eq!(rounds[0]["measurementReads"]["pendingResizes"], 1);
    assert!(
        rounds
            .iter()
            .all(|r| r["measurementReads"]["nonFiniteDimensions"].is_null())
    );
    assert_eq!(report["measurementReads"]["pendingResizes"], 0);
    assert_eq!(report["layoutBridge"]["converged"], true);
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("observed container");
    assert_eq!(main["props"]["data-received"]["value"], "48");
}

#[test]
fn selected_snapshot_excludes_later_invalid_dimension_writes_and_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.style.setProperty('content-visibility', 'auto');
document.body.appendChild(root);
root.style.setProperty('--before', 'NaNpx');
setTimeout(() => {
  root.style.setProperty('--after', root.getBoundingClientRect().width + 'px');
}, 2000);
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execute-time-ms",
            "500",
            "--execution-report",
            report.to_str().expect("path"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    let reads = &report["measurementReads"];
    assert_eq!(reads["count"], 0, "{reads}");
    assert_eq!(reads["nonFiniteAnswers"]["count"], 0);
    let writes = reads["nonFiniteDimensions"]["writes"]
        .as_array()
        .expect("writes");
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0]["property"], "--before");
}

#[test]
fn observer_can_measure_before_its_own_callback_changes_attributes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.card { width:42px; height:20px; } .card:not([pending]) { animation: reveal 1s both; } @keyframes reveal { from { width:1px; } to { width:80px; } }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const card = document.createElement('div');
card.className = 'card';
card.setAttribute('pending', 'true');
root.appendChild(card);
document.body.appendChild(root);
new IntersectionObserver(([entry]) => {
  card.setAttribute('data-first-width', String(entry.boundingClientRect.width));
}).observe(card);
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    assert_eq!(report["layoutBridge"]["converged"], true);
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let card = find_element_by_class(&root, "card").expect("observed card");
    assert_eq!(
        card["props"]["data-first-width"]["value"], "42",
        "{}",
        report["measurementReads"]
    );
}

#[test]
fn hidden_lazy_image_intersection_is_known_not_intersecting() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const hidden = document.createElement('div');
hidden.style.display = 'none';
const image = document.createElement('img');
image.setAttribute('loading', 'lazy');
image.setAttribute('width', '160');
image.setAttribute('height', '160');
image.setAttribute('src', '/hidden.png');
hidden.appendChild(image);
root.appendChild(hidden);
document.body.appendChild(root);
"#,
    );
    let out = directory.path().join("hidden-lazy.json");
    let report = directory.path().join("hidden-lazy-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    let lazy = reads
        .iter()
        .find(|entry| entry["api"] == "lazy-image")
        .expect("lazy image read");
    assert_eq!(lazy["status"], "known", "{reads:?}");
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let image = report["images"]
        .as_array()
        .expect("images")
        .iter()
        .find(|entry| entry["loading"] == "lazy")
        .expect("lazy image evidence");
    assert_eq!(image["intersection"], "not-intersecting", "{image}");
}

/// CSSOM View §7.1: the root element's client width is the viewport in standards mode,
/// even when another part of the root layout cannot be proven.
#[test]
fn root_client_width_is_the_viewport_despite_descendant_layout_unknowns() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.unknown { width: 20px; height: 20px; content-visibility: auto; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.className = 'host';
const unknown = document.createElement('div');
unknown.className = 'unknown';
root.appendChild(unknown);
document.body.appendChild(root);
const width = document.documentElement.clientWidth;
if (Number.isFinite(width)) root.setAttribute('data-root-client-width', String(width));
"#,
    );
    let out = directory.path().join("root-client-width.json");
    let report = directory.path().join("root-client-width-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    let client_width = reads
        .iter()
        .find(|entry| entry["api"] == "clientWidth" && entry["xpath"] == "/html[1]")
        .expect("root clientWidth read");
    assert_eq!(client_width["status"], "known", "{reads:?}");
    assert_eq!(client_width["answer"], 390, "{client_width}");
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = find_element_by_class(&root, "host").expect("host");
    assert_eq!(
        host["props"]["data-root-client-width"]["value"], "390",
        "{host}"
    );
}

fn document_metrics(css: &str, content: &str, change: &str, standards: bool) -> String {
    let directory = tempfile::tempdir().expect("fixture");
    let script = r#"
const style = document.createElement('style');
style.textContent = 'html,body{margin:0;padding:0}CSS';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.className = 'host';
root.innerHTML = 'CONTENT';
document.body.appendChild(root);
const html = document.documentElement;
const sizes = () => [html.scrollWidth,html.scrollHeight];
const answers = [html.clientWidth,html.clientHeight,...sizes()];
CHANGE
root.dataset.sizes = answers.join(',');
"#
    .replace("CSS", css)
    .replace("CONTENT", content)
    .replace("CHANGE", change);
    write_fixture(directory.path(), &script);
    if !standards {
        let file = directory.path().join("project/dist/index.html");
        let html = fs::read_to_string(&file).expect("html");
        fs::write(file, html.replace("<!doctype html>", "")).expect("quirks");
    }
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = find_element_by_class(&root, "host").expect("host");
    let info = report_json(&report);
    let counts = &info["measurementReads"]["viewportScrollReads"];
    let answers = host["props"]["data-sizes"]["value"]
        .as_str()
        .expect("answers")
        .split(',')
        .skip(2)
        .collect::<Vec<_>>();
    for (index, axis, missing) in [(0, "width", "unknownWidth"), (1, "height", "unknownHeight")] {
        assert_eq!(counts[axis], answers.len() / 2);
        assert_eq!(
            counts[missing],
            answers
                .iter()
                .skip(index)
                .step_by(2)
                .filter(|v| **v == "NaN")
                .count()
        );
    }
    host["props"]["data-sizes"]["value"]
        .as_str()
        .expect("sizes")
        .to_owned()
}

#[test]
fn document_scroll_uses_live_bounds_with_a_viewport_floor() {
    assert_eq!(
        document_metrics(
            "main{height:30px}",
            "",
            "root.style.cssText='height:1100px;width:700px'; answers.push(...sizes());",
            true
        ),
        "390,844,390,844,700,1100"
    );
    assert_eq!(
        document_metrics(
            "body{margin:8px}main{height:1000px;width:500px}",
            "",
            "",
            true
        ),
        "390,844,508,1016"
    );
}

#[test]
fn document_scroll_distinguishes_nested_clips_from_exposed_overflow() {
    assert_eq!(
        document_metrics(
            "section{position:fixed;top:0;left:0;height:1000px;width:800px}",
            "<section></section>",
            "",
            true
        ),
        "390,844,390,844"
    );
    assert_eq!(
        document_metrics(
            "main{height:10px;overflow:hidden}section{position:absolute;top:0;left:0;height:1000px;width:800px}",
            "<section></section>",
            "",
            true
        ),
        "390,844,NaN,NaN"
    );
    for (overflow, expected) in [
        ("hidden", "390,844,390,844"),
        ("visible", "390,844,700,970"),
    ] {
        assert_eq!(
            document_metrics(
                &format!(
                    "main{{height:20px;overflow:{overflow}}}section{{height:970px;width:700px}}"
                ),
                "<section></section>",
                "",
                true
            ),
            expected
        );
    }
}

#[test]
fn document_scroll_proves_each_axis_separately() {
    assert_eq!(
        document_metrics(
            "main{width:700px;height:1000px;margin-bottom:-20px}",
            "",
            "",
            true
        ),
        "390,844,700,NaN"
    );
    assert_eq!(
        document_metrics(
            "main{width:30px;white-space:pre;line-height:20px;height:1000px}",
            "UnbrokenText",
            "",
            true
        ),
        "390,844,NaN,1000"
    );
}

#[test]
fn document_scroll_refuses_ambiguous_or_unbounded_contributions() {
    for css in [
        "main{transform:translateX(500px)}",
        "html{direction:rtl}",
        "body{overflow:hidden}",
        "main{writing-mode:vertical-rl}",
    ] {
        assert_eq!(
            document_metrics(css, "", "", true),
            "390,844,NaN,NaN",
            "{css}"
        );
    }
    assert_eq!(
        document_metrics("main{width:20px}", "Text that can wrap", "", true),
        "390,844,NaN,NaN"
    );
    assert!(document_metrics("main{height:1100px}", "", "", false).ends_with(",NaN,NaN"));
}

#[test]
fn single_line_scroll_height_does_not_fabricate_scroll_width() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}
section{display:flex;position:relative;width:100px;height:32px;overflow:auto}
article{box-sizing:border-box;display:block;height:100%;width:100%;min-width:0;padding:4px 0}
.line{display:block;white-space:pre;line-height:16px;font-size:12px;padding:4px 0}
span{display:inline-block;vertical-align:top;white-space:pre}
img{display:inline;position:absolute;width:0;height:1em;vertical-align:text-top}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
const pill = '<img alt=""><span>Placeholder</span><br>';
for (const [content,css] of [
  ['AnUnbrokenSequenceThatOverflowsTheAvailableWidth',''],
  [pill,''],
  ['overflow','height:64px'],
  ['txt','white-space:normal'],
  ['a\nb',''],
  ['txt','transform:translateY(20px)'],
  ['<span>first</span><br><br>',''],
  ['<span style="position:relative;top:60px">text</span>',''],
  ['<span style="height:80px">text</span>',''],
  ['<img style="top:120px"><span>text</span><br>','']
]) {
 const port=host.appendChild(document.createElement('section'));
 port.innerHTML='<article><div class="line" style="'+css+'">'+content+'</div></article>';
}
for (const [padding,width,height] of [['right',140,20],['bottom',80,60]]) {
 const port=host.appendChild(document.createElement('section'));
 port.style.setProperty('padding-'+padding,'4px');
 port.innerHTML='<div style="flex:none;width:'+width+'px;height:'+height+'px"></div>';
}
host.dataset.values=Array.from(host.children,p=>[p.scrollHeight,p.scrollWidth].join('/')).join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    // The zero-space reads below are only proven when the environment rules out
    // classic scrollbar gutters, so the fixture states that fact explicitly.
    let inputs = root.join("inputs.json");
    fs::write(
        &inputs,
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {
                "slots": {},
                "expressions": {},
                "environment": {"language":"en-US","resources":{},"scrollbar":{"type":"overlay"}}
            }}
        }))
        .expect("inputs json"),
    )
    .expect("inputs");
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &[
            "--execution-report",
            path.to_str().expect("report"),
            "--inputs",
            inputs.to_str().expect("inputs"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert_eq!(reads.len(), 24);
    assert_eq!(reads[20]["answer"], 32, "{reads:?}");
    assert_eq!(reads[21]["status"], "unknown");
    assert_eq!(reads[22]["status"], "unknown");
    assert_eq!(reads[23]["answer"], 100);
    for (i, pair) in reads[..20].chunks_exact(2).enumerate() {
        if i < 3 {
            assert_eq!(
                pair[0]["answer"],
                if i == 2 { 76 } else { 32 },
                "case {i}: {pair:?}"
            );
        } else {
            assert_eq!(pair[0]["status"], "unknown", "case {i}: {pair:?}");
        }
        assert_eq!(pair[1]["status"], "unknown", "case {i}: {pair:?}");
    }
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn moved_dimensions_use_each_live_box_before_unresolved_settle() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const transient=document.body.appendChild(document.createElement('main'));
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const item=host.appendChild(document.createElement('div'));
item.style.cssText='width:120px;height:32px;border:2px solid';
const a=item.clientWidth;
item.style.width='144px';
const b=item.offsetWidth;
item.style.contain='size';
const c=item.clientHeight;
transient.remove();
const replacement=document.body.appendChild(document.createElement('main'));
replacement.innerHTML='<div style="width:800px"></div>';
host.dataset.values=[a,b,c].join(',');
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let reads = &report["measurementReads"]["reads"];
    assert_eq!(reads[0]["answer"], 120, "{reads}");
    assert_eq!(reads[1]["answer"], 148, "{reads}");
    assert_eq!(reads[2]["status"], "unknown", "{reads}");
    assert_eq!(reads[1]["readTime"], true);
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn moved_resize_callback_keeps_its_checkpoint_when_it_changes_final_layout() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const transient = document.body.appendChild(document.createElement('main'));
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const item = host.appendChild(document.createElement('div'));
item.style.cssText='width:142px;height:30px';
new ResizeObserver(([entry]) => {
  host.dataset.values = [entry.contentRect.width, item.clientWidth].join(',');
  item.style.contain = 'size';
}).observe(item);
setTimeout(() => transient.remove(), 40);
"#,
    );
    let path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_execute_with_report(root, &out, &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let reads = &report["measurementReads"]["reads"];
    assert_eq!(reads[0]["api"], "ResizeObserver", "{reads}");
    assert_eq!(reads[1]["answer"], 142, "{reads}");
    assert_eq!(reads[0]["deliveryTime"], true, "{reads}");
    assert_eq!(report["layoutBridge"]["converged"], true, "{reads}");
    let document = report["html"].as_str().expect("html");
    assert!(document.contains(r#"data-values="142,142""#), "{document}");
}

#[test]
fn page_sweep_excludes_only_contents_that_cannot_escape_a_scrollport() {
    for (container, content, should_scroll) in [
        ("overflow:auto;height:100px", "height:1800px", false),
        (
            "overflow:hidden;height:100px;position:relative",
            "position:absolute;top:1600px;left:0;height:20px",
            false,
        ),
        (
            "overflow:hidden;height:100px",
            "position:absolute;top:1600px;left:0;height:20px",
            true,
        ),
        ("overflow:hidden;height:1300px", "height:2200px", true),
        ("overflow:visible;height:100px", "height:1800px", true),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}section{{{container}}}div{{{content}}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(
            root,
            &html,
            &html,
            r#"
const host = document.querySelector('main');
host.innerHTML = '<section><div></div></section>';
const watcher = new IntersectionObserver(() => {});
watcher.observe(host.firstChild);
document.addEventListener('scroll',()=> { host.dataset.moved='yes' });
"#,
            &[],
        );
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let scroll = &report["viewportScrollThrough"];
        assert_eq!(
            scroll["scrolled"], should_scroll,
            "{container} {content}: {scroll}"
        );
        assert_eq!(
            report["html"]
                .as_str()
                .expect("html")
                .contains("data-moved=\"yes\""),
            should_scroll
        );
        if container.contains("1300px") {
            assert_eq!(scroll["scrollHeight"].as_f64(), Some(1300.));
        }
    }
}

#[test]
fn intersection_delivery_tracks_sorted_threshold_crossings_not_ratio_drift() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><style>
body{margin:0}section{width:100px;height:100px}aside{height:1200px}footer{height:0}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    write_document_app_fixture(
        root,
        html,
        html,
        r#"
const host = document.querySelector('main');
host.innerHTML = '<section></section><aside></aside><footer></footer>';
const target = host.firstChild;
const trace = [];
const thresholds = [0.75,0.25,0];
const watcher = new IntersectionObserver(([e]) => {
  trace.push((e.isIntersecting ? 'in' : 'out') + Math.round(e.intersectionRatio * 10000));
}, {threshold:thresholds});
const initial = new IntersectionObserver(([e]) => {
  host.dataset.point = String(e.isIntersecting) + '/' + e.intersectionRatio;
  initial.disconnect();
});
initial.observe(host.lastChild);
const point = new IntersectionObserver(([e]) => {
  host.dataset.edge = String(e.isIntersecting) + '/' + e.intersectionRatio;
  point.disconnect();
}, {rootMargin:'0px 0px 380px 0px'});
point.observe(host.lastChild);
for (const v of [-1,1.1,NaN]) {
  try { new IntersectionObserver(()=>{}, {threshold:v}); }
  catch (e) { host.dataset.invalid = (host.dataset.invalid || '') + e.name; }
}
watcher.observe(target);
queueMicrotask(() => {
  for (const y of [10,25,25.01,35,75,75.01,100,101,0]) window.scrollTo(0,y);
  watcher.disconnect();
  host.dataset.events = trace.join(',');
  host.dataset.sorted = watcher.thresholds.join(',');
  host.dataset.input = thresholds.join(',');
});
"#,
        &[],
    );
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("document");
    for expected in [
        r#"data-events="in10000,in7499,in2499,out0,in10000""#,
        r#"data-point="false/0""#,
        r#"data-edge="true/1""#,
        r#"data-invalid="RangeErrorRangeErrorTypeError""#,
        r#"data-sorted="0,0.25,0.75""#,
        r#"data-input="0.75,0.25,0""#,
    ] {
        assert!(document.contains(expected), "{expected} {document}");
    }
    let checks = &report["measurementReads"]["intersections"];
    assert_eq!(checks["checks"], 12, "{checks}");
    assert_eq!(checks["unknownChecks"], 0, "{checks}");
}

#[test]
fn intersection_registrations_discard_cancelled_callbacks_and_reset_history() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const target = host.appendChild(document.createElement('div'));
target.style.cssText = 'width:163px;height:30px';
const clone = target.cloneNode(true);
clone.style.width = '197px';
const events = [];
let phase = 'cancelled';
const watcher = new IntersectionObserver(([entry]) => {
  events.push([phase, entry.target === target ? 'original' : 'copy', entry.boundingClientRect.width].join('/'));
  host.dataset.events = events.join(',');
  if (events.length === 1) {
    watcher.disconnect();
    phase = 'restart';
    watcher.observe(target);
  } else if (events.length === 2) {
    watcher.unobserve(target);
    target.replaceWith(clone);
    phase = 'replacement';
    watcher.observe(clone);
  }
});
watcher.observe(target);
watcher.unobserve(target);
queueMicrotask(() => { phase = 'initial'; });
watcher.observe(target);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("document");
    assert!(
        document.contains("initial/original/163,restart/original/163,replacement/copy/197"),
        "{document}"
    );
    let checks = &report["measurementReads"]["intersections"];
    assert_eq!(checks["targets"], 2, "{checks}");
    assert_eq!(checks["unknownTargets"], 0);
    assert_eq!(checks["mixedTargets"], 0);
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn intersection_unobserve_preserves_the_sweep_for_scroll_listeners() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
host.style.height='1800px';
// Trigger a layout replay independently of the cancelled observation.
host.dataset.measured = String(host.clientHeight);
let peak = 0;
window.addEventListener('scroll', () => {
  peak = Math.max(peak,scrollY);
  if (peak > 0 && scrollY === 0) host.dataset.returned = 'yes';
});
const observer = new IntersectionObserver(() => { host.dataset.late = 'yes'; });
observer.observe(host);
observer.unobserve(host);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("document");
    assert!(!document.contains("data-late"), "{document}");
    assert!(document.contains("data-returned"), "{document}");
}

#[test]
fn moved_observers_keep_scroll_geometry_across_late_timer_mutations() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const spacer = document.body.appendChild(document.createElement('main'));
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
const item = host.appendChild(document.createElement('div'));
item.style.cssText='width:142px;height:30px';
const section = host.appendChild(document.createElement('section'));
section.style.cssText='width:180px;height:50px';
const tail = host.appendChild(document.createElement('footer'));
tail.style.height='1300px';
new ResizeObserver(([entry]) => {
  host.dataset.values = [entry.contentRect.width,item.clientWidth].join(',');
  setTimeout(()=>{item.style.opacity = '0.8';}, 900);
}).observe(item);
const observer = new IntersectionObserver(([entry]) => {
  if (entry.isIntersecting) {
    setTimeout(()=>{section.style.opacity='0.5';}, 900);
  }
});
observer.observe(section);
setTimeout(() => spacer.remove(), 40);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert_eq!(report["layoutBridge"]["converged"], true, "{reads:?}");
    assert_eq!(
        report["viewportScrollThrough"]["scrolled"], true,
        "{reads:?}"
    );
    assert!(
        reads
            .iter()
            .any(|r| r["api"] == "clientWidth" && r["answer"] == 142),
        "{reads:?}"
    );
    assert_eq!(
        report["viewportScrollThrough"]["scrollHeight"].as_f64(),
        Some(1380.0)
    );
    assert!(report["html"].as_str().expect("html").contains("142,142"));
    let observations = reads
        .iter()
        .filter(|r| r["api"] == "IntersectionObserver")
        .collect::<Vec<_>>();
    assert!(observations.len() >= 3, "{observations:?}");
    assert!(
        observations
            .iter()
            .all(|r| r["readTime"] == true && r["answer"]["width"] == 180),
        "{observations:?}"
    );
    assert_eq!(observations[0]["answer"]["top"], 30);
    assert!(
        observations
            .iter()
            .any(|r| r["answer"]["top"].as_f64().is_some_and(|v| v < 0.0))
    );
    assert_eq!(
        observations.last().expect("return to origin")["answer"]["top"],
        30
    );
}

#[test]
fn layout_bridge_answers_a_read_with_the_same_nodes_settled_box() {
    // At read time a transient sibling precedes the root, so the measured node's read-time
    // XPath is `main[2]/div[1]`. At settle the transient is gone and another node sits at
    // `main[2]/div[1]`. The read must get the measured node's own settled box (120px),
    // never the box of whatever node holds its read-time XPath at settle (300px).
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const transient = document.createElement('main');
document.body.appendChild(transient);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const box = document.createElement('div');
box.style.width = '120px';
box.style.height = '30px';
root.appendChild(box);
document.body.appendChild(root);
const width = box.getBoundingClientRect().width;
box.setAttribute('data-measure', Number.isFinite(width) ? String(width) : 'unknown');
transient.remove();
const other = document.createElement('main');
const wide = document.createElement('div');
wide.style.width = '300px';
wide.style.height = '30px';
other.appendChild(wide);
document.body.appendChild(other);
"#,
    );
    let out = directory.path().join("identity.json");
    let report = directory.path().join("identity-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("data-measure"), "{expanded}");
    assert!(expanded.contains("\"value\": \"120\""), "{expanded}");
    assert!(!expanded.contains("\"value\": \"300\""), "{expanded}");
    let report = report_json(&report);
    let lookups = report["measurementReads"]["lookups"]
        .as_array()
        .expect("box lookups");
    assert!(
        lookups.iter().any(|lookup| lookup["xpath"]
            .as_str()
            .is_some_and(|xpath| xpath.ends_with("/main[2]/div[1]"))
            && lookup["settledXpath"]
                .as_str()
                .is_some_and(|xpath| xpath.ends_with("/main[1]/div[1]"))),
        "{lookups:?}"
    );
    let bridge = &report["layoutBridge"];
    assert_eq!(bridge["converged"], true, "{bridge}");
    assert!(!bridge.to_string().contains("\"lookups\""), "{bridge}");
}

#[test]
fn rectangles_are_proven_before_the_target_moves_and_is_replaced() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}div{width:72px;height:20px}aside{height:18px;width:50px}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const item = document.createElement('div');
root.append(item);
const before = item.getBoundingClientRect();
const list = item.getClientRects();
const sheet = document.styleSheets[0];
sheet.insertRule('div {width: 95px}', sheet.cssRules.length);
const changed = item.getBoundingClientRect();
const sibling = document.createElement('div');
sibling.style.width = '300px';
item.before(sibling);
const moved = item.getBoundingClientRect();
const updated = document.createElement('div');
updated.style.width = '410px';
item.replaceWith(updated);
root.dataset.values = [before.width, list.length, changed.width, moved.y, moved.width].join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(
        document.contains("data-values=\"72,1,95,20,95\""),
        "{document}"
    );
    let measurements = &report["measurementReads"];
    assert_eq!(measurements["nonFiniteAnswers"]["count"], 0);
    assert_eq!(measurements["reads"][3]["answer"]["y"], 20);
    assert!(
        measurements["reads"]
            .as_array()
            .expect("reads")
            .iter()
            .all(|row| row["readTime"] == true)
    );
    assert!(report["layoutBridge"].get("limitEvidence").is_none());
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn compact_feedback_remeasures_dimension_writes_without_reusing_old_boxes() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}div{width:var(--track,50px);height:20px}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const item = root.appendChild(document.createElement('div'));
const answers = [];
for (let i = 0; i < 14; i++) {
  const width = item.getBoundingClientRect().width;
  answers.push(width);
  item.style.setProperty('--track', (width + 1) + 'px');
  item.dataset.step = String(i);
}
document.body.dataset.values = answers.join(',');
root.innerHTML = '<p>Done</p>';
"#;
    for (padding, expected, unknown) in [
        ("", "50,51,52,53,54,55,56,57,58,59,60,61,NaN,NaN", 2),
        // More than 512 KiB of UTF-8 but well within the HTML code unit limit.
        (
            "document.body.dataset.padding='한'.repeat(180000);",
            "50,51,52,53,54,55,NaN,NaN,NaN,NaN,NaN,NaN,NaN,NaN",
            8,
        ),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, html, html, &format!("{padding}{script}"), &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("report")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let document = report["html"].as_str().expect("html");
        assert!(
            document.contains(&format!(r#"data-values="{expected}""#)),
            "unexpected chain of width measurements"
        );
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"],
            unknown
        );
        if padding.is_empty() {
            // The live read already answered the sampled occurrence. Waiting
            // another round would leave a later branch too little time to settle.
            assert_eq!(
                report["layoutBridge"]["rounds"][1]["measurementReads"]["nonFiniteAnswers"]["count"],
                2
            );
        }
        assert_eq!(
            response["execution"]["verification"]["reason"],
            "layout-read-unknown"
        );
    }
}

#[test]
fn rectangle_feedback_stops_when_the_document_budget_is_exhausted() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}div{height:20px}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const item = document.createElement('div');
root.append(item);
const answers = [];
let width = 50;
for (let i = 0; i < 8; i++) {
  item.style.width = width + 'px';
  const measured = item.getBoundingClientRect().width;
  answers.push(measured);
  width = Number.isFinite(measured) ? measured + 1 : width + 2;
}
item.remove();
root.innerHTML = '<p>Done</p>';
root.dataset.values = answers.join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(
        document.contains("data-values=\"50,51,52,53,54,55,NaN,NaN\""),
        "{document}"
    );
    assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 2);
    assert!(
        report["layoutBridge"]["rounds"]
            .as_array()
            .expect("rounds")
            .len()
            <= 4
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
}

#[test]
fn new_sibling_rectangles_follow_live_nodes_after_a_measured_branch() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}div{height:20px}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const first = document.createElement('div');
first.style.width = '75px';
root.append(first);
const initial = first.getBoundingClientRect().width;
const values = [initial];
if (Number.isFinite(initial)) {
  for (const width of [54, 82]) {
    const row = document.createElement('div');
    row.style.width = width + 'px';
    root.append(row);
    const rect = row.getBoundingClientRect();
    values.push(rect.width, rect.y);
    row.remove();
  }
  const item = document.createElement('div');
  item.style.cssText = 'contain:size;width:100px';
  root.append(item);
  values.push(item.getBoundingClientRect().width);
  item.remove();
}
root.dataset.values = values.join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(
        document.contains("data-values=\"75,54,20,82,20,NaN\""),
        "{document}"
    );
    assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 1);
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn atomic_inline_child_rectangles_are_proven_to_layout_reads() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const line = document.createElement('div');
const parent = document.createElement('div');
parent.style.cssText = 'display:inline-flex;height:36px;padding:3px;box-sizing:border-box';
const probe = document.createElement('button');
probe.style.cssText = 'display:inline-flex;flex-grow:1;flex-basis:0%;height:29px;box-sizing:border-box';
probe.textContent = 'A';
parent.append(probe);
line.append(parent, document.createTextNode('next'));
root.append(line);
const rect = probe.getBoundingClientRect();
const parentRect = parent.getBoundingClientRect();
root.dataset.atomicRead = [rect.height, rect.y - parentRect.y].join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(document.contains("data-atomic-read=\"29,3\""), "{document}");
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn sibling_reads_share_one_synchronous_layout_and_invalidate_after_changes() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}div{height:20px}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const first = document.createElement('div');
first.style.width = '75px';
root.append(first);
const initial = first.getBoundingClientRect().width;
const values = [initial];
if (Number.isFinite(initial)) {
  const rows = Array.from({length: 140}, () => document.createElement('div'));
  root.append(...rows);
  const rects = rows.map(row => row.getBoundingClientRect());
  values.push(rects.every((r, i) => r.height === 20 && r.y === (i + 1) * 20));
  rows[0].style.height = '41px';
  values.push(rows[1].getBoundingClientRect().y);
  document.styleSheets[0].insertRule('main > div { height: 26px; }', document.styleSheets[0].cssRules.length);
  values.push(rows[1].getBoundingClientRect().height);
  for (const row of rows) row.remove();
}
root.dataset.values = values.join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(
        document.contains("data-values=\"75,true,61,26\""),
        "{document}"
    );
    assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 0);
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn detached_or_unproven_rectangles_do_not_borrow_replacement_geometry() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}div{height:20px}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const item = document.createElement('div');
item.style.cssText = 'width:75px;height:20px;contain:size';
const detached = item.getBoundingClientRect().width;
root.append(item);
const uncertain = item.getBoundingClientRect().width;
item.remove();
root.innerHTML = '<div style="width:93px;height:22px"></div>';
root.dataset.values = [detached, uncertain].join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(document.contains("data-values=\"0,NaN\""), "{document}");
    assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 1);
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
}

fn transient_text_report(script: &str) -> Value {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><style>body {font-size:10px;line-height:1.5}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let setup = r#"
document.querySelector('main').setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
let item = document.body.appendChild(document.createElement('span'));
item.style.cssText = 'position:absolute;top:-10000px;left:7px;white-space:pre';
function read(text) {
  item.textContent = text;
  return item.getBoundingClientRect().width;
}
"#;
    write_fixture(root, &format!("{setup}{script}"));
    fs::write(root.join("project/dist/index.html"), html).expect("html");
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    report_json(&path)
}

#[test]
fn transient_text_measures_a_later_word_separator_in_the_first_scheduled_batch() {
    let report = transient_text_report(
        r#"
const full = read('first second');
read('first');
if (Number.isFinite(full)) { read(' '); read('\u00a0'); }
"#,
    );
    let rounds = report["layoutBridge"]["rounds"].as_array().expect("rounds");
    assert_eq!(report["layoutBridge"]["converged"], true);
    let reads = &rounds[1]["measurementReads"]["reads"];
    for i in [2, 3] {
        assert_eq!(reads[i]["status"], "known", "{}", reads[i]);
        assert_eq!(reads[i]["readTime"], true);
        assert!(
            reads[i]["answer"]["width"]
                .as_f64()
                .is_some_and(|width| width > 0.0)
        );
    }
    let lookups = &report["measurementReads"]["lookups"];
    assert_ne!(lookups[2]["textRun"][0], lookups[3]["textRun"][0]);
}

#[test]
fn transient_text_uses_each_string_and_the_current_inherited_or_inline_font() {
    let report = transient_text_report(
        r#"
read('ab'); read('abcd'); read('a');
item.style.fontSize = '20px';
read('a'); read('ab'); read('abc');
"#,
    );
    assert_eq!(report["layoutBridge"]["converged"], true);
    assert!(report.get("textProbes").is_none());
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert_eq!(reads.len(), 6);
    for (i, width) in [10.4, 20.8, 5.2, 10.4, 20.8, 31.2].into_iter().enumerate() {
        let read = &reads[i];
        assert_eq!(read["readTime"], true, "{read}");
        assert_eq!(read["answer"]["width"], width);
        assert_eq!(read["answer"]["height"], if i < 3 { 15.0 } else { 30.0 });
        assert_eq!(read["answer"]["x"], 7.0);
        assert_eq!(read["answer"]["y"], -10000.0);
    }
}

#[test]
fn transient_text_rectangles_follow_viewport_scroll_once() {
    let report = transient_text_report(
        r#"
const space = document.body.appendChild(document.createElement('div'));
space.style.cssText = 'width:1200px;height:2600px';
read('abc');
window.scrollTo(3, 120);
read('abc');
read('abcd');
window.scrollTo(0, 0);
read('abc');
window.scrollTo(3, 120);
document.body.style.position = 'relative';
read('abc');
"#,
    );
    let reads = &report["measurementReads"]["reads"];
    let lookups = &report["measurementReads"]["lookups"];
    for (i, x, y, width) in [
        (0, 7, -10000, 15.6),
        (1, 4, -10120, 15.6),
        (2, 4, -10120, 20.8),
        (3, 7, -10000, 15.6),
    ] {
        let answer = &reads[i]["answer"];
        assert_eq!(answer["left"], x, "{reads}");
        assert_eq!(answer["top"], y, "{reads}");
        assert_eq!(answer["width"], width, "{reads}");
        assert_eq!(lookups[i]["textRun"][1], x);
        assert_eq!(lookups[i]["textRun"][2], y);
    }
    assert_eq!(reads[4]["status"], "unknown", "{reads}");
}

#[test]
fn transient_text_does_not_transfer_across_stylesheet_changes_replacement_or_constraints() {
    let report = transient_text_report(
        r#"
read('abc');
document.styleSheets[0].insertRule('span {font-size:20px}',0);
read('abc');
const fresh = item.cloneNode(true);
item.replaceWith(fresh); item = fresh;
item.style.fontSize = '30px';
read('abc');
item.style.maxWidth = '5px';
read('abc');
"#,
    );
    let reads = &report["measurementReads"]["reads"];
    assert_eq!(reads[0]["answer"]["width"], 15.6, "{reads}");
    assert_eq!(reads[1]["answer"]["width"], 31.2);
    assert_eq!(reads[2]["answer"]["width"], 46.8);
    assert_eq!(reads[3]["status"], "unknown");
    assert!(reads[3].get("answer").is_none());
}

#[test]
fn transient_text_distinguishes_empty_words_and_unsupported_geometry() {
    let report = transient_text_report(
        r#"
read('a b'); read(''); read('a');
item.style.transform = 'scale(2)';
read('a');
item.style.transform = '';
item.style.paddingLeft = '2px';
read('ab');
"#,
    );
    let reads = &report["measurementReads"]["reads"];
    assert_eq!(reads[0]["answer"]["width"], 13.2, "{reads}");
    assert_eq!(reads[1]["answer"]["width"], 0);
    assert_eq!(reads[1]["answer"]["height"], 0);
    assert_eq!(reads[2]["answer"]["width"], 5.2);
    for i in [3, 4] {
        assert_eq!(reads[i]["status"], "unknown", "{reads}");
    }
}

#[test]
fn one_off_positioned_text_stays_on_ordinary_feedback() {
    let report = transient_text_report("read('single');");
    let read = &report["measurementReads"]["reads"][0];
    assert_eq!(read["status"], "known", "{read}");
    assert!(read.get("readTime").is_none());
    assert!(
        report["measurementReads"]["lookups"][0]
            .get("textRun")
            .is_none()
    );
}

#[test]
fn resize_delivery_measures_the_current_document_after_lookup_divergence() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><style>
main{display:block}div{width:72px;height:20px}aside{width:61px;height:20px}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
root.innerHTML = '<div></div><aside></aside><b></b>';
const target = root.querySelector('aside');
const first = root.firstChild.getBoundingClientRect().width;
if (Number.isFinite(first)) {
  target.style.width = '95px';
  root.lastChild.getBoundingClientRect();
}
let calls = 0;
const observer = new ResizeObserver(entries => {
  observer.disconnect();
  const width = target.getBoundingClientRect().width;
  document.body.dataset.delivery = [++calls, entries[0].contentRect.width, width].join(',');
  target.style.width = '122px';
  const sibling = document.createElement('main');
  sibling.innerHTML = '<aside style="width:400px"></aside>';
  document.body.prepend(sibling);
});
observer.observe(target);
observer.unobserve(target);
observer.observe(target);
"#;
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(document.contains("data-delivery=\"1,95,95\""), "{document}");
    assert!(document.contains("122px"), "{document}");
    let reads = &report["layoutBridge"]["rounds"][1]["measurementReads"];
    assert_eq!(reads["reads"][2]["api"], "ResizeObserver");
    assert_eq!(reads["reads"][2]["deliveryTime"], true);
    assert_eq!(reads["reads"][2]["answer"]["width"], 95);
    assert_eq!(reads["reads"][3]["answer"]["width"], 95);
    assert_eq!(reads["pendingResizes"], 0);
}

#[test]
fn a_conditional_repeat_keeps_resize_delivery_on_the_original_node() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><style>
main{display:block}div{width:72px;height:20px}aside{width:61px;height:20px}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
root.innerHTML = '<div></div><aside></aside>';
const item = root.firstChild;
const first = item.getBoundingClientRect().width;
const extra = Number.isFinite(first) ? item.getBoundingClientRect().width : undefined;
new ResizeObserver(entries => {
  document.body.dataset.delivery = entries[0].contentRect.width;
}).observe(root.lastChild);
queueMicrotask(() => {
  document.body.dataset.values = [first, extra].join(',');
  const sibling = document.createElement('main');
  sibling.innerHTML = '<div style="width:300px"></div><aside style="width:400px"></aside>';
  document.body.prepend(sibling);
});
"#;
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let bridge = &report["layoutBridge"];
    // Only the second round differs in order. Checking the fixed point alone
    // misses the transient 300px and 400px answers from the inserted sibling.
    let reads = &bridge["rounds"][1]["measurementReads"]["reads"];
    assert_eq!(reads[0]["answer"]["width"], 72);
    assert_eq!(reads[1]["repeatOf"], 1);
    assert_eq!(reads[1]["answer"]["width"], 72);
    assert_eq!(reads[2]["api"], "ResizeObserver");
    assert_eq!(reads[2]["answer"]["width"], 61);
    assert_eq!(bridge["converged"], true);
}

#[test]
fn layout_reads_track_removed_and_moved_nodes_and_multiple_blockers() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const transient = document.createElement('main');
document.body.appendChild(transient);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.innerHTML = '<div style="contain:size"><div style="contain:layout"><i></i></div></div>';
document.body.appendChild(root);
transient.getBoundingClientRect();
root.querySelector('i').getBoundingClientRect();
transient.remove();
"#,
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&report);
    let round = report["layoutBridge"]["rounds"]
        .as_array()
        .expect("rounds")
        .last()
        .expect("last");
    let reads = round["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert!(
        reads
            .iter()
            .any(|r| r.get("settledXpath") == Some(&Value::Null)),
        "{reads:?}"
    );
    let moved = reads
        .iter()
        .find(|r| r["xpath"].as_str().is_some_and(|x| x.ends_with("/i[1]")))
        .expect("read");
    assert!(
        moved["settledXpath"]
            .as_str()
            .is_some_and(|x| x.contains("/main[1]/")),
        "{moved}"
    );
    let entry = round["unresolvedMeasurementEvidence"]
        .as_array()
        .expect("evidence")
        .iter()
        .find(|e| e["xpath"] == moved["settledXpath"])
        .expect("settled target");
    let group = entry["blockingBoxes"]
        .as_array()
        .expect("blockers")
        .iter()
        .find(|b| b["count"] == 2 && b["reason"].as_str().is_some_and(|s| s.contains("contain")))
        .expect("both containment blockers");
    let extra = group["additionalNodeIds"]
        .as_array()
        .expect("additional IDs");
    assert_eq!(extra.len(), 1);
    assert_ne!(group["exampleNodeId"], extra[0]);
    assert!(group.get("nodeIdsTruncated").is_none());
    assert_eq!(moved["status"], "unknown");
}

#[test]
fn blocker_id_limit_keeps_full_counts_separate_from_trace_truncation() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.innerHTML = '<div style="contain:size">'.repeat(35) + '<i></i>' + '</div>'.repeat(35);
document.body.appendChild(root);
root.querySelector('i').getBoundingClientRect();
"#,
    );
    let out = directory.path().join("out.json");
    let path = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &path);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&path);
    let round = report["layoutBridge"]["rounds"]
        .as_array()
        .expect("rounds")
        .last()
        .expect("last");
    let row = round["unresolvedMeasurementEvidence"]
        .as_array()
        .expect("evidence")
        .iter()
        .find(|e| e["xpath"].as_str().is_some_and(|x| x.ends_with("/i[1]")))
        .expect("target");
    assert!(row.get("blockersTruncated").is_none());
    let group = &row["blockingBoxes"][0];
    assert_eq!(group["count"], 35, "{row}");
    assert_eq!(group["nodeIdsTruncated"], true);
    let ids = group["additionalNodeIds"]
        .as_array()
        .expect("additional IDs");
    assert_eq!(ids.len(), 31);
    assert!(ids.iter().all(|id| id != &group["exampleNodeId"]));
    assert!(
        ids.windows(2)
            .all(|pair| pair[0].as_str() < pair[1].as_str())
    );
}

#[test]
fn layout_bridge_stops_at_the_documented_round_bound() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const box = document.createElement('div');
box.style.height = '10px';
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.appendChild(box);
document.body.appendChild(root);
const measured = box.getBoundingClientRect().width;
box.style.width = !Number.isFinite(measured) ? '100px' : measured === 100 ? '200px' : '100px';
box.setAttribute('data-measured', String(measured));
"#,
    );
    let out = directory.path().join("oscillating.json");
    let report = directory.path().join("oscillating-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    let bridge = &report["layoutBridge"];
    assert_eq!(bridge["maxRounds"], 4);
    assert_eq!(bridge["converged"], false);
    assert_eq!(bridge["stopReason"], "round-limit");
    assert_eq!(
        bridge["limitEvidence"],
        serde_json::json!({
            "boxesChanged": true,
            "inputLookupCount": 1,
            "outputLookupCount": 1,
            "firstChangedLookup": null,
        })
    );
    assert_eq!(bridge["rounds"].as_array().map(Vec::len), Some(4));
}

#[test]
fn unknown_measurement_is_nan_and_marks_the_element_unresolved() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const box = document.createElement('div');
box.style.width = '100px';
box.style.height = '10px';
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.appendChild(box);
document.body.appendChild(root);
box.setAttribute('data-measured', String(box.offsetLeft));
"#,
    );
    let out = directory.path().join("unknown-measurement.json");
    let report = directory.path().join("unknown-measurement-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("data-dui-measurement"), "{expanded}");
    assert!(expanded.contains("unresolved"), "{expanded}");
    assert!(expanded.contains("NaN"), "{expanded}");
    assert!(
        !expanded.contains("unresolved runtime measurement evidence"),
        "{expanded}"
    );
    assert!(!expanded.contains("\"closed\": false"), "{expanded}");
    assert!(
        !expanded.contains("\\\"0\\\"\n      },\n      \"kind\": \"literal\""),
        "{expanded}"
    );
    let report = report_json(&report);
    assert!(
        report["layoutBridge"].to_string().contains("offsetLeft"),
        "{}",
        report["layoutBridge"]
    );
    assert!(
        report["layoutBridge"].to_string().contains("unknown"),
        "{}",
        report["layoutBridge"]
    );
}

/// Neutral fixture for #922: a text cell measures its own overflow with `scrollWidth` and, on
/// overflow, swaps itself for wrapper markup and rewrites a status line elsewhere. dui answers
/// `scrollWidth` with NaN, so the comparison is false and neither mutation happens. The cell
/// was committed before the read and never changes afterwards, and so was the status line, so
/// only a document-wide taint keeps their branch-dependent values out of the facts.
fn overflow_switch_script(measure: &str) -> String {
    format!(
        r#"
const style = document.createElement('style');
style.textContent = '.cell {{ padding-left: 12px; overflow: hidden; white-space: nowrap; width: 40px; }} .tip {{ padding-left: 0px; overflow: visible; }} .status {{ margin-top: 3px; }}';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const status = document.createElement('p');
status.className = 'status';
status.textContent = 'fits';
const cell = document.createElement('div');
cell.className = 'cell';
cell.textContent = 'A long text value that is wider than its cell';
root.append(status, cell);
document.body.appendChild(root);
if ({measure}) {{
  const tip = document.createElement('span');
  tip.className = 'tip';
  tip.textContent = cell.textContent;
  cell.replaceWith(tip);
  status.textContent = 'overflows';
}}
"#
    )
}

fn find_element_by_class<'a>(node: &'a Value, class: &str) -> Option<&'a Value> {
    if node["props"]["class"]["value"].as_str() == Some(class) {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| find_element_by_class(child, class))
}

fn collect_elements<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
    if node.get("kind").and_then(Value::as_str) == Some("element") {
        out.push(node);
    }
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        collect_elements(child, out);
    }
}

#[test]
fn unknown_layout_read_makes_the_settled_screen_unverified() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &overflow_switch_script("cell.offsetWidth < cell.scrollWidth"),
    );
    let out = directory.path().join("layout-taint.json");
    let report = directory.path().join("layout-taint-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let report = report_json(&report);
    let answers = &report["measurementReads"]["nonFiniteAnswers"];
    assert!(
        answers["count"].as_u64().is_some_and(|count| count >= 1),
        "{answers}"
    );
    assert_eq!(answers["first"]["api"], "scrollWidth", "{answers}");
    assert!(
        answers["first"]["xpath"]
            .as_str()
            .is_some_and(|xpath| xpath.ends_with("/main[1]/div[1]")),
        "{answers}"
    );

    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    assert!(
        model["diagnostics"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|diagnostic| diagnostic["code"] == "layout-read-unknown"
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("scrollWidth"))),
        "{}",
        model["diagnostics"]
    );
    assert_eq!(
        response["execution"]["verification"]["status"], "unverified",
        "{response}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let mut elements = Vec::new();
    collect_elements(&root, &mut elements);
    assert!(!elements.is_empty());
    for element in &elements {
        assert_eq!(
            element["props"]["data-dui-layout-read"]["value"], "unknown",
            "every settled element is tainted: {element}"
        );
    }
    // The screen is unverified, not unresolved: the observed declarations stay as decided, so
    // the executed screen is still drawn styled. The NaN branch kept the plain cell.
    let cell = find_element_by_class(&root, "cell").expect("NaN branch keeps the plain cell");
    let padding = style_entries(cell, "paddingStart")
        .into_iter()
        .find_map(style_length_px);
    assert_eq!(padding, Some(12.0), "{cell}");
    assert!(
        !serde_json::to_string(&root)
            .expect("root json")
            .contains("layout read unknown"),
        "no declaration is rewritten: {root}"
    );
    let status = find_element_by_class(&root, "status").expect("status line");
    assert!(!style_entries(status, "marginTop").is_empty(), "{status}");
}

#[test]
fn settled_grid_preview_keeps_the_unknown_read_and_independent_unicode_styles() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = overflow_switch_script("cell.offsetWidth < cell.scrollWidth")
        + r#"
const first = document.createElement('style');
first.textContent = Array.from({ length: 96 }, (_, i) => '.ͼ' + i + '.item{color:red}').join('\n');
document.head.prepend(first);
const sheet = document.createElement('style');
sheet.textContent = '.panel{display:flex;overflow:hidden}.toolbar{display:grid;grid-template-columns:1fr var(--track, auto) 1fr}';
document.head.appendChild(sheet);
const panel = document.createElement('section');
panel.className = 'panel';
const toolbar = document.createElement('aside');
toolbar.className = 'toolbar';
toolbar.style.setProperty('--track', cell.scrollWidth + 'px');
toolbar.innerHTML = '<span>A</span><span>B</span><span>C</span>';
panel.appendChild(toolbar);
root.appendChild(panel);
"#;
    write_fixture(directory.path(), &script);
    let out = directory.path().join("preview.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let panel = find_element_by_class(&root, "panel").expect("panel");
    assert_eq!(style_entries(panel, "display")[0]["value"]["value"], "flex");
    let toolbar = find_element_by_class(&root, "toolbar").expect("toolbar");
    let columns = &style_entries(toolbar, "gridTemplateColumns")[0]["value"];
    assert_eq!(columns["kind"], "unresolved");
    assert_eq!(columns["text"], "1fr NaNpx 1fr");
    assert_eq!(
        columns["refinement"]["tracks"],
        serde_json::json!([{"fr":1},"auto",{"fr":1}])
    );
    assert_eq!(toolbar["props"]["style"]["value"]["--track"], "NaNpx");
}

#[test]
fn finite_layout_reads_leave_the_settled_document_untainted() {
    let directory = tempfile::tempdir().expect("tempdir");
    // Same component, but the branch reads only a box the layout bridge proves.
    write_fixture(
        directory.path(),
        &overflow_switch_script("cell.getBoundingClientRect().width > 1000"),
    );
    let out = directory.path().join("layout-known.json");
    let report = directory.path().join("layout-known-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(!expanded.contains("data-dui-layout-read"), "{expanded}");
    assert!(!expanded.contains("layout-read-unknown"), "{expanded}");
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let cell = find_element_by_class(&root, "cell").expect("plain cell");
    let padding = style_entries(cell, "paddingStart")
        .into_iter()
        .find_map(style_length_px);
    assert_eq!(padding, Some(12.0), "{cell}");
}

#[test]
fn native_textarea_height_read_is_finite_while_width_reads_stay_unknown() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '.control { display: block; appearance: auto; font-size: 10px; line-height: normal; padding: 8px; border: 1px solid; margin: 0; box-sizing: content-box; aspect-ratio: auto; } .inline-control { appearance: auto; font-size: 10px; line-height: normal; padding: 8px; border: 1px solid; margin: 0; box-sizing: content-box; aspect-ratio: auto; } .probe { display: block; height: 10px; margin: 0; }';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const field = document.createElement('textarea');
field.className = 'control';
field.setAttribute('rows', '4');
const inline = document.createElement('textarea');
inline.className = 'inline-control';
inline.setAttribute('rows', '3');
const probe = document.createElement('div');
probe.className = 'probe';
root.append(field, inline, probe);
document.body.appendChild(root);
field.setAttribute('data-metrics', [field.offsetHeight, field.offsetWidth, field.getBoundingClientRect().width].join(','));
inline.setAttribute('data-metrics', [inline.offsetHeight, inline.offsetWidth].join(','));
"#,
    );
    let out = directory.path().join("control-height.json");
    let report = directory.path().join("control-height-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("measurement reads");
    let by_api_and_control = |api: &str, index: usize| {
        reads
            .iter()
            .find(|read| {
                read["api"] == api
                    && read["xpath"]
                        .as_str()
                        .is_some_and(|xpath| xpath.ends_with(&format!("textarea[{index}]")))
            })
            .unwrap_or_else(|| panic!("missing {api} for textarea[{index}]: {reads:?}"))
    };
    assert_eq!(
        by_api_and_control("offsetHeight", 1)["answer"],
        66,
        "{reads:?}"
    );
    assert_eq!(
        by_api_and_control("offsetHeight", 1)["status"],
        "known",
        "{reads:?}"
    );
    assert_eq!(
        by_api_and_control("offsetWidth", 1)["status"],
        "unknown",
        "{reads:?}"
    );
    assert_eq!(
        by_api_and_control("offsetWidth", 1)["metricUnavailable"],
        true,
        "{reads:?}"
    );
    assert_eq!(
        by_api_and_control("getBoundingClientRect", 1)["status"],
        "unknown",
        "{reads:?}"
    );
    let inline_height = by_api_and_control("offsetHeight", 2);
    assert_eq!(inline_height["answer"], 54, "{reads:?}");
    assert_eq!(inline_height["status"], "known", "{reads:?}");
    let inline_width = by_api_and_control("offsetWidth", 2);
    assert_eq!(inline_width["status"], "unknown", "{reads:?}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let field = find_element_by_class(&root, "control").expect("control");
    assert_eq!(
        field["props"]["data-metrics"]["value"], "66,NaN,NaN",
        "{field}"
    );
    let inline = find_element_by_class(&root, "inline-control").expect("inline control");
    assert_eq!(
        inline["props"]["data-metrics"]["value"], "54,NaN",
        "{inline}"
    );
    let rounds = report["layoutBridge"]["rounds"]
        .as_array()
        .expect("layout rounds");
    assert!(
        rounds
            .iter()
            .any(|round| round["unresolvedMeasurementEvidence"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|row| row["reasons"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|reason| {
                        reason.as_str().is_some_and(|text| {
                            text.contains("control-average-char-width-unproven")
                        })
                    }))),
        "{report}"
    );
}

#[test]
fn textarea_rows_inside_atomic_inline_flex_keep_only_height_proven() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '.atomic { display: inline-flex; align-items: flex-start; margin: 0; } .control { appearance: auto; font-size: 10px; line-height: normal; padding: 8px; border: 1px solid; margin: 0; box-sizing: content-box; aspect-ratio: auto; }';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const atomic = document.createElement('div');
atomic.className = 'atomic';
const field = document.createElement('textarea');
field.className = 'control';
field.setAttribute('rows', '2');
atomic.appendChild(field);
root.appendChild(atomic);
document.body.appendChild(root);
field.setAttribute('data-metrics', [field.offsetHeight, field.offsetWidth, field.getBoundingClientRect().width, atomic.offsetWidth, atomic.getBoundingClientRect().width].join(','));
"#,
    );
    let out = directory.path().join("atomic-control-height.json");
    let report = directory.path().join("atomic-control-height-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("measurement reads");
    let by_api_and_xpath = |api: &str, suffix: &str| {
        reads
            .iter()
            .find(|read| {
                read["api"] == api
                    && read["xpath"]
                        .as_str()
                        .is_some_and(|xpath| xpath.ends_with(suffix))
            })
            .unwrap_or_else(|| panic!("missing {api} for {suffix}: {reads:?}"))
    };
    let height = by_api_and_xpath("offsetHeight", "textarea[1]");
    assert_eq!(height["status"], "known", "{reads:?}");
    assert_eq!(height["answer"], 42, "{reads:?}");
    for (api, suffix) in [
        ("offsetWidth", "textarea[1]"),
        ("getBoundingClientRect", "textarea[1]"),
        ("offsetWidth", "div[1]"),
        ("getBoundingClientRect", "div[1]"),
    ] {
        assert_eq!(
            by_api_and_xpath(api, suffix)["status"],
            "unknown",
            "{api} {suffix}: {reads:?}"
        );
    }
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let field = find_element_by_class(&root, "control").expect("control");
    assert_eq!(
        field["props"]["data-metrics"]["value"], "42,NaN,NaN,NaN,NaN",
        "{field}"
    );
    let rounds = report["layoutBridge"]["rounds"]
        .as_array()
        .expect("layout rounds");
    assert!(
        rounds
            .iter()
            .any(|round| round["unresolvedMeasurementEvidence"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|row| row["reasons"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|reason| {
                        reason.as_str().is_some_and(|text| {
                            text.contains("control-average-char-width-unproven")
                        })
                    }))),
        "{report}"
    );
}

#[test]
fn stretched_flex_item_supplies_atomic_inline_percentage_height() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = 'body { margin: 0; font-family: monospace; font-size: 16px; line-height: 24px; } .row { display: flex; margin: 0; } .item { padding: 4px 0; margin: 0; } .rule { display: inline-block; width: 1px; height: 100%; min-height: 1em; margin: 0 8px; } .sibling { width: 20px; height: 40px; }';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const row = document.createElement('div');
row.className = 'row';
const item = document.createElement('section');
item.className = 'item';
const rule = document.createElement('span');
rule.className = 'rule';
item.appendChild(rule);
const sibling = document.createElement('aside');
sibling.className = 'sibling';
row.append(item, sibling);
root.appendChild(row);
document.body.appendChild(root);
rule.setAttribute('data-metrics', [item.offsetHeight, rule.offsetHeight, rule.getBoundingClientRect().height].join(','));
"#,
    );
    let out = directory.path().join("atomic-percentage-height.json");
    let report = directory
        .path()
        .join("atomic-percentage-height-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let rule = find_element_by_class(&root, "rule").expect("rule");
    assert_eq!(rule["props"]["data-metrics"]["value"], "40,32,32", "{rule}");
}

#[test]
fn backface_visibility_preserves_flat_rects_but_not_3d_proofs() {
    for (parent, child, proven) in [
        ("", "", true),
        ("", "backface-visibility:hidden", true),
        ("accent-color:blue", "backface-visibility:hidden", true),
        ("", "-webkit-backface-visibility:visible", true),
        (
            "",
            "backface-visibility:hidden;-webkit-backface-visibility:hidden",
            true,
        ),
        (
            "transform-style:preserve-3d",
            "backface-visibility:hidden",
            false,
        ),
        (
            "-webkit-transform-style:preserve-3d",
            "-webkit-backface-visibility:hidden",
            false,
        ),
        (
            "",
            "backface-visibility:hidden;transform:rotateY(180deg)",
            false,
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style = document.createElement('style');
style.textContent = 'main{{{parent}}}.cell{{width:73px;height:20px;{child}}}';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const cell = document.createElement('div');
cell.className = 'cell';
root.appendChild(cell);
document.body.appendChild(root);
root.dataset.measured = String(cell.getBoundingClientRect().width);
"#
            ),
        );
        let out = directory.path().join("model.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let panel = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            panel["props"]["data-measured"]["value"],
            if proven { "73" } else { "NaN" },
            "{parent} {child}"
        );
        assert_eq!(
            response["execution"]["verification"].is_null(),
            proven,
            "{parent} {child}"
        );
        if !child.is_empty() {
            let cell = find_element_by_class(&root, "cell").expect("cell");
            assert!(
                cell["unmodeledStyle"]
                    .as_array()
                    .expect("style evidence")
                    .iter()
                    .any(|entry| {
                        entry["cssProperty"]
                            .as_str()
                            .is_some_and(|name| name.ends_with("backface-visibility"))
                            && entry["affectsPaint"] == true
                    }),
                "{cell}"
            );
        }
    }
}

#[test]
fn unknown_stylesheet_property_names_do_not_make_layout_reads_unknown() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const status = document.createElement('p');
const clip = document.createElement('div');
clip.className = 'clip';
const wide = document.createElement('div');
wide.className = 'wide';
clip.appendChild(wide);
root.append(status, clip);
document.body.appendChild(root);
if (clip.offsetWidth < clip.scrollWidth) status.setAttribute('data-overflow', 'yes');
"#,
    );
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title><style>.clip { width: 40px; height: 10px; overflow: hidden; webkit-user-select: none; -moz-user-select: none; definitely-unknown-fixture-property: 1; -webkit-user-select: none; --fixture-custom: 1; cursor: pointer; } .wide { width: 120px; height: 10px; }</style></head><body><div id="root"></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("client shell with initial stylesheet");
    let out = directory.path().join("unknown-properties.json");
    let report = directory.path().join("unknown-properties-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let status = find_element_by_tag(&root, "p").expect("status");
    assert_eq!(status["props"]["data-overflow"]["value"], "yes", "{status}");
    let clip = find_element_by_class(&root, "clip").expect("clip");
    let unmodeled: Vec<&str> = clip["unmodeledStyle"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry["cssProperty"].as_str())
        .collect();
    assert!(
        unmodeled.contains(&"-webkit-user-select"),
        "accepted prefixed names remain cascade evidence: {clip}"
    );
    assert!(
        unmodeled.contains(&"cursor"),
        "valid unmodeled standard properties remain evidence: {clip}"
    );
    for dropped in [
        "webkit-user-select",
        "-moz-user-select",
        "definitely-unknown-fixture-property",
    ] {
        assert!(
            !unmodeled.contains(&dropped),
            "{dropped} must drop at parse time: {clip}"
        );
    }
}

/// Neutral fixture for #943: a clipping container measures `offsetWidth < scrollWidth` and
/// branches. Its overflow comes from a box, so the layout bridge proves every value the
/// branch reads; paint-only values the cascade cannot resolve (custom-property colors) do not
/// make a box unproven. The values are what Chrome reports for the same markup.
#[test]
fn proven_overflow_branch_matches_the_reference_engine() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.frame { position: relative; padding-left: 5px; scrollbar-width: thin; -webkit-backdrop-filter: blur(var(--missing-blur)); border-color: var(--missing-border); color: var(--missing-fg); } .clip { width: 40px; height: 10px; overflow: hidden; margin-left: 7px; border-left: 2px solid; border-color: var(--missing-border); } .wide { width: 120px; height: 10px; } .status { height: 4px; } .gone { display: none; width: 50px; height: 5px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.className = 'frame';
const status = document.createElement('p');
status.className = 'status';
const clip = document.createElement('div');
clip.className = 'clip';
const wide = document.createElement('div');
wide.className = 'wide';
clip.appendChild(wide);
const gone = document.createElement('section');
gone.className = 'gone';
root.append(status, clip, gone);
document.body.appendChild(root);
clip.setAttribute('data-metrics', [clip.offsetWidth, clip.clientWidth, clip.scrollWidth, clip.offsetLeft, clip.clientLeft, status.getBoundingClientRect().height].join(','));
gone.setAttribute('data-metrics', [gone.getBoundingClientRect().width, gone.offsetWidth, gone.getClientRects().length].join(','));
if (clip.offsetWidth < clip.scrollWidth) status.setAttribute('data-overflow', 'yes');
new ResizeObserver((entries) => {
  const rect = entries[0].contentRect;
  root.setAttribute('data-content-origin', [rect.x, rect.y].join(','));
}).observe(root);
"#,
    );
    let out = directory.path().join("proven-overflow.json");
    let report = directory.path().join("proven-overflow-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let clip = find_element_by_class(&root, "clip").expect("clip");
    // offsetWidth 40 + 2px border, clientWidth 40, scrollWidth from the 120px child,
    // offsetLeft from the positioned frame's padding edge (5px padding + 7px margin).
    assert_eq!(
        clip["props"]["data-metrics"]["value"], "42,40,120,12,2,4",
        "{clip}"
    );
    let gone = find_element_by_class(&root, "gone").expect("hidden section");
    assert_eq!(gone["props"]["data-metrics"]["value"], "0,0,0", "{gone}");
    let status = find_element_by_class(&root, "status").expect("status");
    assert_eq!(status["props"]["data-overflow"]["value"], "yes", "{status}");
    let frame = find_element_by_class(&root, "frame").expect("frame");
    assert_eq!(
        frame["props"]["data-content-origin"]["value"], "5,0",
        "{frame}"
    );
}

/// The same branch on a box whose geometry the layout cannot prove (an unmodeled property
/// that can change layout) still answers NaN and leaves the screen unverified.
#[test]
fn unprovable_box_stays_nan_and_the_screen_unverified() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.clip { width: 40px; height: 10px; overflow: hidden; content-visibility: auto; } .wide { width: 120px; height: 10px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const status = document.createElement('p');
const clip = document.createElement('div');
clip.className = 'clip';
const wide = document.createElement('div');
wide.className = 'wide';
clip.appendChild(wide);
root.append(status, clip);
document.body.appendChild(root);
if (clip.offsetWidth < clip.scrollWidth) status.setAttribute('data-overflow', 'yes');
"#,
    );
    let out = directory.path().join("unprovable.json");
    let report = directory.path().join("unprovable-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let report = report_json(&report);
    let answers = &report["measurementReads"]["nonFiniteAnswers"];
    assert_eq!(answers["first"]["api"], "offsetWidth", "{answers}");
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(!expanded.contains("data-overflow"), "{expanded}");
}

#[test]
fn scroll_metrics_exclude_only_proven_clipped_or_viewport_fixed_content() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '* { backface-visibility:hidden; -webkit-backface-visibility:hidden; } .port { position:relative; width:100px; height:40px; overflow:auto; } .layer { width:20px; height:10px; } .clip { overflow:hidden; } .positioned { position:relative; } .fixed { position:fixed; left:1000px; top:0; width:20px; height:10px; } .absolute { position:absolute; left:1000px; top:0; width:20px; height:10px; } .transform { transform:translateZ(0); }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
for (const [portClass, layerClass, content] of [
    ['', 'clip positioned', 'text'],
    ['', 'clip', 'text'],
    ['', '', 'fixed'],
    ['transform', '', 'fixed'],
    ['', '', 'text'],
    ['', 'clip', 'absolute'],
    ['', 'clip positioned', 'absolute'],
    ['', 'clip positioned', 'break'],
    ['', '', 'break'],
]) {
    const port = document.createElement('div');
    port.className = 'port ' + portClass;
    const layer = document.createElement('div');
    layer.className = 'layer ' + layerClass;
    const item = document.createElement('div');
    if (content === 'break') item.appendChild(document.createElement('br'));
    else if (content === 'text') item.textContent = 'unmeasured text beyond the clip';
    else item.className = content;
    layer.appendChild(item);
    port.appendChild(layer);
    root.appendChild(port);
}
for (const port of root.children) void port.scrollWidth;
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads")
        .iter()
        .filter(|r| r["api"] == "scrollWidth")
        .collect::<Vec<_>>();
    assert_eq!(reads.len(), 9, "{reads:?}");
    for (read, known) in reads
        .iter()
        .zip([true, true, true, false, false, false, true, true, false])
    {
        if known {
            assert_eq!(read["answer"], 100, "{reads:?}");
        } else {
            assert_eq!(read["status"], "unknown", "{reads:?}");
            assert_eq!(read["metricUnavailable"], true, "{reads:?}");
        }
    }
}

/// Layout is not local: a box whose own styles are all proven still moves when an earlier
/// sibling's size is unknown. The unknown taints its whole layout scope, so a read of the
/// later box answers NaN. An unknown inside an absolutely positioned subtree changes no box
/// outside it, so the same read stays answered when the unknown moves there.
#[test]
fn unknown_box_taints_its_layout_scope_but_not_outside_an_out_of_flow_subtree() {
    let script = |unknown_class: &str| {
        format!(
            r#"
const style = document.createElement('style');
style.textContent = '.frame {{ position: relative; }} .unknown {{ width: 40px; height: 10px; content-visibility: auto; }} .layer {{ position: absolute; top: 0; left: 0; width: 30px; height: 30px; }} .probe {{ width: 20px; height: 6px; }} .plain {{ font-feature-settings: "tnum"; transform: translateX(var(--missing-shift)); }}';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.className = 'frame';
const layer = document.createElement('div');
layer.className = 'layer';
const first = document.createElement('div');
first.className = '{unknown_class}';
const inner = document.createElement('div');
inner.className = 'unknown';
layer.appendChild(inner);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(layer, first, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (top === top) probe.setAttribute('data-top', String(probe.offsetTop));
"#
        )
    };
    // The earlier in-flow sibling carries the unknown: the probe's position is not proven.
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &script("unknown"));
    let out = directory.path().join("tainted.json");
    let report = directory.path().join("tainted-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    let answers = &report["measurementReads"]["nonFiniteAnswers"];
    assert_eq!(
        answers["first"]["api"], "getBoundingClientRect",
        "{answers}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(!expanded.contains("data-top"), "{expanded}");

    // Only the absolutely positioned layer holds a layout unknown: the probe is answered,
    // and its offsetTop is what Chrome reports (the empty sibling above it has no height).
    // The sibling's font-feature-settings only changes text advances, and its unresolved
    // transform only moves its own subtree, so neither taints the probe.
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &script("plain"));
    let out = directory.path().join("isolated.json");
    let report = directory.path().join("isolated-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(probe["props"]["data-top"]["value"], "0", "{probe}");
}

/// CSS Overflow 4 §webkit-line-clamp: a proven vertical legacy clamp is a block
/// line-clamp container (`maxLines`). Chrome 158 offsetHeight for the nine cases:
/// 20, 40, 20, 40, 20, 40, 20, 20, 20. The horizontal box, the block child, the
/// unmodeled content visibility and the visible-overflow clamp stay unknown.
#[test]
fn legacy_clamp_answers_proven_clamps_from_layout() {
    let dir = tempfile::tempdir().expect("tempdir");
    write_fixture(
        dir.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = [
  '.case{position:fixed;top:0;left:0;width:240px}',
  '.label{display:-webkit-box;overflow:hidden;-webkit-box-orient:vertical;-webkit-line-clamp:2;line-height:20px}',
  '.horizontal{-webkit-box-orient:horizontal}',
  '.other{content-visibility:auto}',
  '.narrow{width:32px}',
  '.noclip{overflow:visible}',
  '.one{-webkit-line-clamp:1}'
].join('');
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
for (const [extra, content] of [
  ['', 'Short <span>label</span>'],
  ['', 'First<br>Second'],
  ['one', 'First<br>Second'],
  ['narrow', 'one two three four five six'],
  ['horizontal', 'Short'],
  ['', 'First<div>block</div>'],
  ['other', 'Short'],
  ['noclip', 'Short'],
  ['one', 'First<br><img width="10" height="10">']
]) {
  const panel = document.createElement('section');
  panel.className = 'case';
  panel.innerHTML = '<div class="label ' + extra + '">' + content + '</div>';
  root.appendChild(panel);
  void panel.firstElementChild.offsetHeight;
}
"#,
    );
    let out = dir.path().join("expanded.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_execute_with_report(dir.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&report);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("measurements");
    assert_eq!(reads.len(), 9);
    for (index, answer) in [(0, 20), (1, 40), (2, 20), (3, 40), (8, 20)] {
        assert_eq!(reads[index]["answer"], answer, "{index}: {reads:?}");
    }
    for read in &reads[4..8] {
        assert_eq!(read["status"], "unknown", "{read}");
    }
}

#[test]
fn text_indent_reset_only_unblocks_proven_measurements() {
    for (indent, known) in [("0", true), ("0px", true), ("2em", true)] {
        let directory = tempfile::tempdir().expect("tempdir");
        let script = r#"
const sheet = document.createElement('style');
sheet.textContent = '.probe { width: 74px; height: 28px; text-indent: INDENT; }';
document.head.appendChild(sheet);
const probe = document.createElement('main');
probe.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
probe.className = 'probe';
document.body.appendChild(probe);
const measured = probe.offsetWidth;
if (Number.isFinite(measured)) probe.setAttribute('data-width', String(measured));
"#;
        write_fixture(directory.path(), &script.replace("INDENT", indent));
        let out = directory.path().join("out.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let evidence = report_json(&report);
        let read = &evidence["measurementReads"]["reads"][0];
        assert_eq!(read["api"], "offsetWidth");
        assert_eq!(
            read["status"],
            if known { "known" } else { "unknown" },
            "{indent}: {read}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let probe = find_element_by_class(&root, "probe").expect("probe");
        assert_eq!(
            probe["props"]["data-width"]["value"].as_str(),
            known.then_some("74")
        );
    }
}

/// Spec-inert unmodeled winners remain cascade evidence, but they no longer make an
/// otherwise proven box unreadable. `spacing-leaf` also covers display applicability:
/// a non-initial inherited value on a leaf cannot inherit into any element descendant.
#[test]
fn spec_inert_unmodeled_declarations_unblock_layout_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = [
  '.paint{width:40px;height:10px;border-image:none}',
  '.line{width:41px;height:10px;line-break:auto}',
  '.indent{width:42px;height:10px;text-indent:0}',
  '.spacing-zero{width:43px;height:10px;border-spacing:0px}',
  '.spacing-leaf{display:block;width:44px;height:10px;border-spacing:2px}'
].join('');
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
for (const className of ['paint', 'line', 'indent', 'spacing-zero', 'spacing-leaf']) {
  const probe = document.createElement('div');
  probe.className = className;
  root.appendChild(probe);
}
for (const probe of root.children) {
  const width = probe.offsetWidth;
  if (Number.isFinite(width)) probe.setAttribute('data-width', String(width));
}
"#,
    );
    let out = directory.path().join("spec-inert.json");
    let report = directory.path().join("spec-inert-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let reads = evidence["measurementReads"]["reads"]
        .as_array()
        .expect("measurement reads");
    assert_eq!(reads.len(), 5, "{reads:?}");
    for (read, answer) in reads.iter().zip([40.0, 41.0, 42.0, 43.0, 44.0]) {
        assert_eq!(read["api"], "offsetWidth");
        assert_eq!(read["status"], "known", "{read}");
        assert_eq!(read["answer"], answer, "{read}");
    }

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    for (class, property, layout_evidence, width) in [
        ("paint", "border-image", false, "40"),
        ("line", "line-break", true, "41"),
        ("spacing-zero", "border-spacing", true, "43"),
        ("spacing-leaf", "border-spacing", true, "44"),
    ] {
        let element = find_element_by_class(&root, class).expect(class);
        assert_eq!(element["props"]["data-width"]["value"], width, "{element}");
        let entries: Vec<&Value> = element["unmodeledStyle"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|entry| entry["cssProperty"] == property)
            .collect();
        assert_eq!(entries.len(), 1, "{class}: {element}");
        assert_eq!(entries[0]["affectsLayout"], layout_evidence, "{entries:?}");
    }

    // `text-indent` is a modeled property now, so the literal zero winner never
    // reaches the unmodeled discharge path: it cascades into the `textIndent`
    // model property with no unmodeled residue, and the layout engine itself
    // applies the zero indent. The read still answers because the box geometry
    // is explicit.
    let indent = find_element_by_class(&root, "indent").expect("indent");
    assert_eq!(indent["props"]["data-width"]["value"], "42", "{indent}");
    let unmodeled_indent: Vec<&Value> = indent["unmodeledStyle"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["cssProperty"] == "text-indent")
        .collect();
    assert!(unmodeled_indent.is_empty(), "{indent}");
    let modeled_indent: Vec<&Value> = indent["style"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["property"] == "textIndent")
        .collect();
    assert_eq!(modeled_indent.len(), 1, "{indent}");
    assert_eq!(
        modeled_indent[0]["value"],
        serde_json::json!({"kind": "length", "unit": "px", "value": 0}),
        "{indent}"
    );
}

/// An undecided scroll-indicator declaration stays visible as modeled unresolved
/// evidence. The property applies to scroll containers only, so a box that cannot be
/// one keeps its layout reads proven.
#[test]
fn undecided_scrollbar_evidence_keeps_layout_reads_proven() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (scrollbar-width: thin){*{scrollbar-width:thin}} .probe{width:40px;height:10px}';
document.head.appendChild(sheet);
const probe = document.createElement('main');
probe.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
probe.className = 'probe';
document.body.appendChild(probe);
const width = probe.offsetWidth;
if (Number.isFinite(width)) probe.setAttribute('data-width', String(width));
"#,
    );
    let out = directory.path().join("undecided-scrollbar.json");
    let report = directory.path().join("undecided-scrollbar-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let read = &evidence["measurementReads"]["reads"][0];
    assert_eq!(read["api"], "offsetWidth");
    assert_eq!(read["status"], "known", "{read}");
    assert_eq!(read["answer"], 40.0, "{read}");

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(probe["props"]["data-width"]["value"], "40", "{probe}");
    let entries: Vec<&Value> = probe["style"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| {
            entry["property"] == "scrollbarWidth" && entry["value"]["kind"] == "unresolved"
        })
        .collect();
    assert_eq!(entries.len(), 1, "{probe}");
    assert!(
        entries[0]["value"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("@supports")),
        "{entries:?}"
    );
}

/// CSS Scrollbars 1 §3 and CSS Overflow 3 §5.1: the scroll-indicator thickness applies
/// to scroll containers only. Undecided `@supports` evidence on inline elements folded
/// into an ancestor's inline content cannot change any box geometry, so siblings in the
/// same flow must stay fully proven.
#[test]
fn undecided_scrollbar_evidence_on_folded_inline_keeps_flow_siblings_proven() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (scrollbar-width: thin){*{scrollbar-width:thin;scrollbar-color:#444 transparent}} body{margin:0} widget-host{display:inline} .inner-block{display:block;width:50px;height:20px} .row{display:flex;width:320px;height:40px}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
const host = document.createElement('widget-host');
const inner = document.createElement('div');
inner.className = 'inner-block';
host.appendChild(inner);
root.appendChild(host);
const row = document.createElement('div');
row.className = 'row';
root.appendChild(row);
const rect = row.getBoundingClientRect();
if (Number.isFinite(rect.width) && Number.isFinite(rect.height)) {
  row.setAttribute('data-box', String(rect.width) + 'x' + String(rect.height));
}
"#,
    );
    let out = directory.path().join("folded-inline.json");
    let report = directory.path().join("folded-inline-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
    let read = &evidence["measurementReads"]["reads"][0];
    assert_eq!(read["api"], "getBoundingClientRect");
    assert_eq!(read["status"], "known", "{read}");

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let row = find_element_by_class(&root, "row").expect("row");
    assert_eq!(row["props"]["data-box"]["value"], "320x40", "{row}");
}

/// Inherited undecided scroll-indicator evidence: `scrollbar-color` inherits per CSS
/// Scrollbars 1 §2 but is paint-only, and `scrollbar-width` reserves space in scroll
/// containers only. Neither can change the geometry of non-scroll-container descendants.
#[test]
fn undecided_inherited_scrollbar_evidence_keeps_descendant_reads_proven() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (scrollbar-width: thin){html{scrollbar-width:thin;scrollbar-color:#444 transparent}} body{margin:0} .probe{width:40px;height:10px;display:block}';
document.head.appendChild(sheet);
const probe = document.createElement('main');
probe.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
probe.className = 'probe';
document.body.appendChild(probe);
const width = probe.offsetWidth;
if (Number.isFinite(width)) probe.setAttribute('data-width', String(width));
"#,
    );
    let out = directory.path().join("inherited-scrollbar.json");
    let report = directory.path().join("inherited-scrollbar-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
    let read = &evidence["measurementReads"]["reads"][0];
    assert_eq!(read["api"], "offsetWidth");
    assert_eq!(read["status"], "known", "{read}");
    assert_eq!(read["answer"], 40.0, "{read}");
}

/// The same undecided thickness evidence on a proven scroll container must stay honest:
/// the classic-scrollbar reservation is genuinely undecided there, so content-box reads
/// in the inline axis cannot be proven while the outer border box stays proven.
#[test]
fn undecided_scrollbar_evidence_on_scroll_container_keeps_outer_box_proven() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (scrollbar-width: thin){.scroller{scrollbar-width:thin}} body{margin:0} .scroller{width:200px;height:100px;overflow:auto;display:block} .after{width:50px;height:10px;display:block}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
const scroller = document.createElement('div');
scroller.className = 'scroller';
root.appendChild(scroller);
const after = document.createElement('div');
after.className = 'after';
root.appendChild(after);
const rect = scroller.getBoundingClientRect();
const afterRect = after.getBoundingClientRect();
if (Number.isFinite(rect.width) && Number.isFinite(afterRect.y)) {
  root.setAttribute('data-box', String(rect.width) + '/' + String(afterRect.y));
}
"#,
    );
    let out = directory.path().join("scroll-container.json");
    let report = directory.path().join("scroll-container-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    let reads = evidence["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    let border_box = reads
        .iter()
        .find(|read| read["api"] == "getBoundingClientRect")
        .expect("border box read");
    assert_eq!(border_box["status"], "known", "{border_box}");
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
}

/// Paint-only and interaction-only undecided evidence stays visible too. Neither
/// can change the geometry measured by the bridge.
#[test]
fn undecided_inert_unmodeled_evidence_stays_visible_without_blocking_layout_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (scrollbar-color: red transparent){*{scrollbar-color:red transparent;cursor:wait}} .probe{width:40px;height:10px}';
document.head.appendChild(sheet);
const probe = document.createElement('main');
probe.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
probe.className = 'probe';
document.body.appendChild(probe);
const width = probe.offsetWidth;
if (Number.isFinite(width)) probe.setAttribute('data-width', String(width));
"#,
    );
    let out = directory.path().join("undecided-inert.json");
    let report = directory.path().join("undecided-inert-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    assert_eq!(evidence["measurementReads"]["reads"][0]["status"], "known");

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    // scrollbar-color is modeled as a paint-only property, so its undecided winner is a
    // modeled unresolved value; cursor stays unmodeled evidence. Both stay visible.
    assert!(
        probe["style"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|entry| entry["property"] == "scrollbarColor"
                && entry["value"]["kind"] == "unresolved"
                && entry["value"]["reason"]
                    .as_str()
                    .is_some_and(|reason| reason.contains("@supports"))),
        "scrollbar-color evidence missing from {probe}"
    );
    assert!(
        probe["unresolvedStyle"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|entry| entry["cssProperty"] == "cursor"),
        "cursor evidence missing from {probe}"
    );
}

/// The same undecided cascade evidence still blocks a read when the spec-derived
/// table does not rule out the unmodeled property's layout effect.
#[test]
fn undecided_layout_affecting_unmodeled_evidence_still_blocks_layout_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (scrollbar-width: thin){.probe{line-break:strict}} .probe{width:40px;height:10px}';
document.head.appendChild(sheet);
const probe = document.createElement('main');
probe.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
probe.className = 'probe';
document.body.appendChild(probe);
const width = probe.offsetWidth;
if (Number.isFinite(width)) probe.setAttribute('data-width', String(width));
"#,
    );
    let out = directory.path().join("undecided-layout.json");
    let report = directory.path().join("undecided-layout-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    let read = &evidence["measurementReads"]["reads"][0];
    assert_eq!(read["api"], "offsetWidth");
    assert_eq!(read["status"], "unknown", "{read}");
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert!(probe["props"]["data-width"].is_null(), "{probe}");
    let entries: Vec<&Value> = probe["unresolvedStyle"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["cssProperty"] == "line-break")
        .collect();
    assert_eq!(entries.len(), 1, "{probe}");
    assert!(
        entries[0]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("@supports")),
        "{entries:?}"
    );
}

/// Values that merely look close to the spec initial value still guard. So do a
/// non-initial inherited value on an ancestor and every CSS-wide or substituted form.
#[test]
fn non_initial_substituted_and_inherited_values_keep_layout_guards() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = [
  '.strict{width:50px;height:10px;line-break:strict}',
  '.spacing-var{width:51px;height:10px;--amount:0px;border-spacing:var(--amount)}',
  '.indent-inherit{width:52px;height:10px;text-indent:inherit}',
  '.indent-unset{width:53px;height:10px;text-indent:unset}',
  '.indent-revert{width:54px;height:10px;text-indent:revert}',
  '.indent-initial{width:55px;height:10px;text-indent:initial}',
  '.spacing-table{display:table;width:56px;height:10px;border-spacing:2px}',
  '.spacing-parent{display:block;border-spacing:2px}',
  '.spacing-parent .child{display:table;width:57px;height:10px}'
].join('');
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
const reads = [];
for (const className of [
  'strict',
  'spacing-var',
  'indent-inherit',
  'indent-unset',
  'indent-revert',
  'indent-initial',
  'spacing-table'
]) {
  const probe = document.createElement('div');
  probe.className = className;
  root.appendChild(probe);
  reads.push(probe);
}
const parent = document.createElement('div');
parent.className = 'spacing-parent';
const child = document.createElement('div');
child.className = 'child';
parent.appendChild(child);
root.appendChild(parent);
reads.push(child);
for (const probe of reads) void probe.offsetWidth;
"#,
    );
    let out = directory.path().join("still-guarded.json");
    let report = directory.path().join("still-guarded-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    let reads = evidence["measurementReads"]["reads"]
        .as_array()
        .expect("measurement reads");
    assert_eq!(reads.len(), 8, "{reads:?}");
    for read in reads {
        assert_eq!(read["api"], "offsetWidth");
        assert_eq!(read["status"], "unknown", "{read}");
    }
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let substituted = find_element_by_class(&root, "spacing-var").expect("spacing-var");
    let entries: Vec<&Value> = substituted["unmodeledStyle"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["cssProperty"] == "border-spacing")
        .collect();
    assert_eq!(entries.len(), 1, "{substituted}");
    assert!(
        entries[0]["text"]
            .as_str()
            .is_some_and(|text| text.contains("var(--amount")),
        "{entries:?}"
    );
    assert_eq!(entries[0]["substitutedValue"], "0px", "{entries:?}");
}

/// Dependency-scoped taint: a later in-flow block sibling cannot move an earlier block.
/// The list and overflow-wrap declarations before the probe are independently proven
/// inapplicable here (`list-style:none` creates no marker, and every measured word fits).
#[test]
fn later_block_unknown_and_proven_inapplicable_properties_do_not_taint_earlier_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'ul { list-style: none; margin: 0; padding: 0; } a { overflow-wrap: break-word; } .probe { width: 20px; height: 6px; } .unknown { width: 30px; height: 8px; content-visibility: auto; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const list = document.createElement('ul');
const item = document.createElement('li');
const link = document.createElement('a');
link.href = '#';
link.textContent = 'short link';
item.appendChild(link);
list.appendChild(item);
const probe = document.createElement('div');
probe.className = 'probe';
const unknown = document.createElement('div');
unknown.className = 'unknown';
root.append(list, probe, unknown);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (top === top) probe.setAttribute('data-top', String(top));
"#,
    );
    let out = directory.path().join("dependency-scoped.json");
    let report = directory.path().join("dependency-scoped-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert!(
        probe["props"]["data-top"]["value"].as_str().is_some(),
        "{probe}"
    );
}

#[test]
fn break_word_uses_each_anonymous_block_including_folded_inline_text() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'body { margin: 0; } .words { overflow-wrap: break-word; width: 50px; font: 20px/20px monospace; } .bar { height: 6px; } .probe { height: 2px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const words = document.createElement('div');
words.className = 'words';
const label = document.createElement('span');
label.textContent = 'abc';
const bar = document.createElement('div');
bar.className = 'bar';
words.append('a', label, bar, 'abcdefgh');
const probe = document.createElement('div');
probe.className = 'probe';
root.append(words, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (Number.isFinite(top)) probe.setAttribute('data-top', String(top));
"#,
    );
    let out = directory.path().join("mixed-lines.json");
    let report = directory.path().join("mixed-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(probe["props"]["data-top"]["value"], "66", "{probe}");
}

/// `overflow-wrap: break-word` breaks an otherwise unbreakable word only when it would
/// overflow its line box. The broken lines change the height of following normal flow.
#[test]
fn break_word_breaks_long_words_and_moves_later_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'body { margin: 0; } .words { word-wrap: break-word; } .measure { width: 50px; font: 20px/20px monospace; } .probe { width: 20px; height: 6px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const words = document.createElement('div');
words.className = 'words';
const measure = document.createElement('div');
measure.className = 'measure';
measure.textContent = 'abcdefghijklmnopq';
words.appendChild(measure);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(words, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (top === top) probe.setAttribute('data-top', String(top));
"#,
    );
    let out = directory.path().join("break-word-layout.json");
    let report = directory.path().join("break-word-layout-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(probe["props"]["data-top"]["value"], "100", "{probe}");
}

#[test]
fn anywhere_inherits_breaks_and_keeps_unsupported_intrinsic_reads_unknown() {
    for (style, label, inline, expected) in [
        ("", "abcdefghijklmnopq", None, Some("100")),
        (
            "overflow-wrap:normal",
            "abcdefghijklmnopq",
            None,
            Some("20"),
        ),
        ("white-space:nowrap", "abcdefghijklmnopq", None, Some("20")),
        ("letter-spacing:1px", "abc", None, None),
        ("", "한글", None, None),
        ("", "abcdefghijklmnopq", Some(""), Some("100")),
        ("", "abcdefghijklmnopq", Some("padding-left:3px"), None),
        ("", "abcdefghijklmnopq", Some("display:inline-block"), None),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        let content = match inline {
            None => format!("line.textContent = '{label}';"),
            Some(css) => format!(
                "const token = document.createElement('span'); token.style.cssText = '{css}'; token.textContent = '{label}'; line.appendChild(token);"
            ),
        };
        let script = format!(
            r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.style.overflowWrap = 'anywhere';
const line = document.createElement('div');
line.className = 'measured-line';
line.style.cssText = 'width:50px;font-size:20px;line-height:20px;font-family:monospace;{style}';
{content}
root.appendChild(line);
document.body.appendChild(root);
line.setAttribute('data-height', String(line.offsetHeight));
"#
        );
        write_fixture(directory.path(), &script);
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("run.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let details = report_json(&report);
        let reads = &details["measurementReads"];
        assert_eq!(
            reads["nonFiniteAnswers"]["count"],
            u64::from(expected.is_none()),
            "{style} {label} {inline:?} {reads}"
        );
        if let Some(height) = expected {
            let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
            assert_eq!(
                find_element_by_class(&root, "measured-line").expect("line")["props"]["data-height"]
                    ["value"],
                height,
                "{style} {label} {root}"
            );
        }
    }
}

/// Inline-level replaced boxes use the bottom margin edge as their baseline (CSS 2.1
/// §10.8.1), and their horizontal margins take space in the line. Geometry measured in
/// Chrome: svg (7,4,16,16), probe top 34 with margin 4px 5px 6px 7px. The deterministic
/// measurer's strut descent makes the same structural line 32.5px tall.
#[test]
fn inline_replaced_margins_use_bottom_margin_edge_baseline() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'body { margin: 0; font: 16px/24px sans-serif; } svg { width: 16px; height: 16px; } .m { margin: 4px 5px 6px 7px; } .probe { height: 2px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const line = document.createElement('div');
const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
svg.setAttribute('viewBox', '0 0 16 16');
svg.setAttribute('class', 'm');
const rect = document.createElementNS('http://www.w3.org/2000/svg', 'rect');
rect.setAttribute('width', '16');
rect.setAttribute('height', '16');
svg.appendChild(rect);
line.appendChild(svg);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(line, probe);
document.body.appendChild(root);
const svgRect = svg.getBoundingClientRect();
const probeRect = probe.getBoundingClientRect();
if (Number.isFinite(svgRect.x)) svg.setAttribute('data-x', String(svgRect.x));
if (Number.isFinite(svgRect.y)) svg.setAttribute('data-y', String(svgRect.y));
if (Number.isFinite(probeRect.y)) probe.setAttribute('data-y', String(probeRect.y));
"#,
    );
    let out = directory.path().join("replaced-margin.json");
    let report = directory.path().join("replaced-margin-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let svg = find_element_by_class(&root, "m").expect("svg");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(svg["props"]["data-x"]["value"], "7", "{svg}");
    assert_eq!(svg["props"]["data-y"]["value"], "4", "{svg}");
    assert_eq!(probe["props"]["data-y"]["value"], "32.5", "{probe}");
}

/// A direct-child replaced float at the start of an atomic inline box is out of flow.
/// When its negative margin keeps it inside the box's padding, it does not consume inline
/// width or shift the following label (CSS 2.1 §9.5 and §10.6.7). Geometry measured in
/// Chrome: input (0,4,16,16), label x 24, probe top 26.
#[test]
fn negative_margin_float_inside_atomic_inline_is_extracted_without_shifting_label() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'body { margin: 0; font: 16px/24px sans-serif; } .check { display: inline-block; padding-left: 24px; min-height: 24px; margin-bottom: 2px; box-sizing: border-box; } .in { display: inline-block; float: left; margin: 4px 0 0 -24px; width: 16px; height: 16px; padding: 0; border: 0; appearance: none; } .lab { display: inline-block; } .probe { height: 6px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const check = document.createElement('div');
check.className = 'check';
const input = document.createElement('input');
input.type = 'checkbox';
input.className = 'in';
const label = document.createElement('label');
label.className = 'lab';
label.textContent = 'Label';
check.append(input, label);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(check, probe);
document.body.appendChild(root);
const inputRect = input.getBoundingClientRect();
const labelRect = label.getBoundingClientRect();
const probeRect = probe.getBoundingClientRect();
if (Number.isFinite(inputRect.x)) input.setAttribute('data-x', String(inputRect.x));
if (Number.isFinite(inputRect.y)) input.setAttribute('data-y', String(inputRect.y));
if (Number.isFinite(labelRect.x)) label.setAttribute('data-x', String(labelRect.x));
if (Number.isFinite(probeRect.y)) probe.setAttribute('data-y', String(probeRect.y));
"#,
    );
    let out = directory.path().join("float-inline-atomic.json");
    let report = directory.path().join("float-inline-atomic-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let input = find_element_by_class(&root, "in").expect("input");
    let label = find_element_by_class(&root, "lab").expect("label");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(input["props"]["data-x"]["value"], "0", "{input}");
    assert_eq!(input["props"]["data-y"]["value"], "4", "{input}");
    assert_eq!(label["props"]["data-x"]["value"], "24", "{label}");
    assert_eq!(probe["props"]["data-y"]["value"], "26", "{probe}");
}

/// An empty absolutely stretched grid container has a definite size independent of its
/// tracks. With no grid items, even an undecomposed grid-template cannot affect layout.
#[test]
fn empty_stretched_grid_overlay_does_not_taint_container_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'body { margin: 0; } :root { --tracks: ". trailing" 1fr "leading ." auto / 1fr auto; } .scroller { position: relative; width: 100px; } .content { height: 10px; } .tracks { position: absolute; inset: 0; display: grid; grid-template: var(--tracks); }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const scroller = document.createElement('div');
scroller.className = 'scroller';
const content = document.createElement('div');
content.className = 'content';
const tracks = document.createElement('div');
tracks.className = 'tracks';
scroller.append(content, tracks);
root.appendChild(scroller);
document.body.appendChild(root);
if (tracks.clientWidth === tracks.clientWidth) {
  tracks.setAttribute('data-client-width', String(tracks.clientWidth));
}
"#,
    );
    let out = directory.path().join("empty-grid-overlay.json");
    let report = directory.path().join("empty-grid-overlay-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let tracks = find_element_by_class(&root, "tracks").expect("tracks");
    assert_eq!(
        tracks["props"]["data-client-width"]["value"], "100",
        "{tracks}"
    );
}

/// `display: contents` removes only the wrapper box. Its children remain in the parent's
/// formatting context and move later siblings exactly as Chrome lays them out.
#[test]
fn display_contents_children_layout_and_move_later_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'body { margin: 0; } .wrapper { display: contents; width: 300px; height: 40px; } .child { width: 20px; height: 10px; } .probe { width: 20px; height: 6px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const wrapper = document.createElement('div');
wrapper.className = 'wrapper';
const child = document.createElement('div');
child.className = 'child';
wrapper.appendChild(child);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(wrapper, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (top === top) probe.setAttribute('data-top', String(top));
"#,
    );
    let out = directory.path().join("display-contents.json");
    let report = directory.path().join("display-contents-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(probe["props"]["data-top"]["value"], "10", "{probe}");
}

/// Closed select controls measure their option labels without making those labels ordinary
/// wrappable document text. An inherited break-word declaration therefore has no line-break
/// effect inside the control, even when the longest option is wider than the control.
#[test]
fn break_word_before_fixed_width_select_does_not_taint_later_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.card { width: 80px; overflow-wrap: break-word; } select { width: 40px; } .probe { width: 20px; height: 6px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const card = document.createElement('div');
card.className = 'card';
const control = document.createElement('select');
const option = document.createElement('option');
option.textContent = 'supercalifragilisticexpialidocious';
control.appendChild(option);
card.appendChild(control);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(card, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (top === top) probe.setAttribute('data-top', String(top));
"#,
    );
    let out = directory.path().join("select-overflow-wrap.json");
    let report = directory.path().join("select-overflow-wrap-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert!(
        probe["props"]["data-top"]["value"].as_str().is_some(),
        "{probe}"
    );
}

/// Flex items are interdependent in both directions: even a later item's unknown size can
/// change the container's sizing and distribution of an earlier item.
#[test]
fn later_flex_item_unknown_still_taints_an_earlier_item_read() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.frame { display: flex; } .probe { width: 20px; height: 6px; } .unknown { width: 30px; height: 8px; content-visibility: auto; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const frame = document.createElement('div');
frame.className = 'frame';
const probe = document.createElement('div');
probe.className = 'probe';
const unknown = document.createElement('div');
unknown.className = 'unknown';
frame.append(probe, unknown);
root.appendChild(frame);
document.body.appendChild(root);
if (probe.getBoundingClientRect().left === probe.getBoundingClientRect().left) {
  probe.setAttribute('data-left', String(probe.getBoundingClientRect().left));
}
"#,
    );
    let out = directory.path().join("flex-tainted.json");
    let report = directory.path().join("flex-tainted-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert!(
        report["measurementReads"]["nonFiniteAnswers"]["count"]
            .as_u64()
            .is_some_and(|count| count >= 1),
        "{}",
        report["measurementReads"]
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(!expanded.contains("data-left"), "{expanded}");
}

#[test]
fn named_areas_position_grid_items_across_explicit_tracks() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = 'html,body{margin:0;padding:0} main{display:grid;width:180px;grid-template-columns:40px 1fr;grid-template-rows:30px 50px;grid-template-areas:"rail banner" "rail content"} aside{grid-area:rail} header{grid-area:banner} section{grid-area:content}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.className = 'host';
root.innerHTML = '<section></section> <aside></aside><header></header>';
document.body.appendChild(root);
const content = root.querySelector('section').getBoundingClientRect();
const rail = root.querySelector('aside').getBoundingClientRect();
root.dataset.probe = [content.x,content.y,content.width,content.height,rail.width,rail.height].join(',');
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = find_element_by_class(&root, "host").expect("host");
    assert_eq!(host["props"]["data-probe"]["value"], "40,30,140,50,40,80");
}

#[test]
fn inherited_dimensions_use_parent_font_and_preserve_auto_height() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = 'html,body{margin:0;padding:0} main{font-size:20px;width:8em} section{font-size:10px;width:inherit;height:inherit} p{margin:0;height:24px}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.className = 'host';
root.innerHTML = '<section><p></p></section>';
document.body.appendChild(root);
const child = root.querySelector('section');
root.dataset.probe = [child.offsetWidth, child.offsetHeight,root.offsetWidth].join(',');
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = find_element_by_class(&root, "host").expect("host");
    assert_eq!(host["props"]["data-probe"]["value"], "160,24,160");
}

#[test]
fn inherited_spacing_from_an_undeclared_parent_unblocks_nested_geometry() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = 'html,body{margin:0;padding:0} main{display:flex;flex-direction:column;width:180px} section{display:flex;flex-direction:column;margin-bottom:inherit;padding-left:inherit} p{margin:0;margin-bottom:inherit;padding-left:inherit;width:100px;height:24px} aside{height:14px}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.className = 'host';
root.innerHTML = '<section><p></p><aside></aside></section>';
document.body.appendChild(root);
const p = root.querySelector('p');
const next = root.querySelector('aside');
root.dataset.probe = [p.getBoundingClientRect().x,p.offsetWidth,next.getBoundingClientRect().y,root.clientHeight].join(',');
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = find_element_by_class(&root, "host").expect("host");
    assert_eq!(host["props"]["data-probe"]["value"], "0,100,24,38");
}

#[test]
fn box_resets_preserve_physical_spacing_and_paint_uncertainty() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = 'html,body{margin:0;padding:0} main{box-sizing:border-box;margin-left:13px;max-width:75px;padding-left:15px;width:150px;height:44px} main{box-sizing:initial;max-width:unset;outline-color:red;outline-offset:1px}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.className = 'host';
document.body.appendChild(root);
const box = root.getBoundingClientRect();
root.dataset.probe = [box.x,box.y,box.width,box.height,root.offsetWidth].join(',');
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = find_element_by_class(&root, "host").expect("host");
    assert_eq!(host["props"]["data-probe"]["value"], "13,0,165,44,165");
    let unmodeled = host["unmodeledStyle"].as_array().expect("paint evidence");
    for property in ["outline-color", "outline-offset"] {
        assert!(
            unmodeled.iter().any(|s| s["cssProperty"] == property
                && s["affectsPaint"] == true
                && s["affectsLayout"] == false),
            "{unmodeled:?}"
        );
    }
}

#[test]
fn typography_proofs_respect_cascade_text_and_marker_contents() {
    for (css, text, known) in [
        (
            "main { hyphens:auto } main { hyphens:none }",
            "문서 docs",
            true,
        ),
        (
            "main { outline-color:red; outline-offset:1px; box-sizing:initial; max-width:unset; padding:initial; margin:unset }",
            "문서 docs",
            true,
        ),
        (
            "main { outline-color:red; outline-offset:1px; word-spacing:4px }",
            "two words",
            false,
        ),
        ("main { hyphens:manual }", "no soft hyphen", true),
        (
            "main { text-rendering:optimizeLegibility; word-spacing:normal }",
            "text run",
            true,
        ),
        (
            "main { word-spacing:normal } span { word-spacing:3px }",
            "text run",
            false,
        ),
        (
            "main { hyphens:none } span { hyphens:auto }",
            "automatic",
            false,
        ),
        ("main { hyphens:none }", "soft\u{ad}hyphen", false),
        ("main { hyphens:manual }", "soft\u{ad}hyphen", false),
        (
            "main { font-optical-sizing:auto; font-synthesis:style }",
            "glyphs",
            true,
        ),
        (
            "main { font-optical-sizing:none; font-synthesis:none }",
            "glyphs",
            true,
        ),
        (
            "main { font-optical-sizing:auto; font-size-adjust:0.7 }",
            "glyphs",
            false,
        ),
        ("ul { list-style:inside none }", "no marker", true),
        (
            "main { list-style-image:url(dot.png) } ul { list-style:outside none }",
            "reset image",
            true,
        ),
        ("ul { list-style:inside disc }", "disc", false),
        (
            "ul { list-style:inside none } li::marker {content:'+'}",
            "generated",
            false,
        ),
        ("ul { list-style:none url(dot.png) }", "image", false),
        (
            "ul { list-style:none } li { list-style-image:url(marker.svg) }",
            "image",
            false,
        ),
        (
            "ul { list-style:none } li { list-style-type:decimal }",
            "number",
            false,
        ),
        (
            "ul { list-style:none } li::marker { content:'+' }",
            "generated",
            false,
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        let script = format!(
            r#"
const style = document.createElement('style');
style.textContent = 'ul {{ list-style:none; margin:0; padding:0 }} .probe {{width:20px;height:6px}} ' + {css:?};
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const list = document.createElement('ul');
const item = document.createElement('li');
const span = document.createElement('span');
span.textContent = {text};
item.appendChild(span);
list.appendChild(item);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(list, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (Number.isFinite(top)) probe.setAttribute('data-top', String(top));
"#,
            text = serde_json::json!(text)
        );
        write_fixture(directory.path(), &script);
        let out = directory.path().join("typography.json");
        let report = directory.path().join("execution.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{css} {stderr} {response}"
        );
        let reads = &report_json(&report)["measurementReads"];
        assert_eq!(
            reads["nonFiniteAnswers"]["count"] == 0,
            known,
            "{css} {text} {reads}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let probe = find_element_by_class(&root, "probe").expect("probe");
        assert_eq!(
            probe["props"]["data-top"]["value"].is_string(),
            known,
            "{css}"
        );
    }
}

fn execute_probe_fixture(css: &str, extra_js: &str) -> (tempfile::TempDir, Value, Value) {
    execute_probe_element_fixture("blockquote", css, extra_js)
}

fn execute_probe_element_fixture(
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

fn final_layout_evidence(report: &Value) -> String {
    report["layoutBridge"]["rounds"]
        .as_array()
        .and_then(|rounds| rounds.last())
        .map(|round| round["unresolvedMeasurementEvidence"].to_string())
        .unwrap_or_default()
}

#[test]
fn spec_inert_container_name_and_quotes_do_not_block_layout_reads() {
    for (css, extra_js) in [
        (".probe{container-name:panel;width:20px;height:10px}", ""),
        (
            ".probe{container-type:inline-size;container-name:panel;width:20px;height:10px}@container other (width > 0px){.missing{width:1px}}",
            "",
        ),
        (
            ".probe{container-type:inline-size;container-name:panel;width:20px;height:10px}@container (width > 0px){.missing{width:1px}}",
            "",
        ),
        (".probe{quotes:'“' '”';width:20px;height:10px}", ""),
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe::before{content:'open-quote'}",
            "",
        ),
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe::before{content:contents}",
            "",
        ),
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe p:first-of-type::before{content:open-quote}",
            "",
        ),
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe::before{content:open-quote}.probe.off::before{content:none}",
            "probe.classList.add('off');",
        ),
    ] {
        let (_directory, _response, report) = execute_probe_fixture(css, extra_js);
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
            "{css}: {}",
            report["measurementReads"]
        );
        assert_eq!(
            report["measurementReads"]["reads"][0]["status"], "known",
            "{css}: {}",
            report["measurementReads"]
        );
    }
}

#[test]
fn user_agent_q_quotes_are_overridable_negative_evidence() {
    for (css, known) in [
        (".probe{quotes:'«' '»';width:20px;height:10px}", false),
        (
            ".probe{quotes:'«' '»';width:20px;height:10px}.probe::before,.probe::after{content:none}",
            true,
        ),
        (
            ".probe{quotes:'«' '»';width:20px;height:10px}.probe::before,.probe::after{content:'x'}",
            true,
        ),
    ] {
        let (_directory, _response, report) = execute_probe_element_fixture("q", css, "");
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"] == 0,
            known,
            "{css}: {}",
            report["measurementReads"]
        );
    }
}

#[test]
fn display_multikeyword_and_compat_aliases_resolve_to_union_keywords() {
    for (css, expected) in [
        (
            ".probe{display:inline flex;width:20px;height:10px}",
            "inline-flex",
        ),
        (
            ".probe{display:block flow-root;width:20px;height:10px}",
            "flow-root",
        ),
        (
            ".probe{display:inline flow-root;width:20px;height:10px}",
            "inline-block",
        ),
        (
            ".probe{display:-webkit-flex;width:20px;height:10px}",
            "flex",
        ),
    ] {
        let (directory, _response, report) = execute_probe_fixture(css, "");
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
            "{css}: {}",
            report["measurementReads"]
        );
        let root = expanded_root(
            &directory.path().join("expanded.json"),
            "src/routes/login.tsx#LoginCard",
        );
        let probe = find_element_by_class(&root, "probe").expect("probe");
        let display = style_entries(probe, "display");
        assert_eq!(display.len(), 1, "{css}: {display:?}");
        assert_eq!(display[0]["value"]["value"], expected, "{css}: {display:?}");
    }
}

#[test]
fn unsupported_display_values_keep_layout_reads_unknown() {
    for css in [
        ".probe{display:ruby;width:20px;height:10px}",
        ".probe{display:-webkit-box;width:20px;height:10px}",
    ] {
        let (_directory, _response, report) = execute_probe_fixture(css, "");
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 1,
            "{css}: {}",
            report["measurementReads"]
        );
        assert!(
            final_layout_evidence(&report).contains("display is unresolved"),
            "{css}: {}",
            final_layout_evidence(&report)
        );
    }
}

#[test]
fn quote_keyword_content_keeps_quotes_layout_unknown() {
    for (css, extra_js) in [
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe::before{content:open-quote}",
            "",
        ),
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe::after{content:'x' no-open-quote}",
            "",
        ),
        (
            ".probe{quotes:'“' '”';width:20px;height:10px}.probe p:first-of-type::before{content:close-quote}",
            "const child = document.createElement('p'); child.textContent = 'inner'; probe.appendChild(child);",
        ),
    ] {
        let (_directory, _response, report) = execute_probe_fixture(css, extra_js);
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 1,
            "{css}: {}",
            report["measurementReads"]
        );
        assert!(
            final_layout_evidence(&report).contains("unmodeled property quotes may affect layout"),
            "{css}: {}",
            final_layout_evidence(&report)
        );
    }
}

#[test]
fn named_container_query_use_keeps_container_name_layout_unknown() {
    // The name selects a layout-affecting query whose shrink-to-fit container inline
    // size the fixed point cannot decide, so the name is not evidence of an inert cascade.
    let (_directory, _response, report) = execute_probe_fixture(
        ".probe{display:inline-block;container-type:inline-size;container-name:panel;height:10px}@container panel (width > 0px){.inner{width:1px}}",
        "const inner = document.createElement('span'); inner.className = 'inner'; inner.textContent = 'x'; probe.appendChild(inner);",
    );
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 1,
        "{}",
        report["measurementReads"]
    );
    assert!(
        final_layout_evidence(&report)
            .contains("unmodeled property container-name may affect layout"),
        "{}",
        final_layout_evidence(&report)
    );
}

/// The same used name on a decided query container is inert evidence: the container
/// fixed point already accounts for every rule the name can select.
#[test]
fn named_container_query_on_a_decided_container_does_not_block_layout_reads() {
    let (_directory, _response, report) = execute_probe_fixture(
        ".probe{container-type:inline-size;container-name:panel;width:20px;height:10px}@container panel (width > 0px){.missing{width:1px}}",
        "",
    );
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
}

/// Only the proven no-marker case is excluded. A list that can generate a marker remains
/// layout unknown until marker layout is modeled.
#[test]
fn non_none_list_marker_remains_a_layout_unknown() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'ul { list-style: disc; margin: 0; padding-left: 20px; } .probe { width: 20px; height: 6px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const list = document.createElement('ul');
const item = document.createElement('li');
item.textContent = 'item';
list.appendChild(item);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(list, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (top === top) probe.setAttribute('data-top', String(top));
"#,
    );
    let out = directory.path().join("marker-unknown.json");
    let report = directory.path().join("marker-unknown-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert!(
        report["measurementReads"]["nonFiniteAnswers"]["count"]
            .as_u64()
            .is_some_and(|count| count >= 1),
        "{}",
        report["measurementReads"]
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(!expanded.contains("data-top"), "{expanded}");
}

fn execute_list_probe_script(script: &str) -> (tempfile::TempDir, Value, Value) {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), script);
    let dist = directory.path().join("project/dist");
    fs::write(dist.join("image.png"), base64_png()).expect("marker image");
    fs::write(
        dist.join("small.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"/></svg>"#,
    )
    .expect("small svg");
    fs::write(
        dist.join("large.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect width="64" height="64"/></svg>"#,
    )
    .expect("large svg");
    let out = directory.path().join("expanded.json");
    let report_path = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report_path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    (directory, response, report_json(&report_path))
}

fn execute_list_probe_fixture(css: &str) -> (tempfile::TempDir, Value, Value) {
    let script = format!(
        r#"
const sheet = document.createElement('style');
sheet.textContent = {css};
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const list = document.createElement('ul');
list.className = 'list';
const item = document.createElement('li');
item.className = 'item';
item.textContent = 'marker probe';
list.appendChild(item);
root.appendChild(list);
document.body.appendChild(root);
void item.getBoundingClientRect();
"#,
        css = serde_json::json!(css)
    );
    execute_list_probe_script(&script)
}

/// CSS Lists 3 §3.2: a `none` image never generates a marker, and an outside image
/// marker whose concrete height fits under the first line baseline cannot move the
/// content or the scrollable overflow area in LTR horizontal flow.
#[test]
fn none_and_small_outside_image_markers_do_not_block_layout_reads() {
    for css in [
        ".list{list-style:none}",
        ".list{list-style:none url(image.png)}",
        ".list{list-style-image:url(image.png);list-style-type:none}",
        ".list{list-style:none url(small.svg)}",
        ".list{list-style:none url(image.png)}.item{display:block}",
    ] {
        let (directory, _response, report) = execute_list_probe_fixture(css);
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
            "{css}: {}",
            report["measurementReads"]
        );
        let root = expanded_root(
            &directory.path().join("expanded.json"),
            "src/routes/login.tsx#LoginCard",
        );
        let item = find_element_by_class(&root, "item").expect("list item");
        let images = style_entries(item, "listStyleImage");
        assert_eq!(images.len(), 1, "{css}: {images:?}");
    }
}

/// Inside markers participate in inline layout, missing or oversized images can push
/// the first baseline down, `::marker` metric rules defeat the strut proof, and RTL
/// overflow direction is outside the proven boundary: all stay unknown with a reason.
#[test]
fn unproven_image_markers_keep_layout_reads_unknown() {
    for (css, reason) in [
        (
            ".list{list-style:inside none url(image.png)}",
            "inside marker whose inline geometry is not modeled",
        ),
        (
            ".list{list-style:none url(missing.png)}",
            "list-style-image marker geometry is not proven",
        ),
        (
            ".list{list-style:none url(large.svg)}",
            "list-style-image marker geometry is not proven",
        ),
        (
            ".list{list-style:none url(image.png)}.item::marker{font-size:32px}",
            "list-style-image marker geometry is not proven",
        ),
    ] {
        let (_directory, _response, report) = execute_list_probe_fixture(css);
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 1,
            "{css}: {}",
            report["measurementReads"]
        );
        assert!(
            final_layout_evidence(&report).contains(reason),
            "{css}: {}",
            final_layout_evidence(&report)
        );
    }
}

/// Chromium forces `li` markers outside a list element to the inside position, which
/// is unmodeled inline geometry.
#[test]
fn image_marker_on_li_without_list_ancestor_stays_unknown() {
    let (_directory, _response, report) = execute_list_probe_script(
        r#"
const sheet = document.createElement('style');
sheet.textContent = '.list{list-style:none url(image.png)}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.className = 'list';
const item = document.createElement('li');
item.className = 'item';
item.textContent = 'marker probe';
root.appendChild(item);
document.body.appendChild(root);
void item.getBoundingClientRect();
"#,
    );
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 1,
        "{}",
        report["measurementReads"]
    );
    assert!(
        final_layout_evidence(&report).contains("forced inside marker"),
        "{}",
        final_layout_evidence(&report)
    );
}

#[test]
fn layout_bridge_scales_bounding_rects_but_not_resize_observer_content_boxes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const box = document.createElement('div');
box.style.width = '100px';
box.style.height = '40px';
box.style.transform = 'scale(0.5)';
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.appendChild(box);
document.body.appendChild(root);
box.setAttribute('data-rect', String(box.getBoundingClientRect().width));
const observer = new ResizeObserver((entries) => {
  box.setAttribute('data-content', String(entries[0].contentRect.width));
});
observer.observe(box);
"#,
    );
    let out = directory.path().join("transformed-measurement.json");
    let report = directory.path().join("transformed-measurement-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let expanded: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let text = expanded.to_string();
    assert!(text.contains("data-rect"), "{text}");
    assert!(
        text.contains("\"value\":\"50\"") || text.contains("\"value\": \"50\""),
        "{text}"
    );
    assert!(text.contains("data-content"), "{text}");
    assert!(
        text.contains("\"value\":\"100\"") || text.contains("\"value\": \"100\""),
        "{text}"
    );
}

#[test]
fn svg_and_canvas_text_measurements_are_deterministic_and_do_not_throw() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
const probe = document.createElementNS('http://www.w3.org/2000/svg', 'g');
probe.setAttribute('data-probe', 'transient');
const text = document.createElementNS('http://www.w3.org/2000/svg', 'text');
text.setAttribute('font-size', '10');
text.textContent = 'Apr 1';
probe.appendChild(text);
svg.appendChild(probe);
root.appendChild(svg);
document.body.appendChild(root);
const box = probe.getBBox();
const length = text.getComputedTextLength();
probe.remove();
const permanent = document.createElementNS('http://www.w3.org/2000/svg', 'g');
const canvas = document.createElement('canvas');
const context = canvas.getContext('2d');
context.font = '12px sans-serif';
permanent.setAttribute('data-box', box.width.toFixed(2));
permanent.setAttribute('data-length', length.toFixed(2));
permanent.setAttribute('data-canvas', context.measureText('Apr 1').width.toFixed(2));
svg.appendChild(permanent);
"#,
    );
    let out = directory.path().join("svg-measurement.json");
    let report = directory.path().join("svg-measurement-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("data-box"), "{expanded}");
    assert!(expanded.contains("23.60"), "{expanded}");
    assert!(expanded.contains("28.32"), "{expanded}");
    assert!(!expanded.contains("transient"), "{expanded}");
    let report = report_json(&report);
    assert!(
        report["layoutBridge"].to_string().contains("deterministic"),
        "{}",
        report["layoutBridge"]
    );
}

#[test]
fn cli_language_reaches_navigator_and_intl_inside_execution() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const text = [
  navigator.language,
  navigator.languages.join(','),
  new Intl.DateTimeFormat().resolvedOptions().locale,
  new Intl.NumberFormat().resolvedOptions().locale,
].join('|');
root.setAttribute('data-language-evidence', text);
root.textContent = text;
document.body.appendChild(root);
"#,
    );
    let out = directory.path().join("language-execution.json");
    let report = directory.path().join("language-execution-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
            "--language",
            "ko-KR",
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("ko-KR|ko-KR|ko-KR|ko-KR"), "{expanded}");
}

fn find_element_by_tag<'a>(node: &'a Value, tag: &str) -> Option<&'a Value> {
    if node.get("tag").and_then(Value::as_str) == Some(tag) {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| find_element_by_tag(child, tag))
}

fn element_with_shadow_root(node: &Value) -> Option<&Value> {
    if node.get("shadowRoot").is_some_and(|root| !root.is_null()) {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(element_with_shadow_root)
}

fn element_with_literal_prop<'a>(node: &'a Value, name: &str, value: &str) -> Option<&'a Value> {
    if literal_prop(node, name) == Some(value) {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| element_with_literal_prop(child, name, value))
}

fn element_with_literal_prop_including_shadow<'a>(
    node: &'a Value,
    name: &str,
    value: &str,
) -> Option<&'a Value> {
    if literal_prop(node, name) == Some(value) {
        return Some(node);
    }
    if let Some(child) = node
        .get("shadowRoot")
        .and_then(|root| root.get("children"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| element_with_literal_prop_including_shadow(child, name, value))
    {
        return Some(child);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| element_with_literal_prop_including_shadow(child, name, value))
}

fn expanded_root(path: &Path, component: &str) -> Value {
    let model: Value =
        serde_json::from_slice(&fs::read(path).expect("expanded output")).expect("expanded json");
    model
        .get("components")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|entry| entry.get("id").and_then(Value::as_str) == Some(component))
        .and_then(|entry| entry.get("root"))
        .cloned()
        .expect("expanded component root")
}

fn style_entries<'a>(element: &'a Value, property: &str) -> Vec<&'a Value> {
    element
        .get("style")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|entry| entry.get("property").and_then(Value::as_str) == Some(property))
        .collect()
}

fn style_length_px(entry: &Value) -> Option<f64> {
    entry
        .get("value")
        .and_then(|value| value.get("value"))
        .and_then(Value::as_f64)
}

fn runtime_style_script(setup: &str) -> String {
    format!(
        r#"
{setup}
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.appendChild(window.__duiTarget);
document.body.appendChild(main);
"#
    )
}

#[test]
fn cssom_inserted_rule_beats_a_presentation_attribute() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_style_script(
            r#"
const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
const target = document.createElementNS('http://www.w3.org/2000/svg', 'g');
target.setAttribute('font-size', '10');
target.setAttribute('class', 'runtime-font-target');
svg.appendChild(target);
window.__duiTarget = svg;
const style = document.createElement('style');
document.head.appendChild(style);
style.sheet.insertRule('.runtime-font-target { font-size: 12px; }', 0);
"#,
        ),
    );
    let out = directory.path().join("cssom-cascade.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let group = find_element_by_tag(&root, "g").expect("executed svg g");
    let font_size = style_entries(group, "fontSize")
        .into_iter()
        .find_map(style_length_px);
    assert_eq!(
        font_size,
        Some(12.0),
        "{}",
        serde_json::to_string_pretty(group).unwrap_or_default()
    );
}

fn element_with_id<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
    if node
        .get("props")
        .and_then(|props| props.get("id"))
        .and_then(|expr| expr.get("value"))
        .and_then(Value::as_str)
        == Some(id)
    {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| element_with_id(child, id))
}

fn literal_prop<'a>(element: &'a Value, name: &str) -> Option<&'a str> {
    element
        .get("props")
        .and_then(|props| props.get(name))
        .and_then(|expr| expr.get("value"))
        .and_then(Value::as_str)
}

#[test]
fn executed_form_control_state_is_observed_with_provenance() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_style_script(
            r#"
const target = document.createElement('form');
target.innerHTML = `
  <input id="email" type="email" placeholder="you@example.com"><b id="email-mark">e</b>
  <input id="empty" type="text" placeholder="search"><i id="empty-mark">p</i>
  <input id="initial" type="text" value="from markup">
  <input id="agree" type="checkbox"><b id="agree-mark">c</b>
  <input id="mixed" type="checkbox">
  <input id="plain" type="radio" name="r" checked>
  <textarea id="notes">markup text</textarea>
  <select id="pick"><option>a</option><option selected>b</option><option>c</option></select>`;
window.__duiTarget = target;
target.querySelector('#email').value = 'admin@example.com';
target.querySelector('#agree').checked = true;
target.querySelector('#mixed').indeterminate = true;
target.querySelector('#notes').value = 'typed text';
target.querySelector('#pick').selectedIndex = 2;
const style = document.createElement('style');
style.textContent = 'input:checked + b { font-size: 21px; } input:placeholder-shown + b { font-size: 22px; } input:placeholder-shown + i { font-size: 23px; }';
document.head.appendChild(style);
"#,
        ),
    );
    let out = directory.path().join("form-state.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let control = |id: &str, field: &str| {
        let element = element_with_id(&root, id).unwrap_or_else(|| panic!("element #{id}"));
        let prop = format!("data-dui-control-{field}");
        (
            literal_prop(element, &prop).map(str::to_owned),
            literal_prop(element, &format!("{prop}-source")).map(str::to_owned),
        )
    };
    let observed = |value: &str, source: &str| (Some(value.to_owned()), Some(source.to_owned()));
    // Script-set IDL state that no content attribute carries is an observed property.
    assert_eq!(
        control("email", "value"),
        observed("admin@example.com", "property")
    );
    assert_eq!(control("agree", "checked"), observed("true", "property"));
    assert_eq!(
        control("mixed", "indeterminate"),
        observed("true", "property")
    );
    assert_eq!(
        control("notes", "value"),
        observed("typed text", "property")
    );
    assert_eq!(control("pick", "selected-index"), observed("2", "property"));
    // State that the element's own markup already yields is labelled as markup.
    assert_eq!(
        control("initial", "value"),
        observed("from markup", "markup")
    );
    assert_eq!(control("empty", "value"), observed("", "markup"));
    assert_eq!(control("plain", "checked"), observed("true", "markup"));
    assert_eq!(control("mixed", "checked"), observed("false", "markup"));
    let pick = element_with_id(&root, "pick").expect("select");
    let options = pick["children"]
        .as_array()
        .expect("options")
        .iter()
        .filter(|child| child["tag"] == "option")
        .map(|option| {
            (
                literal_prop(option, "data-dui-control-selected").unwrap_or_default(),
                literal_prop(option, "data-dui-control-selected-source").unwrap_or_default(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        options,
        vec![
            ("false", "markup"),
            ("false", "property"),
            ("true", "property")
        ]
    );
    // The settled state, not the markup, decides :checked and :placeholder-shown.
    let font = |id: &str| {
        let element = element_with_id(&root, id).unwrap_or_else(|| panic!("element #{id}"));
        style_entries(element, "fontSize")
            .into_iter()
            .find_map(style_length_px)
    };
    assert_eq!(
        font("agree-mark"),
        Some(21.0),
        "{}",
        serde_json::to_string_pretty(&element_with_id(&root, "agree-mark")).unwrap_or_default()
    );
    assert_ne!(font("email-mark"), Some(22.0));
    assert_eq!(font("empty-mark"), Some(23.0));

    let static_out = directory.path().join("form-state-static.json");
    let (static_response, _) = run_expand(directory.path(), &static_out, &[]);
    assert_eq!(static_response["execution"]["status"], "off");
    let static_text = fs::read_to_string(&static_out).expect("static output");
    assert!(!static_text.contains("data-dui-control-"));
}

#[test]
fn runtime_text_style_participates_in_stylesheet_order() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_style_script(
            r#"
const target = document.createElement('span');
target.setAttribute('class', 'runtime-order-target');
target.textContent = 'ordered';
window.__duiTarget = target;
const first = document.createElement('style');
first.textContent = '.runtime-order-target { font-size: 11px; }';
document.head.appendChild(first);
const second = document.createElement('style');
second.textContent = '.runtime-order-target { font-size: 17px; }';
document.head.appendChild(second);
"#,
        ),
    );
    let out = directory.path().join("runtime-order.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = find_element_by_tag(&root, "span").expect("executed span");
    let font_size = style_entries(target, "fontSize")
        .into_iter()
        .find_map(style_length_px);
    assert_eq!(
        font_size,
        Some(17.0),
        "{}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
}

#[test]
fn inline_svg_style_participates_in_document_order_and_namespaces() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_style_script(
            r#"
const shell = document.createElement('div');
const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
svg.setAttribute('viewBox', '0 0 10 10');
const defs = document.createElementNS('http://www.w3.org/2000/svg', 'defs');
const svgStyle = document.createElementNS('http://www.w3.org/2000/svg', 'style');
svgStyle.textContent = '@namespace url(http://www.w3.org/2000/svg); .svg-order-target { font-size: 23px; } text { letter-spacing: 2px; }';
defs.appendChild(svgStyle);
svg.appendChild(defs);
const svgText = document.createElementNS('http://www.w3.org/2000/svg', 'text');
svgText.setAttribute('id', 'svg-order-target');
svgText.setAttribute('class', 'svg-order-target');
svgText.textContent = 'SVG text';
svg.appendChild(svgText);
shell.appendChild(svg);
const htmlStyle = document.createElement('style');
htmlStyle.textContent = '.svg-order-target { font-size: 11px; opacity: 0.5; } text { margin-top: 5px; }';
shell.appendChild(htmlStyle);
const htmlText = document.createElement('text');
htmlText.setAttribute('id', 'html-type-probe');
htmlText.textContent = 'HTML text';
shell.appendChild(htmlText);
window.__duiTarget = shell;
"#,
        ),
    );
    let out = directory.path().join("svg-inline-style.json");
    let report = directory.path().join("svg-inline-style-execution.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let svg_text = element_with_id(&root, "svg-order-target").expect("svg text");
    let html_text = element_with_id(&root, "html-type-probe").expect("html text");
    let length = |element: &Value, property: &str| {
        style_entries(element, property)
            .into_iter()
            .find_map(style_length_px)
    };
    let number = |element: &Value, property: &str| {
        style_entries(element, property)
            .into_iter()
            .find_map(|entry| entry["value"]["value"].as_f64())
    };
    assert_eq!(
        length(svg_text, "fontSize"),
        Some(11.0),
        "the later HTML sheet wins the shared declaration: {}",
        serde_json::to_string_pretty(svg_text).unwrap_or_default()
    );
    assert_eq!(
        length(svg_text, "letterSpacing"),
        Some(2.0),
        "the SVG sheet's own winner is resolved: {}",
        serde_json::to_string_pretty(svg_text).unwrap_or_default()
    );
    assert_eq!(number(svg_text, "opacity"), Some(0.5), "{svg_text}");
    assert_eq!(
        length(html_text, "marginTop"),
        Some(5.0),
        "the HTML sheet's type selector still matches an HTML element after the SVG sheet: {}",
        serde_json::to_string_pretty(html_text).unwrap_or_default()
    );
    assert!(
        style_entries(html_text, "letterSpacing")
            .into_iter()
            .all(|entry| style_length_px(entry) != Some(2.0)),
        "the SVG sheet's namespace must not qualify the HTML element: {}",
        serde_json::to_string_pretty(html_text).unwrap_or_default()
    );
    let execution: Value = serde_json::from_slice(&fs::read(&report).expect("execution report"))
        .expect("execution report json");
    let sheets = execution["stylesheets"]
        .as_array()
        .expect("stylesheet evidence");
    let svg_sheet = sheets
        .iter()
        .find(|sheet| {
            sheet["kind"] == "style"
                && sheet["ownerXpath"]
                    .as_str()
                    .is_some_and(|xpath| xpath.contains("/svg"))
        })
        .expect("svg style sheet evidence");
    assert_eq!(svg_sheet["status"], "readable", "{svg_sheet}");
    assert_eq!(svg_sheet["source"], "element-text", "{svg_sheet}");
    assert!(
        svg_sheet["cssText"]
            .as_str()
            .unwrap_or_default()
            .contains(".svg-order-target"),
        "{svg_sheet}"
    );
}

#[test]
fn unreadable_runtime_stylesheet_degrades_cascade_winners_to_unresolved() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_style_script(
            r#"
const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
const target = document.createElementNS('http://www.w3.org/2000/svg', 'g');
target.setAttribute('font-size', '10');
target.setAttribute('class', 'runtime-font-target');
svg.appendChild(target);
window.__duiTarget = svg;
const style = document.createElement('style');
document.head.appendChild(style);
style.sheet.insertRule('.runtime-font-target { font-size: 12px; }', 0);
const missing = document.createElement('link');
missing.rel = 'stylesheet';
missing.href = 'https://external.invalid/unreadable.css';
document.head.appendChild(missing);
"#,
        ),
    );
    let out = directory.path().join("unreadable-runtime.json");
    let cascade = directory.path().join("unreadable-cascade.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--cascade-report",
            cascade.to_str().expect("utf-8 cascade path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&cascade).expect("cascade report")).expect("cascade json");
    assert!(
        report["rows"].as_array().into_iter().flatten().any(|row| {
            row["outcome"] == "unresolved"
                && row["reasons"].to_string().contains("unreadable stylesheet")
                && row["reasons"]
                    .to_string()
                    .contains("https://external.invalid/unreadable.css")
        }),
        "{}",
        serde_json::to_string_pretty(&report).unwrap_or_default()
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let group = find_element_by_tag(&root, "g").expect("executed svg g");
    assert!(
        style_entries(group, "fontSize")
            .into_iter()
            .all(|entry| entry["value"]["kind"] == "unresolved"),
        "{}",
        serde_json::to_string_pretty(group).unwrap_or_default()
    );
}

fn insert_head_fixture_markup(root: &Path, markup: &str) {
    let html_path = root.join("project/dist/index.html");
    let html = fs::read_to_string(&html_path).expect("fixture html");
    fs::write(
        html_path,
        html.replace("</head>", &format!("{markup}</head>")),
    )
    .expect("fixture html with head markup");
}

fn add_map_time_build_cascade(root: &Path, font_size: f64) {
    let model_path = root.join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("source model")).expect("model json");
    let location =
        serde_json::json!({"file":"dist/assets/build.css","line":1,"column":1,"start":0,"end":1});
    let rule = serde_json::json!({
        "id":"r000001","selector":".runtime-order-target",
        "selectorAst":{"compounds":[{"classes":["runtime-order-target"]}]},
        "specificity":[0,1,0],"sourceOrder":1,"important":false,
        "declarations":[{"cssProperty":"font-size","important":false,
            "longhands":[{"cssProperty":"font-size","value":{"kind":"length","value":font_size,"unit":"px"}}],
            "from":{"syntax":"stylesheet","text":"font-size:build","location":location}}]
    });
    model["builtCssCascade"] = serde_json::json!({
        "version":1,"layers":[],"rules":[rule],
        "candidateSets":[],"matchLimits":[]
    });
    fs::write(model_path, serde_json::to_vec(&model).expect("model json"))
        .expect("source model with build cascade");
}

fn runtime_target_script(setup: &str) -> String {
    runtime_style_script(&format!(
        r#"
const target = document.createElement('span');
target.setAttribute('class', 'runtime-order-target');
target.textContent = 'ordered';
window.__duiTarget = target;
{setup}
"#
    ))
}

fn runtime_order_font_size(out: &Path) -> Option<f64> {
    let root = expanded_root(out, "src/routes/login.tsx#LoginCard");
    let target = find_element_by_tag(&root, "span").expect("executed span");
    style_entries(target, "fontSize")
        .into_iter()
        .find_map(style_length_px)
}

/// Links a font file as a stylesheet between two CSS sheets, plus a runtime link to the
/// same file whose `load`/`error` event the app records on the target.
fn write_non_css_stylesheet_fixture(root: &Path, standards_mode: bool) {
    write_fixture(
        root,
        &runtime_target_script(
            r#"
const probe = document.createElement('link');
probe.rel = 'stylesheet';
probe.href = '/assets/face.ttf';
probe.addEventListener('load', () => target.setAttribute('data-link-event', 'load'));
probe.addEventListener('error', () => target.setAttribute('data-link-event', 'error'));
document.head.appendChild(probe);
"#,
        ),
    );
    let assets = root.join("project/dist/assets");
    fs::write(
        assets.join("first.css"),
        ".runtime-order-target { font-size: 11px; }",
    )
    .expect("first css");
    fs::write(
        assets.join("second.css"),
        ".runtime-order-target { font-size: 17px; }",
    )
    .expect("second css");
    // Readable as CSS if a document applied it: it would win as the last sheet.
    fs::write(
        assets.join("face.ttf"),
        ".runtime-order-target { font-size: 29px; }",
    )
    .expect("font file");
    insert_head_fixture_markup(
        root,
        r#"<link rel="stylesheet" href="/assets/first.css"><link rel="stylesheet" href="/assets/second.css"><link rel="stylesheet" href="/assets/face.ttf">"#,
    );
    if !standards_mode {
        let html_path = root.join("project/dist/index.html");
        let html = fs::read_to_string(&html_path).expect("fixture html");
        fs::write(&html_path, html.replacen("<!doctype html>", "", 1)).expect("quirks html");
    }
}

fn runtime_target_prop(out: &Path, name: &str) -> Option<String> {
    let root = expanded_root(out, "src/routes/login.tsx#LoginCard");
    let target = find_element_by_tag(&root, "span").expect("executed span");
    target["props"][name]["value"].as_str().map(str::to_owned)
}

#[test]
fn non_css_resource_linked_as_stylesheet_is_refused_in_a_standards_document() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_non_css_stylesheet_fixture(directory.path(), true);
    let out = directory.path().join("refused-sheet.json");
    let cascade = directory.path().join("refused-cascade.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--cascade-report",
            cascade.to_str().expect("utf-8 cascade path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    // The refused sheet contributes no rules; the other sheets' winner resolves.
    assert_eq!(runtime_order_font_size(&out), Some(17.0));
    assert_eq!(
        runtime_target_prop(&out, "data-link-event").as_deref(),
        Some("error"),
        "a refused stylesheet link fires error, as in a browser"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(&cascade).expect("cascade report")).expect("cascade json");
    let rows = report["rows"].to_string();
    assert!(
        !rows.contains("unreadable stylesheet") && !rows.contains("style evidence missing"),
        "a refused sheet is a failed load, not an unknown sheet: {}",
        serde_json::to_string_pretty(&report).unwrap_or_default()
    );
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let failed: Vec<&str> = model["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|diagnostic| diagnostic["code"] == "stylesheet-load-failed")
        .filter_map(|diagnostic| diagnostic["message"].as_str())
        .collect();
    assert!(
        !failed.is_empty()
            && failed
                .iter()
                .all(|message| message.contains("/assets/face.ttf") && message.contains("font/ttf")),
        "the failed load names the href and the served content type: {failed:?}"
    );
    let evidence = model["documentStyle"]["styleEvidence"].to_string();
    assert!(
        !evidence.contains("face.ttf"),
        "a refused sheet is neither readable nor incomplete style evidence: {evidence}"
    );
}

#[test]
fn non_css_resource_linked_as_stylesheet_applies_in_a_quirks_document() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_non_css_stylesheet_fixture(directory.path(), false);
    let out = directory.path().join("quirks-sheet.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    // A quirks-mode document applies a same-origin non-CSS response as a stylesheet.
    assert_eq!(runtime_order_font_size(&out), Some(29.0));
    assert_eq!(
        runtime_target_prop(&out, "data-link-event").as_deref(),
        Some("load")
    );
}

#[test]
fn viewport_scroll_fires_at_the_document_and_bubbles_to_the_window() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
window.addEventListener('scroll', (event) => {
  target.setAttribute('data-scroll-target', event.target === document ? 'document' : String(event.target));
  target.setAttribute('data-scroll-contains', String(typeof event.target.contains));
}, { capture: true });
window.scrollTo(0, 10);
"#,
        ),
    );
    let out = directory.path().join("viewport-scroll.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        runtime_target_prop(&out, "data-scroll-target").as_deref(),
        Some("document")
    );
    assert_eq!(
        runtime_target_prop(&out, "data-scroll-contains").as_deref(),
        Some("function")
    );
}

#[test]
fn initial_only_stylesheets_participate_in_the_execution_cascade() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &runtime_target_script(""));
    insert_head_fixture_markup(
        directory.path(),
        r#"<style>.runtime-order-target { font-size: 23px; }</style>"#,
    );
    let out = directory.path().join("initial-only.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(runtime_order_font_size(&out), Some(23.0));
}

#[test]
fn prepended_runtime_stylesheet_orders_before_build_css() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
const style = document.createElement('style');
style.textContent = '.runtime-order-target { font-size: 11px; }';
document.head.insertBefore(style, document.head.firstChild);
"#,
        ),
    );
    fs::write(
        directory.path().join("project/dist/assets/build.css"),
        ".runtime-order-target { font-size: 20px; }",
    )
    .expect("build css");
    add_map_time_build_cascade(directory.path(), 20.0);
    insert_head_fixture_markup(
        directory.path(),
        r#"<link rel="stylesheet" href="/assets/build.css">"#,
    );
    let out = directory.path().join("prepended-runtime.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(runtime_order_font_size(&out), Some(20.0));
}

#[test]
fn appended_runtime_stylesheet_orders_after_build_css() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
const style = document.createElement('style');
style.textContent = '.runtime-order-target { font-size: 20px; }';
document.head.appendChild(style);
"#,
        ),
    );
    fs::write(
        directory.path().join("project/dist/assets/build.css"),
        ".runtime-order-target { font-size: 11px; }",
    )
    .expect("build css");
    add_map_time_build_cascade(directory.path(), 11.0);
    insert_head_fixture_markup(
        directory.path(),
        r#"<link rel="stylesheet" href="/assets/build.css">"#,
    );
    let out = directory.path().join("appended-runtime.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(runtime_order_font_size(&out), Some(20.0));
}

#[test]
fn cssom_modified_initial_style_participates_as_a_runtime_sheet() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
const sheet = document.querySelector('style').sheet;
sheet.deleteRule(0);
sheet.insertRule('.runtime-order-target { font-size: 17px; }', 0);
"#,
        ),
    );
    insert_head_fixture_markup(
        directory.path(),
        r#"<style>.runtime-order-target { font-size: 10px; }</style>"#,
    );
    let out = directory.path().join("modified-initial.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(runtime_order_font_size(&out), Some(17.0));
}

#[test]
fn unreadable_initial_stylesheet_degrades_cascade_winners_to_unresolved() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
const style = document.createElement('style');
style.textContent = '.runtime-order-target { font-size: 12px; }';
document.head.appendChild(style);
"#,
        ),
    );
    insert_head_fixture_markup(
        directory.path(),
        r#"<link rel="stylesheet" href="https://external.invalid/initial-font.css">"#,
    );
    let out = directory.path().join("unreadable-initial.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = find_element_by_tag(&root, "span").expect("executed span");
    assert!(
        style_entries(target, "fontSize")
            .into_iter()
            .all(|entry| entry["value"]["kind"] == "unresolved"),
        "{}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
}

fn write_static_non_css_stylesheet_fixture(root: &Path) {
    let project = root.join("static-project");
    fs::create_dir_all(project.join("assets")).expect("static assets");
    fs::write(
        project.join("index.html"),
        r#"<!doctype html><html><head><title>static stylesheet types</title><link rel="stylesheet" href="/assets/first.css"><link rel="stylesheet" href="/assets/second.css"><link rel="stylesheet" href="/assets/face.ttf"><link rel="stylesheet" href="/assets/empty.css"></head><body><main class="type-target">Static target</main></body></html>"#,
    )
    .expect("static document");
    fs::write(
        project.join("assets/first.css"),
        ".type-target { font-size: 11px; }",
    )
    .expect("first css");
    fs::write(
        project.join("assets/second.css"),
        ".type-target { font-size: 17px; }",
    )
    .expect("second css");
    fs::write(
        project.join("assets/face.ttf"),
        ".type-target { font-size: 29px; }",
    )
    .expect("font bytes");
    fs::write(project.join("assets/empty.css"), "").expect("empty css");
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

#[test]
fn static_non_css_stylesheet_is_refused_and_zero_rule_sheet_changes_nothing() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_non_css_stylesheet_fixture(directory.path());
    let out = directory.path().join("static-refused-sheet.json");
    let report_path = directory.path().join("static-refused-cascade.json");
    let (response, stderr) = run_static_expand(
        directory.path(),
        &out,
        &[
            "--cascade-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "index.html#document");
    let target = find_element_by_tag(&root, "main").expect("static main");
    assert_eq!(
        style_entries(target, "fontSize")
            .into_iter()
            .find_map(style_length_px),
        Some(17.0),
        "the refused font response and the ruleless sheet contribute nothing, so the second CSS sheet wins: {}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded model")).expect("model json");
    let failed: Vec<&str> = model["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|diagnostic| diagnostic["code"] == "stylesheet-load-failed")
        .filter_map(|diagnostic| diagnostic["message"].as_str())
        .collect();
    assert!(
        failed
            .iter()
            .any(|message| message.contains("/assets/face.ttf") && message.contains("font/ttf")),
        "the refused sheet names the href and served type: {failed:?}"
    );
    let evidence = model["documentStyle"]["styleEvidence"].to_string();
    assert!(
        !evidence.contains("face.ttf"),
        "a refused sheet is neither readable nor unreadable evidence: {evidence}"
    );
    let report: Value = serde_json::from_slice(&fs::read(&report_path).expect("cascade report"))
        .expect("cascade report json");
    assert_eq!(
        report["styleEvidenceMissing"].as_u64().unwrap_or(0),
        0,
        "{report}"
    );
}

#[test]
fn html_entry_execution_uses_only_the_settled_documents_referenced_sheets() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_html_entry_execution_fixture(directory.path(), &html_entry_target_script(""));
    let out = directory.path().join("html-entry-cascade.json");
    let (response, stderr) = run_html_entry_expand(directory.path(), &out);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let target = html_entry_target(&out);
    let margin_top = style_entries(&target, "marginTop")
        .into_iter()
        .find_map(style_length_px);
    assert_eq!(
        margin_top,
        Some(18.0),
        "the built sheet supplies 12px, the runtime-inserted sheet overrides it with 18px, and the unreferenced lazy 99px sheet must not apply: {}",
        serde_json::to_string_pretty(&target).unwrap_or_default()
    );
    let padding_top = style_entries(&target, "paddingTop")
        .into_iter()
        .find_map(style_length_px);
    assert_eq!(
        padding_top,
        Some(7.0),
        "executed inline style attributes must keep their CSS declarations: {}",
        serde_json::to_string_pretty(&target).unwrap_or_default()
    );
}

#[test]
fn executed_model_records_the_served_root_for_root_relative_stylesheet_hrefs() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_html_entry_execution_fixture(directory.path(), &html_entry_target_script(""));
    let out = directory.path().join("html-entry-executed-document.json");
    let (response, stderr) = run_html_entry_expand(directory.path(), &out);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded model")).expect("model json");
    let served = directory
        .path()
        .join("html-entry-project/dist")
        .canonicalize()
        .expect("served root");
    let executed = &model["executedDocument"];
    assert_eq!(
        executed["servedRoot"].as_str(),
        url::Url::from_directory_path(&served)
            .ok()
            .as_ref()
            .map(url::Url::as_str),
        "{executed}"
    );
    let document_url = url::Url::parse(executed["url"].as_str().unwrap_or_default())
        .expect("executed document URL");
    let root = expanded_root(&out, "index.html#document");
    let mut hrefs = Vec::new();
    collect_link_hrefs(&root, &mut hrefs);
    assert!(
        hrefs.iter().any(|href| href == "/assets/app.css"),
        "the executed link keeps the document's root-relative href: {hrefs:?}"
    );
    for href in &hrefs {
        let resource = document_url.join(href).expect("href resolves");
        assert_eq!(resource.origin(), document_url.origin(), "{href}");
        let file = url::Url::parse(executed["servedRoot"].as_str().unwrap_or_default())
            .and_then(|root| root.join(resource.path().trim_start_matches('/')))
            .ok()
            .and_then(|file| file.to_file_path().ok())
            .expect("served file path");
        assert!(
            file.is_file(),
            "{href} maps to an existing served file {file:?}"
        );
    }
}

fn collect_link_hrefs(node: &Value, out: &mut Vec<String>) {
    if node["tag"] == "link"
        && let Some(href) = node["props"]["href"]["value"].as_str()
    {
        out.push(href.to_owned());
    }
    for child in node["children"].as_array().into_iter().flatten() {
        collect_link_hrefs(child, out);
    }
}

#[test]
fn html_entry_execution_unreadable_sheet_keeps_cascade_values_unresolved() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_html_entry_execution_fixture(
        directory.path(),
        &html_entry_target_script(
            r#"
const missing = document.createElement('link');
missing.rel = 'stylesheet';
missing.href = '/assets/missing.css';
document.head.appendChild(missing);
"#,
        ),
    );
    let out = directory.path().join("html-entry-unreadable-cascade.json");
    let (response, stderr) = run_html_entry_expand(directory.path(), &out);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let target = html_entry_target(&out);
    let entries = style_entries(&target, "marginTop");
    assert!(
        !entries.is_empty(),
        "the proven sheet still leaves cascade evidence: {}",
        serde_json::to_string_pretty(&target).unwrap_or_default()
    );
    assert!(
        entries
            .into_iter()
            .all(|entry| entry["value"]["kind"] == "unresolved"),
        "an active unreadable sheet must not let a possibly overridden value become fact: {}",
        serde_json::to_string_pretty(&target).unwrap_or_default()
    );
}

fn write_time_state_fixture(root: &Path) {
    write_fixture(
        root,
        &runtime_style_script(
            r#"
const target = document.createElement('span');
target.id = 'auto-hide';
target.textContent = 'hide me';
const carousel = document.createElement('section');
carousel.id = 'carousel';
const slide = document.createElement('div');
slide.id = 'slide';
slide.textContent = 'slide one';
carousel.appendChild(slide);
const wrapper = document.createElement('div');
wrapper.appendChild(target);
wrapper.appendChild(carousel);
window.__duiTarget = wrapper;
setTimeout(() => {
  target.style.display = 'none';
  setTimeout(() => {
    slide.setAttribute('data-continuation', 'yes');
    slide.textContent = 'slide one continued';
  }, 0);
}, 3000);
let index = 1;
setInterval(() => {
  index += 1;
  carousel.setAttribute('data-slide-index', String(index));
}, 4000);
"#,
        ),
    );
}

fn expanded_model(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("expanded output")).expect("expanded json")
}

fn collect_elements_by_tag<'a>(node: &'a Value, tag: &str) -> Vec<&'a Value> {
    let mut out = Vec::new();
    if node.get("tag").and_then(Value::as_str) == Some(tag) {
        out.push(node);
    }
    for child in node
        .get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        out.extend(collect_elements_by_tag(child, tag));
    }
    out
}

fn expanded_element_by_id<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
    if node
        .get("props")
        .and_then(|props| props.get("id"))
        .and_then(|expr| expr.get("value"))
        .and_then(Value::as_str)
        == Some(id)
    {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| expanded_element_by_id(child, id))
}

#[test]
fn default_execution_output_is_the_combined_time_view() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_time_state_fixture(directory.path());
    let out = directory.path().join("time-combined.json");
    let report = directory.path().join("time-combined-report.json");
    let report_arg = report.to_string_lossy().into_owned();
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execution-report", &report_arg],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let time = &model["executedDocument"]["time"];
    assert!(
        time.get("selection").is_none(),
        "the default combined view is not a selected time state: {model}"
    );
    assert_eq!(time["maxStates"], 8, "{model}");
    assert_eq!(time["horizonMs"], 10000, "{model}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = expanded_element_by_id(&root, "auto-hide").expect("auto-hide element");
    let display = style_entries(target, "display");
    assert!(
        display.iter().any(|entry| {
            entry["value"]["kind"] == "unresolved"
                && entry["value"]["reason"]
                    .as_str()
                    .is_some_and(|reason| reason.starts_with("time-dependent:"))
        }),
        "the final post-settle display value stays unresolved in the combined view: {}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
    let slide = expanded_element_by_id(&root, "slide").expect("carousel slide");
    assert_eq!(
        expanded_text(slide),
        "slide one continued",
        "the combined view uses the final document rather than the settle snapshot"
    );
    let carousel = expanded_element_by_id(&root, "carousel").expect("carousel");
    assert!(
        carousel["props"]["data-slide-index"].is_object(),
        "a later interval mutation is present in the final combined document: {}",
        serde_json::to_string_pretty(carousel).unwrap_or_default()
    );
    let raw: Value = serde_json::from_slice(&fs::read(report).expect("execution report"))
        .expect("execution report json");
    assert!(
        raw.pointer("/timeStates/offered")
            .and_then(Value::as_array)
            .is_some_and(|states| states.iter().any(|state| state["id"] == "t3000")),
        "{raw}"
    );
    assert!(
        raw.pointer("/timeStates/selection")
            .is_some_and(Value::is_null),
        "{raw}"
    );
    assert!(
        raw.pointer("/timeStates/selectionError")
            .is_some_and(Value::is_null),
        "{raw}"
    );
}

fn write_never_settled_fixture(root: &Path, setup: &str) {
    write_fixture(
        root,
        &runtime_target_script(&format!(
            r#"
target.id = 'never-settled-target';
target.style.width = '42px';
{setup}
"#
        )),
    );
}

fn assert_never_settled_target_is_time_dependent(root: &Path, label: &str) {
    let out = root.join(format!("{label}.json"));
    let report = root.join(format!("{label}-report.json"));
    let report_arg = report.to_string_lossy().into_owned();
    let (response, stderr) = run_expand(
        root,
        &out,
        &["--execute", "--execution-report", &report_arg],
    );
    assert_eq!(response["status"], "ok", "{label}: {stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{label}: {response}"
    );
    assert_eq!(
        response["execution"]["verification"]["status"], "unverified",
        "{label}: the combined output of a never-settled execution is not verification evidence: {response}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "never-settled-time-dependent",
        "{label}: {response}"
    );
    let raw: Value = serde_json::from_slice(&fs::read(report).expect("execution report"))
        .expect("execution report json");
    assert_eq!(raw["settled"], false, "{label}: {raw}");
    assert_eq!(raw["completedWithoutFatalError"], true, "{label}: {raw}");
    assert!(
        raw.pointer("/settle/virtualTime")
            .is_some_and(Value::is_null),
        "{label}: {raw}"
    );
    assert!(
        raw.pointer("/settle/pendingTimers")
            .and_then(Value::as_u64)
            .is_some_and(|pending| pending > 0),
        "{label}: {raw}"
    );
    let expanded_root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = expanded_element_by_id(&expanded_root, "never-settled-target")
        .expect("never-settled target");
    let widths = style_entries(target, "width");
    assert!(
        widths.iter().any(|entry| {
            entry["value"]["kind"] == "unresolved"
                && entry["value"]["reason"]
                    .as_str()
                    .is_some_and(|reason| reason.starts_with("time-dependent:"))
        }),
        "{label}: a never-settled timer mutation must not leave width as a bound-dependent fact: {}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
}

#[test]
fn never_settled_self_rescheduling_closure_chain_is_time_dependent() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_never_settled_fixture(
        directory.path(),
        r#"
let count = 0;
function tick() {
  count += 1;
  target.textContent = 'tick ' + count;
  setTimeout(() => tick(), 100);
}
setTimeout(() => tick(), 100);
"#,
    );
    assert_never_settled_target_is_time_dependent(directory.path(), "closure-chain");
}

#[test]
fn never_settled_zero_delay_chain_is_time_dependent() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_never_settled_fixture(
        directory.path(),
        r#"
let count = 0;
function step() {
  count += 1;
  target.setAttribute('data-count', String(count));
  setTimeout(() => step(), 0);
}
setTimeout(() => step(), 0);
"#,
    );
    assert_never_settled_target_is_time_dependent(directory.path(), "zero-delay-chain");
}

#[test]
fn explicit_time_selection_waits_for_layout_feedback_but_requires_a_final_offer() {
    // A first-pass unknown width can move settle in either direction.
    // Even a persistent early mutation must never select the default tree.
    for (condition, selectable) in [
        ("!Number.isFinite(width)", true),
        ("width > 0", false),
        ("true", false),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        let root = directory.path();
        let script = overflow_switch_script("false")
            + &format!(
                r#"
const width = cell.getBoundingClientRect().width;
if ({condition}) {{
  setTimeout(() => {{ status.textContent = 'still loading'; }}, 300);
}}
setTimeout(() => {{ status.textContent = 'selected'; }}, 600);
"#
            );
        write_fixture(root, &script);
        let out = root.join("time-layout.json");
        let (response, stderr) = run_expand(root, &out, &["--execute", "--execute-time-ms", "600"]);
        if selectable {
            assert_eq!(
                response["execution"]["status"], "executed",
                "{stderr} {response}"
            );
            let model = expanded_model(&out);
            let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
            let status = find_element_by_class(&tree, "status").expect("status");
            assert_eq!(expanded_text(status), "selected");
            assert_eq!(
                model["executedDocument"]["time"]["selection"]["timeMs"],
                600
            );
        } else {
            assert_eq!(
                response["execution"]["status"], "execution-failed",
                "{stderr} {response}"
            );
            assert!(
                response.to_string().contains("time-before-settle"),
                "{response}"
            );
        }
    }
}

#[test]
fn settle_time_state_can_be_selected_explicitly() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_time_state_fixture(directory.path());
    let out = directory.path().join("time-settle.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execute-time-ms", "500"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let time = &model["executedDocument"]["time"];
    assert_eq!(time["selection"]["id"], "settle", "{model}");
    assert_eq!(time["selection"]["provenance"], "time:settle", "{model}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = expanded_element_by_id(&root, "auto-hide").expect("auto-hide element");
    assert!(
        style_entries(target, "display").is_empty(),
        "the exact settle state still draws the element: {}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
    let slide = expanded_element_by_id(&root, "slide").expect("first carousel slide");
    assert_eq!(expanded_text(slide), "slide one");
    let carousel = expanded_element_by_id(&root, "carousel").expect("carousel");
    assert!(
        carousel["props"]["data-slide-index"].is_null(),
        "no post-settle interval mutation is part of settle: {}",
        serde_json::to_string_pretty(carousel).unwrap_or_default()
    );
}

#[test]
fn selected_time_state_makes_timer_and_zero_delay_continuation_facts() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_time_state_fixture(directory.path());
    let out = directory.path().join("time-3000.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execute-time-ms", "3000"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let time = &model["executedDocument"]["time"];
    assert_eq!(time["selection"]["id"], "t3000", "{model}");
    assert_eq!(time["selection"]["provenance"], "time:t3000", "{model}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = expanded_element_by_id(&root, "auto-hide").expect("auto-hide element");
    let display = style_entries(target, "display");
    assert!(
        display
            .iter()
            .any(|entry| entry["value"]["kind"] != "unresolved"
                && serde_json::to_string(&entry["value"]).is_ok_and(|text| text.contains("none"))),
        "t=3000 must draw the element hidden as a fact: {}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
    let slide = expanded_element_by_id(&root, "slide").expect("carousel slide");
    assert_eq!(expanded_text(slide), "slide one continued");
    assert!(
        slide["props"]["data-continuation"]["value"] == "yes",
        "the zero-delay continuation belongs to t3000: {}",
        serde_json::to_string_pretty(slide).unwrap_or_default()
    );
    let carousel = expanded_element_by_id(&root, "carousel").expect("carousel");
    assert!(
        carousel["props"]["data-slide-index"].is_null(),
        "the later interval state is not part of t3000: {}",
        serde_json::to_string_pretty(carousel).unwrap_or_default()
    );
}

#[test]
fn interval_states_belong_to_the_firing_and_requeue_after_existing_deadlines() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(
        root,
        &runtime_target_script(
            r#"
target.id = 'ticks';
target.textContent = '';
let count = 0;
const timer = setInterval(() => {
  count += 1;
  target.textContent += 'tick' + count;
  Promise.resolve().then(() => setTimeout(() => {
    target.textContent += '/continued';
  }, 0));
  if (count === 2) clearInterval(timer);
}, 1000);
setTimeout(() => { target.textContent += '/already-queued/'; }, 2000);
"#,
        ),
    );
    for (time, expected) in [
        ("1000", "tick1/continued"),
        ("2000", "tick1/continued/already-queued/tick2/continued"),
    ] {
        let out = root.join(format!("tick-{time}.json"));
        let report = root.join(format!("report-{time}.json"));
        let (reply, stderr) = run_expand(
            root,
            &out,
            &[
                "--execute",
                "--execute-time-ms",
                time,
                "--execution-report",
                report.to_str().expect("report path"),
            ],
        );
        let raw = report_json(&report);
        let times: Vec<_> = raw["timeStates"]["offered"]
            .as_array()
            .expect("offered times")
            .iter()
            .filter(|s| s["kind"] == "time")
            .filter_map(|s| s["timeMs"].as_u64())
            .collect();
        assert_eq!(times, [1000, 2000]);
        assert_eq!(reply["execution"]["status"], "executed", "{stderr}");
        let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let target = expanded_element_by_id(&tree, "ticks").expect("selected target");
        assert_eq!(expanded_text(target), expected);
    }
}

#[test]
fn fractional_window_timers_share_one_selectable_millisecond_in_the_model() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(
        root,
        &runtime_target_script(
            r#"
target.id = 'ticks';
target.textContent = '';
const interval = setInterval(() => {
  target.textContent += 'first';
  clearInterval(interval);
}, 1000.8);
setTimeout(() => { target.textContent += '/second'; }, 1000.2);
"#,
        ),
    );
    let out = root.join("expanded.json");
    let report = root.join("report.json");
    let (reply, stderr) = run_expand(
        root,
        &out,
        &[
            "--execute",
            "--execute-time-ms",
            "1000",
            "--execution-report",
            report.to_str().expect("path"),
        ],
    );
    assert_eq!(reply["execution"]["status"], "executed", "{stderr}");
    let raw = report_json(&report);
    let model = report_json(&out);
    let time = &model["executedDocument"]["time"];
    assert_eq!(time["offered"], raw["timeStates"]["offered"]);
    assert_eq!(time["offered"].as_array().expect("times").len(), 2);
    assert_eq!(time["selection"]["timeMs"], 1000);
    let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = expanded_element_by_id(&tree, "ticks").expect("target");
    assert_eq!(expanded_text(target), "first/second");
}

#[test]
fn cancelled_interval_does_not_invent_a_state_beyond_the_horizon() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(
        root,
        &runtime_target_script(
            r#"
const interval = setInterval(() => {
  clearInterval(interval);
  target.textContent = 'done';
}, 6000);
"#,
        ),
    );
    let report = root.join("report.json");
    let (reply, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &report);
    assert_eq!(reply["execution"]["status"], "executed", "{stderr}");
    let raw = report_json(&report);
    let states = &raw["timeStates"];
    assert_eq!(states["beyondHorizon"], false);
    assert_eq!(states["capped"], false);
    let offered = states["offered"].as_array().expect("offered times");
    assert_eq!(offered.len(), 2);
    assert_eq!(offered[1]["timeMs"], 6000);
}

#[test]
fn zero_delay_interval_yields_to_a_queued_cancellation_without_changing_its_id() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(
        root,
        &runtime_target_script(
            r#"
target.id = 'counter';
let calls = 0;
const interval = setInterval(() => { calls++; }, 0);
setTimeout(() => {
  clearInterval(interval);
  target.textContent = String(calls);
}, 0);
"#,
        ),
    );
    let out = root.join("counter.json");
    let (reply, stderr) = run_expand(root, &out, &["--execute"]);
    assert_eq!(reply["execution"]["status"], "executed", "{stderr}");
    let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = expanded_element_by_id(&tree, "counter").expect("counter");
    assert_eq!(expanded_text(target), "1");
}

#[test]
fn unfinished_timer_deadline_keeps_combined_preview_unverified() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
setTimeout(() => target.textContent = 'complete', 600);
setTimeout(() => {
  target.textContent = 'partial';
  setInterval(() => {}, 0);
}, 700);
setTimeout(() => target.textContent = 'later', 800);
"#,
        ),
    );
    for label in ["fresh", "repeat"] {
        let path = directory.path().join(format!("{label}.json"));
        let (response, stderr) = run_expand(directory.path(), &path, &["--execute"]);
        let execution = &response["execution"];
        assert_eq!(execution["status"], "executed", "{stderr} {response}");
        assert_eq!(
            execution["verification"]["reason"], "timer-drain-incomplete",
            "{response}"
        );
        let model = expanded_model(&path);
        let times = &model["executedDocument"]["time"];
        assert_eq!(
            times["offered"].as_array().expect("states").len(),
            2,
            "{times}"
        );
        assert_eq!(times["offered"][1]["timeMs"], 600);
    }
    for ms in ["600", "700", "800"] {
        let path = directory.path().join(format!("at-{ms}.json"));
        let (response, stderr) = run_expand(
            directory.path(),
            &path,
            &["--execute", "--execute-time-ms", ms],
        );
        let execution = &response["execution"];
        if ms == "600" {
            assert_eq!(execution["status"], "executed", "{stderr} {response}");
            assert!(execution["verification"].is_null(), "{response}");
            assert_eq!(
                expanded_model(&path)["executedDocument"]["time"]["selection"]["id"],
                "t600"
            );
        } else {
            assert!(
                execution["reason"]
                    .as_str()
                    .is_some_and(|s| s.contains("not-an-offered-due-time")),
                "{stderr} {response}"
            );
        }
    }
}

#[test]
fn recurring_work_past_the_horizon_keeps_combined_preview_verifiable() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
let ticks = 0;
setInterval(() => target.textContent = String(++ticks), 2000);
"#,
        ),
    );
    let path = directory.path().join("interval.json");
    let (response, stderr) = run_expand(directory.path(), &path, &["--execute"]);
    let execution = &response["execution"];
    assert_eq!(execution["status"], "executed", "{stderr} {response}");
    assert!(execution["verification"].is_null(), "{response}");
    let model = expanded_model(&path);
    assert!(
        model["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .all(|diagnostic| diagnostic["code"] != "timer-drain-incomplete"),
        "{}",
        model["diagnostics"]
    );
    assert_eq!(model["executedDocument"]["time"]["beyondHorizon"], true);
}

#[test]
fn time_state_beyond_the_virtual_horizon_is_explicitly_unavailable() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
setTimeout(() => target.setAttribute('data-late', 'yes'), 11000);
"#,
        ),
    );
    let out = directory.path().join("time-late.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &["--execute", "--execute-time-ms", "11000"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("beyond-virtual-horizon")),
        "{stderr} {response}"
    );
}

#[test]
fn performance_now_animation_reaches_its_final_virtual_time_state() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
const start = performance.now();
const frame = () => {
  const progress = Math.min(1, (performance.now() - start) / 100);
  target.style.opacity = String(progress);
  if (progress < 1) requestAnimationFrame(frame);
};
requestAnimationFrame(frame);
"#,
        ),
    );
    let out = directory.path().join("performance-animation.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = find_element_by_tag(&root, "span").expect("executed span");
    let opacity = style_entries(target, "opacity")
        .into_iter()
        .find_map(|entry| entry["value"]["value"].as_f64());
    assert_eq!(
        opacity,
        Some(1.0),
        "{}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
}

fn write_next_shell_fixture(root: &Path) {
    let project = root.join("next-project");
    fs::create_dir_all(&project).expect("next project");
    fs::write(
        project.join("server-entry.cjs"),
        r#"exports.handler = (req, res) => {
  res.statusCode = 200;
  res.setHeader('content-type', 'text/html; charset=utf-8');
  res.end('<!doctype html><html lang="en"><head><title>Next fixture</title></head><body><main><h1>Server rendered dynamic</h1></main><script src="/_next/static/chunks/app.js" async=""></script><script>self.__next_f=self.__next_f||[];self.__next_f.push([1,"boot"])</script></body></html>');
};
"#,
    )
    .expect("server entry");
    let model_dir = root.join("next-model");
    let view = model_dir.join("browserless-next");
    fs::create_dir_all(view.join("_next/static/chunks")).expect("next chunks");
    fs::create_dir_all(view.join("shells")).expect("next shells");
    fs::write(
        view.join("_next/static/chunks/app.js"),
        r#"const main = document.querySelector('main');
main.setAttribute('data-hydrated', 'yes');
const span = document.createElement('span');
span.id = 'hydrated-proof';
span.textContent = 'Hydrated shell';
main.appendChild(span);
"#,
    )
    .expect("next client chunk");
    fs::write(
        view.join("shells/index.html"),
        r#"<!doctype html><html lang="en"><head><title>Next fixture</title></head><body><main><h1>Server rendered</h1></main><script src="/_next/static/chunks/app.js" async=""></script><script>self.__next_f=self.__next_f||[];self.__next_f.push([1,"boot"])</script></body></html>"#,
    )
    .expect("next shell");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../dui-expand/tests/fixtures/obora-shaped-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(fixture).expect("source model fixture"))
            .expect("model json");
    model["screens"] = serde_json::json!([
        {
            "id":"route:/",
            "name":"Home",
            "route":"/",
            "component":"src/routes/login.tsx#LoginCard",
            "origin":"syntax",
            "location":{"file":"src/routes/login.tsx","line":1,"column":1,"start":0,"end":1}
        },
        {
            "id":"route:/users/[id]",
            "name":"User",
            "route":"/users/[id]",
            "component":"src/routes/login.tsx#LoginPage",
            "origin":"syntax",
            "location":{"file":"src/routes/login.tsx","line":1,"column":1,"start":0,"end":1}
        }
    ]);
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
    fs::write(
        root.join("next-inputs.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {
                "slots": {},
                "expressions": {},
                "execution": {
                    "artifactRoot": "browserless-next",
                    "classicScripts": "document-order",
                    "routeShells": {
                        "/": {"html":"browserless-next/shells/index.html","routeShell":true},
                        "/users/[id]": {
                            "reason":"route /users/[id]: no prerendered HTML document was emitted at .next/server/app/users/[id].html",
                            "server": {
                                "buildOutput": ".",
                                "entry": "server-entry.cjs",
                                "dependencyRoots": [],
                                "route": "/users/[id]",
                                "contract": {"export":"handler","construct":"direct","invoke":"node"},
                                "matcher": {
                                    "page": "/users/[id]",
                                    "regex": "^/users/([^/]+?)(?:/)?$",
                                    "namedRegex": "^/users/(?<nxtPid>[^/]+?)(?:/)?$",
                                    "routeKeys": {"nxtPid":"nxtPid"}
                                }
                            }
                        }
                    }
                }
            }}
        }))
        .expect("inputs json"),
    )
    .expect("next inputs");
}

fn run_next_expand(root: &Path, component: &str, out: &Path) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg("expand")
        .arg(root.join("next-model/source-model.json"))
        .arg("--component")
        .arg(component)
        .arg("--inputs")
        .arg(root.join("next-inputs.json"))
        .arg("--width")
        .arg("390")
        .arg("--height")
        .arg("844")
        .arg("--out")
        .arg(out)
        .arg("--execute")
        .output()
        .expect("dui expand runs");
    serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        serde_json::json!({
            "status":"not-json",
            "stderr":String::from_utf8_lossy(&output.stderr)
        })
    })
}

#[test]
fn next_prerendered_shell_executes_and_dynamic_route_server_renders() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_next_shell_fixture(directory.path());
    let prerendered = directory.path().join("next-executed.json");
    let response = run_next_expand(
        directory.path(),
        "src/routes/login.tsx#LoginCard",
        &prerendered,
    );
    assert_eq!(response["status"], "ok", "{response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&prerendered).expect("expanded output");
    assert!(expanded.contains("Hydrated shell"));
    assert!(expanded.contains("data-hydrated"));

    let dynamic = directory.path().join("next-dynamic.json");
    let response = run_next_expand(directory.path(), "src/routes/login.tsx#LoginPage", &dynamic);
    assert_eq!(response["status"], "ok", "{response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&dynamic).expect("expanded output");
    assert!(expanded.contains("Server rendered dynamic"), "{expanded}");
    assert!(expanded.contains("Hydrated shell"), "{expanded}");
}

#[test]
fn dynamic_server_render_rejects_wrong_route_and_reports_missing_entry() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_next_shell_fixture(directory.path());
    let inputs_path = directory.path().join("next-inputs.json");
    let mut inputs: Value =
        serde_json::from_slice(&fs::read(&inputs_path).expect("inputs")).expect("inputs json");
    inputs["states"]["default"]["execution"]["routeShells"]["/users/[id]"]["server"]["matcher"]["regex"] =
        serde_json::json!("^/users/([^/]+?)/different(?:/)?$");
    inputs["states"]["default"]["execution"]["routeShells"]["/users/[id]"]["server"]["matcher"]["namedRegex"] =
        serde_json::json!("^/users/(?<nxtPid>[^/]+?)/different(?:/)?$");
    fs::write(
        &inputs_path,
        serde_json::to_vec(&inputs).expect("inputs json"),
    )
    .expect("inputs");
    let wrong = directory.path().join("next-wrong-route.json");
    let response = run_next_expand(directory.path(), "src/routes/login.tsx#LoginPage", &wrong);
    assert_eq!(response["status"], "ok");
    assert_eq!(response["execution"]["status"], "execution-failed");
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("execution-input-missing"), "{reason}");
    assert!(reason.contains("does not match"), "{reason}");

    let directory = tempfile::tempdir().expect("tempdir");
    write_next_shell_fixture(directory.path());
    fs::remove_file(directory.path().join("next-project/server-entry.cjs")).expect("remove entry");
    let missing = directory.path().join("next-missing-entry.json");
    let response = run_next_expand(directory.path(), "src/routes/login.tsx#LoginPage", &missing);
    assert_eq!(response["status"], "ok");
    assert_eq!(response["execution"]["status"], "execution-failed");
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("execution-input-missing"), "{reason}");
    assert!(reason.contains("built server entry is missing"), "{reason}");
}

fn write_layout_chain_fixture(root: &Path, script: &str) {
    let project = root.join("project");
    fs::create_dir_all(project.join("dist/assets")).expect("project assets");
    fs::write(project.join("dist/assets/index.js"), script).expect("client module");
    fs::write(
        project.join("dist/index.html"),
        r#"<!doctype html><html><head><title>layout-chain</title></head><body><div id="root"></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("client shell");
    let model_dir = root.join("model");
    fs::create_dir_all(&model_dir).expect("model dir");
    let loc = serde_json::json!({"file":"src/app.tsx","line":1,"column":1,"start":0,"end":1});
    let source_model = serde_json::json!({
        "schemaVersion": 1,
        "extractor": {"name": "dui-lang-typescript", "version": "0.2.0"},
        "files": [{"path": "src/app.tsx", "language": "typescript", "sha256": "0000000000000000000000000000000000000000000000000000000000000000"}],
        "screens": [{
            "id": "route:/workspace",
            "name": "WorkspacePage",
            "route": "/workspace",
            "component": "src/app.tsx#WorkspacePage",
            "layoutChain": ["src/app.tsx#RootLayout"],
            "origin": "syntax",
            "location": loc,
        }],
        "components": [
            {
                "id": "src/app.tsx#RootLayout",
                "name": "RootLayout",
                "location": loc,
                "root": {
                    "kind": "element",
                    "id": "src/app.tsx#RootLayout@0",
                    "tag": "div",
                    "children": [
                        {
                            "kind": "element",
                            "id": "src/app.tsx#RootLayout@0.0",
                            "tag": "header",
                            "children": [{
                                "kind": "text",
                                "id": "src/app.tsx#RootLayout@0.0.0",
                                "parts": [{"kind": "literal", "value": "Shell"}],
                                "location": loc,
                            }],
                            "location": loc,
                        },
                        {
                            "kind": "element",
                            "id": "src/app.tsx#RootLayout@0.1",
                            "tag": "RouteSlot",
                            "role": "routeOutlet",
                            "roleProvenance": {
                                "origin": "syntax",
                                "rule": "neutral-router-outlet",
                                "module": "neutral-router",
                                "symbol": "RouteSlot"
                            },
                            "module": "neutral-router",
                            "location": loc,
                        }
                    ],
                    "location": loc,
                }
            },
            {
                "id": "src/app.tsx#WorkspacePage",
                "name": "WorkspacePage",
                "location": loc,
                "root": {
                    "kind": "element",
                    "id": "src/app.tsx#WorkspacePage@0",
                    "tag": "section",
                    "children": [{
                        "kind": "text",
                        "id": "src/app.tsx#WorkspacePage@0.0",
                        "parts": [{"kind": "literal", "value": "Workspace Body"}],
                        "location": loc,
                    }],
                    "location": loc,
                }
            }
        ],
        "edges": [],
        "diagnostics": [],
    });
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec_pretty(&source_model).expect("source model json"),
    )
    .expect("source model");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("snapshot");
}

#[test]
fn layout_chain_routed_screen_executes_and_validates_composed_tree() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_layout_chain_fixture(
        directory.path(),
        r#"
const mount = document.getElementById('root');
const shell = document.createElement('div');
const header = document.createElement('header');
header.textContent = 'Shell';
const section = document.createElement('section');
section.textContent = 'Executed Workspace';
shell.append(header, section);
mount.append(shell);
"#,
    );
    let out = directory.path().join("layout-chain-exec.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .args([
            "expand",
            directory
                .path()
                .join("model/source-model.json")
                .to_str()
                .expect("model path"),
            "--component",
            "src/app.tsx#WorkspacePage",
            "--width",
            "1280",
            "--height",
            "800",
            "--out",
            out.to_str().expect("out path"),
            "--execute",
        ])
        .output()
        .expect("run dui expand");
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(
        output.status.success(),
        "expand failed: {} {stderr}",
        String::from_utf8_lossy(&output.stdout)
    );
    let response: Value = serde_json::from_slice(&output.stdout).expect("response json");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let root = expanded_root(&out, "src/app.tsx#WorkspacePage");
    assert!(find_element_by_tag(&root, "header").is_some());
    assert!(find_element_by_tag(&root, "section").is_some());
    assert!(expanded_text(&root).contains("Executed Workspace"));
}

#[test]
fn layout_chain_routed_screen_without_leaf_tag_falls_back_labelled() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_layout_chain_fixture(
        directory.path(),
        r#"
const mount = document.getElementById('root');
const shell = document.createElement('div');
const header = document.createElement('header');
header.textContent = 'Shell';
const redirected = document.createElement('main');
redirected.textContent = 'Redirected';
shell.append(header, redirected);
mount.append(shell);
"#,
    );
    let out = directory.path().join("layout-chain-fallback.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .args([
            "expand",
            directory
                .path()
                .join("model/source-model.json")
                .to_str()
                .expect("model path"),
            "--component",
            "src/app.tsx#WorkspacePage",
            "--width",
            "1280",
            "--height",
            "800",
            "--out",
            out.to_str().expect("out path"),
            "--execute",
        ])
        .output()
        .expect("run dui expand");
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(
        output.status.success(),
        "expand failed: {} {stderr}",
        String::from_utf8_lossy(&output.stdout)
    );
    let response: Value = serde_json::from_slice(&output.stdout).expect("response json");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("execution-proof-missing")),
        "{response}"
    );
    let root = expanded_root(&out, "src/app.tsx#WorkspacePage");
    assert!(find_element_by_tag(&root, "header").is_some());
    assert!(find_element_by_tag(&root, "section").is_some());
    assert!(expanded_text(&root).contains("Workspace Body"));
}

#[test]
fn fetch_inline_data_keeps_response_bytes_and_redacts_network_records() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const main = document.body.appendChild(document.createElement('main'));
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const result = main.appendChild(document.createElement('p'));
result.id = 'inline-result';
const controller = new AbortController();
controller.abort();
const binary = 'data:application/octet-stream;base64,AP8B';
const rejected = p => p.then(() => 'accepted', err => err.name);
Promise.all([
  fetch(new Request(binary + '#private-fragment')),
  fetch('data:text/plain;charset=utf-8,hello%20%E4%B8%96%E7%95%8C'),
  fetch('data:,override-secret').then(r => r.text()),
  rejected(fetch('data:,failure-secret')),
  rejected(fetch('data:;base64,invalid%')),
  rejected(fetch('data:,aborted-secret', { signal: controller.signal })),
]).then(async ([r, text, override, failure, malformed, aborted]) => {
  const clone = r.clone();
  const checks = [r.ok, r.status === 200, r.type === 'basic', r.url === binary,
    clone.url === binary, clone.type === 'basic',
    r.headers.get('content-type') === 'application/octet-stream',
    new Uint8Array(await clone.arrayBuffer()).join(',') === '0,255,1',
    override === 'declared', failure === 'TypeError', await text.text() === 'hello 世界', malformed === 'TypeError', aborted === 'AbortError'];
  result.textContent = checks.every(Boolean) ? 'passed' : checks.join(',');
});
fetch('data:,post-secret', {method:'POST', body:'payload'});
fetch('data:,large-secret' + 'a'.repeat(1048576));
fetch('data:,pending-secret');
fetch('/unanswered');
"#,
    );
    let inputs_path = root.join("inputs.json");
    let mut inputs = report_json(&inputs_path);
    inputs["states"]["default"]["execution"]["resources"] = serde_json::json!({
        "data:,override-secret": {"body":"declared","contentType":"text/plain"}
    });
    inputs["states"]["default"]["environment"]["resources"] = serde_json::json!({
        "data:,failure-secret": "failed",
        "data:,pending-secret": "unknown"
    });
    fs::write(inputs_path, inputs.to_string()).expect("inputs");
    let path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_execute_with_report(root, &out, &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let expanded = fs::read_to_string(out).expect("expanded");
    assert_eq!(
        expanded_text_by_id(&expanded, "src/routes/login.tsx#LoginCard", "inline-result")
            .expect("result"),
        "passed"
    );
    let network = &report_json(&path)["network"];
    for (kind, count) in [("answered", 2), ("failed", 3), ("pending", 3)] {
        let rows = network[kind].as_array().expect("network records");
        assert_eq!(
            rows.iter()
                .filter(|r| r["source"] == "inline" && r["url"] == "data:")
                .count(),
            count
        );
    }
    assert!(
        network["pending"]
            .as_array()
            .expect("pending")
            .iter()
            .any(|r| r["url"]
                .as_str()
                .is_some_and(|u| u.ends_with("/unanswered")))
    );
    let serialized = network.to_string();
    for private in [
        "AP8B",
        "hello",
        "invalid%",
        "secret",
        "payload",
        "private-fragment",
    ] {
        assert!(!serialized.contains(private));
    }
}

#[test]
fn offline_request_identity_keeps_private_headers_and_writes_out_of_static_replay() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.textContent = 'offline requests';
document.body.appendChild(main);
const url = '/local-data.json';
fetch(url, {method: 'POST', body: 'synthetic-request-body'});
fetch('https://example.invalid/local-data.json', {credentials: 'include'});
fetch('/directory?variant=1');
const directoryRead = new XMLHttpRequest();
directoryRead.open('GET', '/directory');
directoryRead.send();
fetch(url, {method: 'DELETE'});
const privateUrl = 'https://user:synthetic-password@cdn.example/file';
fetch(privateUrl).catch(() => {});
const privateRead = new XMLHttpRequest();
privateRead.open('GET', privateUrl);
privateRead.send();
fetch(url, {headers: [['Range', 'bytes=0-1']]});
fetch('/missing', {headers: {Authorization: 'synthetic-auth-token'}});
fetch('/tuple', {headers: [['X-Private-Name', 'synthetic-tuple-value']]});
fetch(new Request('/request', {headers: {'X-Custom': 'synthetic-request-value'}}));
fetch('/broken', {headers: { [Symbol.iterator]() { throw Error('synthetic-iterator-error'); } }});
const write = new XMLHttpRequest();
write.open('PUT', url);
write.send('synthetic-xhr-body');
const auth = new XMLHttpRequest();
auth.open('GET', '/auth');
auth.setRequestHeader('X-Private-Name', 'synthetic-xhr-value');
auth.send();
const read = new XMLHttpRequest();
read.open('GET', url);
read.setRequestHeader('Authorization', 'synthetic-stale-token');
read.open('GET', url);
read.withCredentials = true;
read.send();
fetch(url);
"#,
    );
    fs::create_dir(root.join("project/dist/directory")).expect("directory");
    fs::write(root.join("project/dist/local-data.json"), "{}").expect("local json");
    let report = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    let network = &evidence["network"];
    let answered = network["answered"].as_array().expect("answered");
    let pending = network["pending"].as_array().expect("pending");
    assert_eq!(answered.len(), 2);
    for api in ["fetch", "XMLHttpRequest"] {
        assert!(
            answered
                .iter()
                .any(|r| r["type"] == api && r["source"] == "local-file")
        );
        assert!(
            pending
                .iter()
                .any(|r| r["type"] == api && r["hasBody"] == true)
        );
    }
    assert_eq!(pending.len(), 12);
    let failed = network["failed"].as_array().expect("failed");
    assert_eq!(failed.len(), 2);
    assert!(failed.iter().all(|r| r["url"] == "https://cdn.example"));
    assert_eq!(
        pending
            .iter()
            .filter(|r| r["hasAuthorHeaders"] == true)
            .count(),
        6
    );
    let serialized = evidence.to_string().to_lowercase();
    for marker in ["synthetic-", "x-private-name", "bytes=0-1"] {
        assert!(
            !serialized.contains(marker),
            "private request data in report"
        );
    }
}

#[test]
fn fetch_api_classes_and_controlled_fetch_return_standard_instances() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const madeHeaders = new Headers({ 'x-check': 'ok' });
const madeResponse = new Response('created', { status: 201, headers: madeHeaders });
const controller = new AbortController();
const madeRequest = new Request('/api/declared', {
  method: 'GET',
  headers: madeHeaders,
  signal: controller.signal,
});
const clonedRequest = madeRequest.clone();
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const summary = document.createElement('p');
summary.id = 'fetch-summary';
main.appendChild(summary);
document.body.appendChild(main);

Promise.all([fetch(madeRequest), fetch('/local-data.json')]).then(async ([declaredRes, localRes]) => {
  const declaredClone = declaredRes.clone();
  const localClone = localRes.clone();
  const declaredJson = await declaredRes.json();
  const localJson = await localRes.json();
  const checks = [
    madeResponse instanceof Response,
    madeResponse.headers instanceof Headers,
    madeResponse.headers.get('x-check') === 'ok',
    madeRequest instanceof Request,
    madeRequest.headers instanceof Headers,
    clonedRequest instanceof Request,
    declaredRes instanceof Response,
    declaredRes.headers instanceof Headers,
    declaredClone instanceof Response,
    declaredClone.url === declaredRes.url,
    declaredRes.url.endsWith('/api/declared'),
    localRes instanceof Response,
    localRes.headers instanceof Headers,
    localClone instanceof Response,
    localClone.url === localRes.url,
  ];
  summary.textContent = `all=${checks.every(Boolean)} declared=${declaredJson.source} local=${localJson.source}`;
});
"#,
    );
    fs::write(
        directory.path().join("project/dist/local-data.json"),
        r#"{"source":"local-file"}"#,
    )
    .expect("local json");
    fs::write(
        directory.path().join("inputs.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {
                "slots": {},
                "expressions": {},
                "environment": {
                    "language": "en-US",
                    "resources": {}
                },
                "execution": {
                    "url": "/demo",
                    "resources": {
                        "/api/declared": {
                            "contentType": "application/json",
                            "body": {"source": "declared-resource"}
                        }
                    }
                }
            }}
        }))
        .expect("inputs json"),
    )
    .expect("inputs");

    let out = directory.path().join("fetch-classes.json");
    let report_path = directory.path().join("fetch-classes-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    let summary = expanded_text_by_id(&expanded, "src/routes/login.tsx#LoginCard", "fetch-summary")
        .expect("fetch summary element");
    assert_eq!(
        summary, "all=true declared=declared-resource local=local-file",
        "unexpected fetch API check summary: {summary}"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["settled"], true);
    assert_eq!(
        report["network"]["answered"].as_array().map(Vec::len),
        Some(2),
        "{report}"
    );
    assert_eq!(
        report["network"]["pending"].as_array().map(Vec::len),
        Some(0),
        "{report}"
    );
}

#[test]
fn fetch_api_construction_performs_no_network_access_and_undeclared_fetch_stays_pending() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback listener");
    listener
        .set_nonblocking(true)
        .expect("nonblocking loopback listener");
    let addr = listener.local_addr().expect("listener address");
    let constructed_url = format!("http://{addr}/constructed-only");
    let undeclared_url = format!("http://{addr}/undeclared");

    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &format!(
            r#"
const headers = new Headers({{ 'x-probe': '1' }});
const constructedResponse = new Response('offline', {{ status: 200, headers }});
const constructedRequest = new Request('{constructed_url}', {{ method: 'POST', headers }});
const pendingRequest = new Request('{undeclared_url}', {{ method: 'POST', headers }});
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const status = document.createElement('p');
status.id = 'pending-status';
status.textContent = `constructed=${{constructedResponse instanceof Response && constructedRequest instanceof Request}} state=pending`;
main.appendChild(status);
document.body.appendChild(main);
fetch(pendingRequest).then(
  () => {{ status.textContent = 'state=resolved'; }},
  () => {{ status.textContent = 'state=rejected'; }},
);
"#
        ),
    );

    let out = directory.path().join("fetch-pending.json");
    let report_path = directory.path().join("fetch-pending-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    let status = expanded_text_by_id(
        &expanded,
        "src/routes/login.tsx#LoginCard",
        "pending-status",
    )
    .expect("pending status element");
    assert_eq!(status, "constructed=true state=pending");

    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["settled"], true);
    assert_eq!(
        report["network"]["answered"].as_array().map(Vec::len),
        Some(0),
        "{report}"
    );
    assert_eq!(
        report["network"]["failed"].as_array().map(Vec::len),
        Some(0),
        "{report}"
    );
    let pending = report["network"]["pending"]
        .as_array()
        .expect("pending array");
    assert_eq!(pending.len(), 1, "{report}");
    assert_eq!(pending[0]["url"], undeclared_url);
    assert_eq!(pending[0]["init"]["method"], "POST");
    match listener.accept() {
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
        Ok((_, peer)) => panic!("sandbox performed unexpected network connection from {peer}"),
        Err(error) => panic!("unexpected listener error: {error}"),
    }
}

#[test]
fn secure_context_exposes_clipboard_api_records_writes_and_denies_reads() {
    let sentinel = "dui-clipboard-sandbox-sentinel-892";
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &format!(
            r#"
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const out = document.createElement('p');
out.id = 'clipboard-summary';
main.appendChild(out);
document.body.appendChild(main);

let illegalConstructorThrew = false;
try {{
  new Clipboard();
}} catch (error) {{
  illegalConstructorThrew = error instanceof TypeError;
}}

const checks = [
  window.isSecureContext === true,
  'clipboard' in navigator,
  navigator.clipboard === navigator.clipboard,
  navigator.clipboard instanceof Clipboard,
  navigator.clipboard instanceof EventTarget,
  Object.prototype.toString.call(navigator.clipboard) === '[object Clipboard]',
  typeof navigator.clipboard.readText === 'function',
  typeof navigator.clipboard.writeText === 'function',
  typeof navigator.clipboard.read === 'function',
  typeof navigator.clipboard.write === 'function',
  illegalConstructorThrew,
];

(async () => {{
  const writeTextResult = await navigator.clipboard.writeText('{sentinel}');
  const item = new ClipboardItem({{ 'text/plain': 'rich-payload' }});
  const writeResult = await navigator.clipboard.write([item]);
  let readTextError = 'none';
  try {{
    await navigator.clipboard.readText();
  }} catch (error) {{
    readTextError = `${{error instanceof DOMException}}:${{error?.name}}`;
  }}
  let readError = 'none';
  try {{
    await navigator.clipboard.read();
  }} catch (error) {{
    readError = `${{error instanceof DOMException}}:${{error?.name}}`;
  }}
  let missingArgError = 'none';
  try {{
    await navigator.clipboard.writeText();
  }} catch (error) {{
    missingArgError = error?.name ?? 'unknown';
  }}
  out.textContent = `shape=${{checks.every(Boolean)}} wt=${{writeTextResult === undefined}} w=${{writeResult === undefined}} rt=${{readTextError}} r=${{readError}} arg=${{missingArgError}}`;
}})();
"#
        ),
    );

    let out = directory.path().join("clipboard-secure.json");
    let report_path = directory.path().join("clipboard-secure-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let expanded = fs::read_to_string(&out).expect("expanded json");
    let summary = expanded_text_by_id(
        &expanded,
        "src/routes/login.tsx#LoginCard",
        "clipboard-summary",
    )
    .expect("clipboard summary element");
    assert_eq!(
        summary,
        "shape=true wt=true w=true rt=true:NotAllowedError r=true:NotAllowedError arg=TypeError",
        "unexpected clipboard summary: {summary}"
    );

    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["settled"], true);
    assert_eq!(report["input"]["isSecureContext"], true);
    let writes = report["clipboard"]["writes"]
        .as_array()
        .expect("clipboard writes array");
    assert_eq!(writes.len(), 2, "{report}");
    assert_eq!(writes[0]["method"], "writeText");
    assert_eq!(writes[0]["text"], sentinel);
    assert_eq!(writes[1]["method"], "write");
    assert_eq!(
        writes[1]["items"][0]["types"],
        serde_json::json!(["text/plain"])
    );

    let reads = report["clipboard"]["reads"]
        .as_array()
        .expect("clipboard reads array");
    assert_eq!(reads.len(), 2, "{report}");
    assert_eq!(reads[0]["method"], "readText");
    assert_eq!(reads[0]["status"], "denied");
    assert_eq!(reads[0]["error"], "NotAllowedError");
    assert_eq!(reads[1]["method"], "read");
    assert_eq!(reads[1]["status"], "denied");
    assert_eq!(reads[1]["error"], "NotAllowedError");

    if let Ok(output) = Command::new("pbpaste").output()
        && output.status.success()
    {
        assert_ne!(
            output.stdout,
            sentinel.as_bytes(),
            "sandbox must never write to the host clipboard"
        );
    }
}

#[test]
fn clipboard_api_follows_origin_trustworthiness_for_loopback_and_insecure_http() {
    let cases = [
        ("http://127.0.0.1:4173/demo", true),
        ("http://localhost:3000/demo", true),
        ("http://[::1]:8080/demo", true),
        ("http://example.com/demo", false),
    ];

    for (index, (base_url, expect_secure)) in cases.iter().enumerate() {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            r#"
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const out = document.createElement('p');
out.id = 'origin-summary';
const hasClipboard = 'clipboard' in navigator;
const hasWriteText = typeof navigator.clipboard?.writeText === 'function';
const hasClass = typeof Clipboard === 'function' && typeof ClipboardItem === 'function';
out.textContent = `secure=${window.isSecureContext} in=${hasClipboard} writeText=${hasWriteText} ctor=${hasClass}`;
main.appendChild(out);
document.body.appendChild(main);
"#,
        );

        let out = directory
            .path()
            .join(format!("clipboard-origin-{index}.json"));
        let report_path = directory
            .path()
            .join(format!("clipboard-origin-report-{index}.json"));
        let (response, stderr) = run_expand(
            directory.path(),
            &out,
            &[
                "--execute",
                "--execute-base-url",
                base_url,
                "--execution-report",
                report_path.to_str().expect("report path"),
            ],
        );
        assert_eq!(response["status"], "ok", "{base_url}: {stderr}");
        assert_eq!(
            response["execution"]["status"], "executed",
            "{base_url}: {response}"
        );

        let expanded = fs::read_to_string(&out).expect("expanded json");
        let summary = expanded_text_by_id(
            &expanded,
            "src/routes/login.tsx#LoginCard",
            "origin-summary",
        )
        .expect("origin summary element");
        let expected = format!(
            "secure={expect_secure} in={expect_secure} writeText={expect_secure} ctor={expect_secure}"
        );
        assert_eq!(summary, expected, "unexpected summary for {base_url}");

        let report: Value =
            serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
        assert_eq!(
            report["input"]["isSecureContext"], *expect_secure,
            "{base_url}"
        );
    }
}

fn write_sveltekit_server_fixture(root: &Path, mode: &str) {
    let project = root.join("sveltekit-project");
    let output = project.join(".svelte-kit/output");
    fs::create_dir_all(output.join("server")).expect("server output");
    fs::create_dir_all(output.join("client")).expect("client output");
    let server = match mode {
        "wrong-route" => {
            r#"export function create_server() { return { async init() {}, async respond() { return new Response('missing', { status: 404, headers: { 'content-type': 'text/html' } }); } }; }"#
        }
        "confined" => {
            r#"import fs from 'node:fs';
import { createRequire } from 'node:module';
export function create_server() { return { async init() {}, async respond() { try { await import('node:net'); } catch {} const require = createRequire(import.meta.url); try { require('node:net'); } catch {} try { fs.writeFileSync(process.env.DUI_SENTINEL ?? '/tmp/dui-server-escape', 'escape'); } catch {} try { await fetch('https://example.invalid/api'); } catch {} return new Response('<!doctype html><html><body>partial</body></html>', { status: 200, headers: { 'content-type': 'text/html' } }); } }; }"#
        }
        _ => {
            r#"export function create_server(manifest) { return { async init() {}, async respond(request) { const path = new URL(request.url).pathname; if (path !== manifest.route) return new Response('missing', { status: 404, headers: { 'content-type': 'text/html' } }); const html = `<!doctype html><html lang="en"><head><title>server fixture</title></head><body><div style="display: contents"><main><h1>Server demo</h1></main></div><script>window.__boot={};\nimport('./entry.js').then((mod) => mod.boot());</script></body></html>`; return new Response(html, { status: 200, headers: { 'content-type': 'text/html', 'x-sveltekit-page': 'true' } }); } }; }"#
        }
    };
    fs::write(output.join("server/index.js"), server).expect("server entry");
    let matcher_source = if mode == "wrong-route" {
        "\\/different\\/?"
    } else {
        "\\/demo\\/?"
    };
    fs::write(
        output.join("server/manifest.js"),
        format!(
            "export const manifest = {{ route: '/demo', routes: [{{ id: '/demo', pattern: /^{}$/, params: [] }}] }};",
            matcher_source
        ),
    )
    .expect("server manifest");
    fs::write(
        output.join("client/entry.js"),
        r#"export function boot() { const main = document.querySelector('main'); main.setAttribute('data-hydrated', 'yes'); const span = document.createElement('span'); span.id = 'server-hydrated'; span.textContent = 'Server hydration executed'; main.appendChild(span); }"#,
    )
    .expect("client entry");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../dui-expand/tests/fixtures/obora-shaped-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(fixture).expect("source model fixture"))
            .expect("model json");
    model["screens"] = serde_json::json!([{
        "id":"route:/demo",
        "name":"Demo",
        "route":"/demo",
        "component":"src/routes/login.tsx#LoginCard",
        "origin":"syntax",
        "location":{"file":"src/routes/login.tsx","line":1,"column":1,"start":0,"end":1}
    }]);
    let model_dir = root.join(format!("sveltekit-model-{mode}"));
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
    fs::write(
        model_dir.join("source-inputs.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {
                "slots": {},
                "expressions": {},
                "execution": {
                    "artifactRoot": ".svelte-kit/output/client",
                    "routeShells": {
                        "/demo": {
                            "reason":"route /demo: no prerendered HTML document was emitted by the SvelteKit build",
                            "server": {
                                "buildOutput": ".svelte-kit/output",
                                "entry": if mode == "missing-entry" { ".svelte-kit/output/server/absent.js" } else { ".svelte-kit/output/server/index.js" },
                                "dependencyRoots": ["node_modules"],
                                "route": "/demo",
                                "contract": {
                                    "export":"create_server",
                                    "construct":"factory",
                                    "invoke":"respond",
                                    "manifest": {"module":".svelte-kit/output/server/manifest.js","export":"manifest"},
                                    "initialize": true,
                                    "assetReader": true,
                                    "assetRoots": ["","client","server"]
                                },
                                "matcher": {
                                    "page": "/demo",
                                    "regex": if mode == "wrong-route" { "^\\/different\\/?$" } else { "^\\/demo\\/?$" },
                                    "params": []
                                }
                            }
                        }
                    }
                }
            }}
        }))
        .expect("inputs json"),
    )
    .expect("source inputs");
}

fn run_sveltekit_fixture(root: &Path, mode: &str, out: &Path) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg("expand")
        .arg(root.join(format!("sveltekit-model-{mode}/source-model.json")))
        .arg("--component")
        .arg("src/routes/login.tsx#LoginCard")
        .arg("--width")
        .arg("390")
        .arg("--height")
        .arg("844")
        .arg("--out")
        .arg(out)
        .arg("--execute")
        .output()
        .expect("dui expand runs");
    serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        serde_json::json!({"status":"not-json","stderr":String::from_utf8_lossy(&output.stderr)})
    })
}

#[test]
fn sveltekit_server_output_renders_then_hydrates_in_browserless_execution() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_sveltekit_server_fixture(directory.path(), "positive");
    let out = directory.path().join("sveltekit-executed.json");
    let response = run_sveltekit_fixture(directory.path(), "positive", &out);
    assert_eq!(response["status"], "ok", "{response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{}",
        response["execution"]["reason"]
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("Server hydration executed"), "{expanded}");
    assert!(expanded.contains("data-hydrated"), "{expanded}");
}

#[test]
fn sveltekit_server_wrong_route_and_missing_entry_are_never_accepted() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_sveltekit_server_fixture(directory.path(), "wrong-route");
    let out = directory.path().join("wrong-route.json");
    let response = run_sveltekit_fixture(directory.path(), "wrong-route", &out);
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("official built route")),
        "{}",
        response["execution"]["reason"]
    );

    write_sveltekit_server_fixture(directory.path(), "missing-entry");
    let out = directory.path().join("missing-entry.json");
    let response = run_sveltekit_fixture(directory.path(), "missing-entry", &out);
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("built server entry is missing")),
        "{}",
        response["execution"]["reason"]
    );
}

#[test]
fn sveltekit_server_confinement_blocks_network_and_host_writes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_sveltekit_server_fixture(directory.path(), "confined");
    let sentinel = directory.path().join("host-write-sentinel");
    let out = directory.path().join("confined.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg("expand")
        .arg(
            directory
                .path()
                .join("sveltekit-model-confined/source-model.json"),
        )
        .arg("--component")
        .arg("src/routes/login.tsx#LoginCard")
        .arg("--out")
        .arg(&out)
        .arg("--execute")
        .env("DUI_SENTINEL", &sentinel)
        .output()
        .expect("dui expand runs");
    let response: Value = serde_json::from_slice(&output.stdout).expect("json response");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("no declared server resource answer")),
        "{}",
        response["execution"]["reason"]
    );
    assert!(
        !sentinel.exists(),
        "server output wrote outside its temp root"
    );
}

fn write_document_app_fixture(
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

fn run_document_app_expand_viewport(
    root: &Path,
    component: &str,
    width: f64,
    out: &Path,
    extra: &[&str],
) -> (Value, String) {
    run_document_app_expand_size(root, component, width, 920.0, out, extra)
}

fn run_document_app_expand_size(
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

fn run_document_app_expand(
    root: &Path,
    component: &str,
    out: &Path,
    extra: &[&str],
) -> (Value, String) {
    run_document_app_expand_viewport(root, component, 1440.0, out, extra)
}

fn run_document_app_static_expand_viewport(
    root: &Path,
    component: &str,
    width: f64,
    out: &Path,
    extra: &[&str],
) -> (Value, String) {
    run_document_app_static_expand_size(root, component, Some(width), Some(920.0), out, extra)
}

fn run_document_app_static_expand_size(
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

#[test]
fn document_screen_uses_the_mapped_member_not_a_competing_workspace_shell() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><script type="module" src="/assets/index.js"></script></head><body><div id="app"></div></body></html>"#;
    write_document_app_fixture(
        root,
        html,
        html,
        "const h = document.createElement('h1'); h.textContent = 'Wrong workspace'; document.querySelector('#app').append(h);",
        &[],
    );
    let project = root.join("doc-app");
    let member = project.join("packages/site/output");
    fs::create_dir_all(member.join("assets")).expect("member");
    fs::write(member.join("index.html"), html).expect("html");
    fs::write(
        member.join("assets/index.js"),
        "const h = document.createElement('h1'); h.textContent = 'Selected member'; document.querySelector('#app').append(h);",
    )
    .expect("member module");
    let out = root.join("expanded.json");
    let expand = |app: &str| {
        fs::write(
            root.join("doc-model/snapshot.json"),
            serde_json::json!({"projectRoot":project,"app":app}).to_string(),
        )
        .expect("snapshot");
        let result = Command::new(env!("CARGO_BIN_EXE_dui"))
            .arg("expand")
            .arg(root.join("doc-model/source-model.json"))
            .args(["--component", "index.html#document", "--execute", "--out"])
            .arg(&out)
            .output()
            .expect("expand");
        serde_json::from_slice::<Value>(&result.stdout).expect("report")
    };
    let report = expand("packages/site/output");
    assert_eq!(report["execution"]["status"], "executed", "{report}");
    let text = fs::read_to_string(&out).expect("model");
    assert!(text.contains("Selected member") && !text.contains("Wrong workspace"));
    for invalid in ["packages/missing", "../doc-app", "/tmp", "packages/../dist"] {
        let report = expand(invalid);
        assert_eq!(
            report["execution"]["status"], "execution-failed",
            "{report}"
        );
        assert!(
            report["execution"]["reason"]
                .as_str()
                .expect("reason")
                .contains("mapped app directory")
        );
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(project.join("dist"), project.join("link")).expect("link");
        assert_eq!(expand("link")["execution"]["status"], "execution-failed");
    }
    let (explicit, _) = run_document_app_expand(root, "index.html#document", &out, &[]);
    assert_eq!(explicit["execution"]["status"], "executed", "{explicit}");
    assert!(
        fs::read_to_string(&out)
            .expect("override")
            .contains("Wrong workspace")
    );
}

#[test]
fn unresolved_scroll_into_view_is_unverified_without_a_non_finite_answer() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        &runtime_target_script("queueMicrotask(() => target.scrollIntoView({behavior:'smooth'}));"),
    );
    let out = directory.path().join("scroll.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let verdict = &response["execution"]["verification"];
    assert_eq!(verdict["status"], "unverified", "{response}");
    assert_eq!(verdict["reason"], "layout-read-unknown");
    assert!(
        verdict["detail"]
            .as_str()
            .expect("reason")
            .contains("scrollIntoView")
    );
    assert!(
        fs::read_to_string(out)
            .expect("model")
            .contains("data-dui-layout-read")
    );
}

#[test]
fn document_screen_empty_shell_client_mount_is_accepted() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_document_app_fixture(
        directory.path(),
        r#"<!doctype html><html lang="en"><head><title>App</title></head><body><div id="app"></div><script type="module" src="/src/main.js"></script></body></html>"#,
        r#"<!doctype html><html lang="en"><head><title>App</title><script type="module" src="/assets/index.js"></script></head><body><div id="app"></div></body></html>"#,
        r#"
const host = document.getElementById('app');
const shell = document.createElement('div');
shell.id = 'mounted-app';
const heading = document.createElement('h1');
heading.textContent = 'Mounted document app';
shell.appendChild(heading);
host.appendChild(shell);
"#,
        &[],
    );
    let out = directory.path().join("doc-empty-mount.json");
    let (response, stderr) =
        run_document_app_expand(directory.path(), "index.html#document", &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "mounted-app").as_deref(),
        Some("Mounted document app"),
        "{expanded}"
    );
}

#[test]
fn document_screen_replaced_placeholder_mount_is_accepted() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_document_app_fixture(
        directory.path(),
        r#"<!doctype html><html lang="en"><head><title>App</title></head><body><div id="app"><div class="loading">Booting</div></div><script type="module" src="/src/main.js"></script></body></html>"#,
        r#"<!doctype html><html lang="en"><head><title>App</title><script type="module" src="/assets/index.js"></script></head><body><div id="app"><div class="loading">Booting</div></div></body></html>"#,
        r#"
const host = document.getElementById('app');
const main = document.createElement('main');
main.id = 'replaced-app';
main.textContent = 'Replaced placeholder content';
host.replaceChildren(main);
"#,
        &[],
    );
    let out = directory.path().join("doc-replaced-mount.json");
    let report_path = directory.path().join("doc-replaced-report.json");
    let (response, stderr) = run_document_app_expand(
        directory.path(),
        "index.html#document",
        &out,
        &[
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "replaced-app").as_deref(),
        Some("Replaced placeholder content"),
        "{expanded}"
    );
    assert!(!expanded.contains("Booting"), "{expanded}");
    let report = report_json(&report_path);
    assert_eq!(report["mount"]["initialShellMarkupReplaced"], true);
    assert_eq!(
        report["mount"]["addedElements"][0]["parentInitialMarkupReplaced"],
        true
    );
}

#[test]
fn document_screen_prerendered_hydrated_shell_with_boot_data_is_accepted() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_document_app_fixture(
        directory.path(),
        r#"<!doctype html><html lang="en"><head><title>App</title></head><body><div id="app"></div><script type="module" src="/src/main.js"></script></body></html>"#,
        r#"<!doctype html><html lang="en"><head><title>App</title><script type="module" src="/assets/index.js"></script></head><body><div id="app"><header>Prerendered</header><main><p id="hydrated-text">Initial</p></main><script type="application/json" id="prerender-data">{"ready":true}</script></div></body></html>"#,
        r#"
const target = document.getElementById('hydrated-text');
if (target && target.firstChild) {
  target.firstChild.data = 'Hydrated in place';
}
"#,
        &[],
    );
    let out = directory.path().join("doc-hydrated.json");
    let (response, stderr) =
        run_document_app_expand(directory.path(), "index.html#document", &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(&expanded, "index.html#document", "hydrated-text").as_deref(),
        Some("Hydrated in place"),
        "{expanded}"
    );
}

#[test]
fn document_screen_mismatched_shell_document_rejects_with_execution_proof_missing() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_document_app_fixture(
        directory.path(),
        r#"<!doctype html><html lang="en"><head><title>Home</title></head><body><a href="./about.html">About</a><div id="app"></div><script type="module" src="/src/main.js"></script></body></html>"#,
        r#"<!doctype html><html lang="en"><head><title>Home</title><script type="module" src="/assets/index.js"></script></head><body><div id="app"></div></body></html>"#,
        r#"
const host = document.getElementById('app');
const div = document.createElement('div');
div.textContent = 'Home shell content';
host.appendChild(div);
"#,
        &[(
            "about.html",
            r#"<!doctype html><html lang="en"><head><title>About</title></head><body><div id="app"></div><script type="module" src="/src/main.js"></script></body></html>"#,
        )],
    );
    let out = directory.path().join("doc-mismatch.json");
    let (response, stderr) =
        run_document_app_expand(directory.path(), "about.html#document", &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("execution-proof-missing")),
        "{response}"
    );
}

#[test]
fn document_screen_login_gate_redirect_rejects_with_execution_proof_missing() {
    for (name, script) in [
        (
            "history-redirect",
            r#"
window.history.replaceState(null, '', '/login');
const host = document.getElementById('app');
const form = document.createElement('form');
form.textContent = 'Sign in';
host.appendChild(form);
"#,
        ),
        (
            "hash-redirect",
            r#"
window.location.hash = '#/login';
const host = document.getElementById('app');
const form = document.createElement('form');
form.textContent = 'Sign in';
host.appendChild(form);
"#,
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_document_app_fixture(
            directory.path(),
            r#"<!doctype html><html lang="en"><head><title>App</title></head><body><div id="app"></div><script type="module" src="/src/main.js"></script></body></html>"#,
            r#"<!doctype html><html lang="en"><head><title>App</title><script type="module" src="/assets/index.js"></script></head><body><div id="app"></div></body></html>"#,
            script,
            &[],
        );
        let out = directory.path().join(format!("doc-{name}.json"));
        let (response, stderr) =
            run_document_app_expand(directory.path(), "index.html#document", &out, &[]);
        assert_eq!(response["status"], "ok", "{name}: {stderr} {response}");
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{name}: {response}"
        );
        assert!(
            response["execution"]["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("execution-proof-missing")),
            "{name}: {response}"
        );
    }
}

#[test]
fn non_document_screen_login_gate_placeholder_replacement_rejects_with_execution_proof_missing() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.getElementById('root');
const gate = document.createElement('div');
gate.className = 'auth-gate';
const form = document.createElement('form');
form.textContent = 'Sign in required';
gate.appendChild(form);
root.replaceChildren(gate);
"#,
    );
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><div class="loader">Loading</div></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("shell with loader placeholder");
    let out = directory.path().join("login-gate-replacement.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("execution-proof-missing")),
        "{response}"
    );
}

fn write_route_inventory_shell_fixture(
    root: &Path,
    angular_json: &str,
    shell_rel: Option<&str>,
    module_js: &str,
    routes_and_components: &[(&str, &str, &str)],
    base_href: &str,
) -> PathBuf {
    let project = root.join("project");
    fs::create_dir_all(project.join("src/app")).expect("src/app");
    fs::write(project.join("angular.json"), angular_json).expect("angular.json");
    if let Some(shell_rel) = shell_rel {
        let shell_path = project.join(shell_rel);
        let shell_dir = shell_path.parent().expect("shell parent");
        fs::create_dir_all(shell_dir).expect("shell dir");
        fs::write(shell_dir.join("setup.js"), "export const ready = true;\n").expect("setup.js");
        fs::write(shell_dir.join("main.js"), module_js).expect("main.js");
        fs::write(
            &shell_path,
            format!(
                r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><base href="{base_href}"><title>Shell Fixture</title></head><body><app-root><div class="loading">Loading...</div></app-root><script type="module" src="setup.js"></script><script type="module" src="main.js"></script></body></html>"#
            ),
        )
        .expect("shell html");
    }
    let mut files = Vec::new();
    let mut screens = Vec::new();
    let mut components = Vec::new();
    for (route, file_rel, export_name) in routes_and_components {
        let file_path = project.join(file_rel);
        fs::create_dir_all(file_path.parent().expect("component dir")).expect("comp dir");
        fs::write(&file_path, format!("export class {export_name} {{}}\n"))
            .expect("component file");
        let loc =
            serde_json::json!({"file": file_rel, "line": 1, "column": 1, "start": 0, "end": 0});
        let comp_id = format!("{file_rel}#{export_name}");
        files.push(serde_json::json!({
            "path": file_rel,
            "language": "typescript",
            "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
            "imports": []
        }));
        let is_template = route.contains(':') || route.contains('[');
        let mut screen = serde_json::json!({
            "id": format!("route:{route}"),
            "name": export_name,
            "component": comp_id,
            "origin": "syntax",
            "location": loc,
        });
        if is_template {
            screen["routeTemplate"] = serde_json::json!(route);
        } else {
            screen["route"] = serde_json::json!(route);
        }
        screens.push(screen);
        components.push(serde_json::json!({
            "id": comp_id,
            "name": export_name,
            "location": loc,
            "slots": [],
            "root": {
                "kind": "placeholder",
                "id": format!("{comp_id}@0"),
                "reason": "route inventory evidence",
                "subject": "unexpanded component",
                "location": loc
            }
        }));
    }
    let mut seen_files = std::collections::BTreeSet::new();
    files.retain(|file| {
        seen_files.insert(file["path"].as_str().expect("fixture file path").to_owned())
    });
    let mut seen_components = std::collections::BTreeSet::new();
    components.retain(|component| {
        seen_components.insert(
            component["id"]
                .as_str()
                .expect("fixture component id")
                .to_owned(),
        )
    });
    let model_dir = root.join("model");
    fs::create_dir_all(&model_dir).expect("model dir");
    let model = serde_json::json!({
        "schemaVersion": 1,
        "extractor": {"name": "dui-route-inventory-angular", "version": "1"},
        "files": files,
        "screens": screens,
        "components": components,
        "diagnostics": []
    });
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec_pretty(&model).expect("model json"),
    )
    .expect("source-model.json");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("snapshot.json");
    project
}

fn run_expand_screen(
    model_path: &Path,
    screen: &str,
    out: &Path,
    extra: &[&str],
) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(model_path)
        .arg("--screen")
        .arg(screen)
        .arg("--width")
        .arg("1440")
        .arg("--height")
        .arg("920")
        .arg("--out")
        .arg(out)
        .args(extra);
    let output = command.output().expect("dui expand runs");
    (
        serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
            serde_json::json!({
                "status": "not-json",
                "stderr": String::from_utf8_lossy(&output.stderr)
            })
        }),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn run_expand_component(
    model_path: &Path,
    component: &str,
    out: &Path,
    extra: &[&str],
) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(model_path)
        .arg("--component")
        .arg(component)
        .arg("--width")
        .arg("1440")
        .arg("--height")
        .arg("920")
        .arg("--out")
        .arg(out)
        .args(extra);
    let output = command.output().expect("dui expand runs");
    (
        serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
            serde_json::json!({
                "status": "not-json",
                "stderr": String::from_utf8_lossy(&output.stderr)
            })
        }),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn shell_discovery_locates_nested_declared_output_path_and_builder_schema_subdir() {
    let directory = tempfile::tempdir().expect("tempdir");
    let angular_json = r#"{
  "version": 1,
  "projects": {
    "nested-client": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "builder": "@example/builder:app",
          "options": {
            "outputPath": "dist/nested-client",
            "index": "src/index.html"
          }
        }
      }
    }
  }
}"#;
    let module_js = r#"
window.addEventListener('hashchange', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const outlet = document.createElement('router-outlet');
const view = document.createElement('section');
view.id = 'tables-view';
const route = window.location.hash.replace(/^#/, '') || window.location.pathname;
view.textContent = `rendered:${route}`;
host.appendChild(outlet);
host.appendChild(view);
"#;
    let project = write_route_inventory_shell_fixture(
        directory.path(),
        angular_json,
        Some("dist/nested-client/web-out/index.html"),
        module_js,
        &[(
            "/components/tables",
            "src/app/tables.component.ts",
            "TablesComponent",
        )],
        "./",
    );
    // Provide the declared builder's own schema (no hardcoded "browser" directory name).
    let builder_dir = project.join("node_modules/@example/builder");
    fs::create_dir_all(&builder_dir).expect("builder dir");
    fs::write(
        builder_dir.join("package.json"),
        r#"{"name":"@example/builder","builders":"builders.json"}"#,
    )
    .expect("builder package.json");
    fs::write(
        builder_dir.join("builders.json"),
        r#"{"builders":{"app":{"schema":"./schema.json"}}}"#,
    )
    .expect("builders.json");
    fs::write(
        builder_dir.join("schema.json"),
        r#"{"properties":{"outputPath":{"oneOf":[{"type":"object","properties":{"base":{"type":"string"},"browser":{"type":"string","default":"web-out"}}},{"type":"string"}]}}}"#,
    )
    .expect("schema.json");

    let out = directory.path().join("nested-out.json");
    let report_path = directory.path().join("nested-report.json");
    let (response, stderr) = run_expand_component(
        &directory.path().join("model/source-model.json"),
        "src/app/tables.component.ts#TablesComponent",
        &out,
        &[
            "--execute",
            "--execute-root",
            project.join("dist").to_str().expect("dist path"),
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(
            &expanded,
            "src/app/tables.component.ts#TablesComponent",
            "tables-view"
        )
        .as_deref(),
        Some("rendered:/components/tables"),
        "{expanded}"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(
        report["shellDiscovery"]["selected"]["html"],
        "dist/nested-client/web-out/index.html"
    );
    assert_eq!(
        report["routeProvenance"]["expectedRoute"],
        "/components/tables"
    );
    assert_eq!(
        report["routeProvenance"]["settledRoute"],
        "/components/tables"
    );
    assert_eq!(report["routeProvenance"]["routingMode"], "hash");
    assert_eq!(report["routing"]["hashchangeListeners"], 1);
}

#[test]
fn shared_screen_component_executes_once_per_route_and_component_only_fails_closed() {
    let directory = tempfile::tempdir().expect("tempdir");
    let angular_json = r#"{
  "version": 1,
  "projects": {
    "app": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "options": {
            "outputPath": { "base": "dist/app", "browser": "client" },
            "index": "src/index.html"
          }
        }
      }
    }
  }
}"#;
    let shared_js = r#"
window.addEventListener('popstate', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const outlet = document.createElement('router-outlet');
const view = document.createElement('section');
view.id = 'shared-route-view';
view.textContent = `route:${window.location.pathname}`;
host.appendChild(outlet);
host.appendChild(view);
"#;
    write_route_inventory_shell_fixture(
        directory.path(),
        angular_json,
        Some("dist/app/client/index.html"),
        shared_js,
        &[
            ("/alpha", "src/app/shared.component.ts", "SharedComponent"),
            ("/beta", "src/app/shared.component.ts", "SharedComponent"),
        ],
        "/",
    );
    let model_path = directory.path().join("model/source-model.json");
    let component = "src/app/shared.component.ts#SharedComponent";

    for route in ["/alpha", "/beta"] {
        let out = directory
            .path()
            .join(format!("shared-{}.json", route.trim_start_matches('/')));
        let report_path = directory.path().join(format!(
            "shared-{}.execution.json",
            route.trim_start_matches('/')
        ));
        let (response, stderr) = run_expand_component(
            &model_path,
            component,
            &out,
            &[
                "--execute",
                "--execute-route",
                route,
                "--execution-report",
                report_path.to_str().expect("report path"),
            ],
        );
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        assert_eq!(response["execution"]["status"], "executed", "{response}");
        let expanded = fs::read_to_string(&out).expect("expanded json");
        let expected_text = format!("route:{route}");
        assert_eq!(
            expanded_text_by_id(&expanded, component, "shared-route-view").as_deref(),
            Some(expected_text.as_str()),
            "{expanded}"
        );
        let report: Value =
            serde_json::from_slice(&fs::read(&report_path).expect("execution report"))
                .expect("report json");
        assert_eq!(report["routeProvenance"]["expectedRoute"], route);
        assert_eq!(report["routeProvenance"]["settledRoute"], route);
    }

    let screen_out = directory.path().join("shared-screen-beta.json");
    let (screen_response, screen_stderr) =
        run_expand_screen(&model_path, "route:/beta", &screen_out, &["--execute"]);
    assert_eq!(
        screen_response["status"], "ok",
        "{screen_stderr} {screen_response}"
    );
    assert_eq!(
        screen_response["execution"]["status"], "executed",
        "{screen_response}"
    );
    let screen_expanded = fs::read_to_string(&screen_out).expect("screen expanded json");
    assert_eq!(
        expanded_text_by_id(&screen_expanded, component, "shared-route-view").as_deref(),
        Some("route:/beta"),
        "{screen_expanded}"
    );

    let closed_out = directory.path().join("shared-component-only.json");
    let (closed_response, closed_stderr) =
        run_expand_component(&model_path, component, &closed_out, &["--execute"]);
    assert_eq!(
        closed_response["status"], "ok",
        "{closed_stderr} {closed_response}"
    );
    assert_eq!(
        closed_response["execution"]["status"], "execution-failed",
        "{closed_response}"
    );
    let reason = closed_response["execution"]["reason"]
        .as_str()
        .unwrap_or_default();
    assert!(
        reason.contains("execution-input-missing")
            && reason.contains("screen of 2 routes")
            && reason.contains("/alpha")
            && reason.contains("/beta"),
        "component-only execution must fail closed with both routes: {reason}"
    );
}

#[test]
fn observed_routing_mode_distinguishes_hash_path_and_unresolved_builds() {
    let angular_json = r#"{
  "version": 1,
  "projects": {
    "app": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "options": {
            "outputPath": { "base": "dist/app", "browser": "client" },
            "index": "src/index.html"
          }
        }
      }
    }
  }
}"#;

    // 1. Path-routed build: registers popstate, resolves relative scripts via <base href="/">.
    let path_dir = tempfile::tempdir().expect("path tempdir");
    let path_js = r#"
window.addEventListener('popstate', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const view = document.createElement('main');
view.id = 'route-view';
view.textContent = `path:${window.location.pathname}`;
host.appendChild(view);
"#;
    write_route_inventory_shell_fixture(
        path_dir.path(),
        angular_json,
        Some("dist/app/client/index.html"),
        path_js,
        &[(
            "/section/page",
            "src/app/page.component.ts",
            "PageComponent",
        )],
        "/",
    );
    let path_out = path_dir.path().join("path-out.json");
    let path_report = path_dir.path().join("path-report.json");
    let (path_res, path_err) = run_expand_component(
        &path_dir.path().join("model/source-model.json"),
        "src/app/page.component.ts#PageComponent",
        &path_out,
        &[
            "--execute",
            "--execution-report",
            path_report.to_str().expect("path report"),
        ],
    );
    assert_eq!(path_res["status"], "ok", "{path_err} {path_res}");
    assert_eq!(path_res["execution"]["status"], "executed", "{path_res}");
    let path_expanded = fs::read_to_string(&path_out).expect("path expanded");
    assert_eq!(
        expanded_text_by_id(
            &path_expanded,
            "src/app/page.component.ts#PageComponent",
            "route-view"
        )
        .as_deref(),
        Some("path:/section/page")
    );
    let path_rep: Value =
        serde_json::from_slice(&fs::read(&path_report).expect("path report")).expect("report");
    assert_eq!(path_rep["routeProvenance"]["routingMode"], "path");
    assert_eq!(path_rep["routing"]["observedMode"], "path");
    assert_eq!(path_rep["routing"]["popstateListeners"], 1);
    assert_eq!(path_rep["routing"]["hashchangeListeners"], 0);

    // 2. Hash-routed build: registers hashchange, relative <base href="./">.
    let hash_dir = tempfile::tempdir().expect("hash tempdir");
    let hash_js = r#"
window.addEventListener('hashchange', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const view = document.createElement('main');
view.id = 'route-view';
view.textContent = `hash:${window.location.hash}`;
host.appendChild(view);
"#;
    write_route_inventory_shell_fixture(
        hash_dir.path(),
        angular_json,
        Some("dist/app/client/index.html"),
        hash_js,
        &[(
            "/section/page",
            "src/app/page.component.ts",
            "PageComponent",
        )],
        "./",
    );
    let hash_out = hash_dir.path().join("hash-out.json");
    let hash_report = hash_dir.path().join("hash-report.json");
    let (hash_res, hash_err) = run_expand_component(
        &hash_dir.path().join("model/source-model.json"),
        "src/app/page.component.ts#PageComponent",
        &hash_out,
        &[
            "--execute",
            "--execution-report",
            hash_report.to_str().expect("hash report"),
        ],
    );
    assert_eq!(hash_res["status"], "ok", "{hash_err} {hash_res}");
    assert_eq!(hash_res["execution"]["status"], "executed", "{hash_res}");
    let hash_expanded = fs::read_to_string(&hash_out).expect("hash expanded");
    assert_eq!(
        expanded_text_by_id(
            &hash_expanded,
            "src/app/page.component.ts#PageComponent",
            "route-view"
        )
        .as_deref(),
        Some("hash:#/section/page")
    );
    let hash_rep: Value =
        serde_json::from_slice(&fs::read(&hash_report).expect("hash report")).expect("report");
    assert_eq!(hash_rep["routeProvenance"]["routingMode"], "hash");
    assert_eq!(hash_rep["routing"]["observedMode"], "hash");
    assert_eq!(hash_rep["routing"]["hashchangeListeners"], 1);

    // 3. Unresolved routing mode: registers neither hashchange nor popstate on a relative-base
    // multi-segment route -> never guesses `#/`, reports routing mode as unresolved.
    let unresolved_dir = tempfile::tempdir().expect("unresolved tempdir");
    let unresolved_js = r#"
const host = document.querySelector('app-root');
host.replaceChildren();
const view = document.createElement('main');
view.textContent = 'no router evidence';
host.appendChild(view);
"#;
    write_route_inventory_shell_fixture(
        unresolved_dir.path(),
        angular_json,
        Some("dist/app/client/index.html"),
        unresolved_js,
        &[(
            "/section/page",
            "src/app/page.component.ts",
            "PageComponent",
        )],
        "./",
    );
    let unresolved_out = unresolved_dir.path().join("unresolved-out.json");
    let (unresolved_res, unresolved_err) = run_expand_component(
        &unresolved_dir.path().join("model/source-model.json"),
        "src/app/page.component.ts#PageComponent",
        &unresolved_out,
        &["--execute"],
    );
    assert_eq!(
        unresolved_res["status"], "ok",
        "{unresolved_err} {unresolved_res}"
    );
    assert_eq!(
        unresolved_res["execution"]["status"], "execution-failed",
        "must not guess hash routing without DOM evidence: {unresolved_res}"
    );
    assert!(
        unresolved_res["execution"]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("execution-routing-unresolved")),
        "expected explicit unresolved routing mode reason, got: {}",
        unresolved_res["execution"]["reason"]
    );
}

#[test]
fn shell_discovery_reports_explicit_reason_when_declared_shell_is_missing() {
    let directory = tempfile::tempdir().expect("tempdir");
    let angular_json = r#"{
  "version": 1,
  "projects": {
    "missing-app": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "options": {
            "outputPath": {
              "base": "dist/missing-app",
              "browser": "client-out"
            },
            "index": "src/index.html"
          }
        }
      }
    }
  }
}"#;
    let project = write_route_inventory_shell_fixture(
        directory.path(),
        angular_json,
        None,
        "",
        &[(
            "/overview",
            "src/app/overview.component.ts",
            "OverviewComponent",
        )],
        "/",
    );
    // Place an unrelated stray HTML file inside dist/ to prove dui does NOT walk and guess.
    fs::create_dir_all(project.join("dist/stray-other")).expect("stray dir");
    fs::write(
        project.join("dist/stray-other/index.html"),
        "<!doctype html><html><body><div id='stray'>wrong</div></body></html>",
    )
    .expect("stray html");

    let out = directory.path().join("missing-out.json");
    let (response, stderr) = run_expand_component(
        &directory.path().join("model/source-model.json"),
        "src/app/overview.component.ts#OverviewComponent",
        &out,
        &[
            "--execute",
            "--execute-root",
            project.join("dist").to_str().expect("dist path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("execution-input-missing")
            && reason.contains("dist/missing-app/client-out/index.html"),
        "expected explicit missing declared shell reason, got: {reason}"
    );
}

#[test]
fn shell_discovery_selects_deterministically_from_multiple_declared_shells_and_reports_choice() {
    let directory = tempfile::tempdir().expect("tempdir");
    let angular_json = r#"{
  "version": 1,
  "defaultProject": "beta-app",
  "projects": {
    "alpha-app": {
      "projectType": "application",
      "root": "projects/alpha",
      "architect": {
        "build": {
          "options": {
            "outputPath": {
              "base": "dist/alpha-app",
              "browser": "out"
            },
            "index": "src/index.html"
          }
        }
      }
    },
    "beta-app": {
      "projectType": "application",
      "root": "projects/beta",
      "architect": {
        "build": {
          "options": {
            "outputPath": {
              "base": "dist/beta-app",
              "browser": "out"
            },
            "index": "src/index.html"
          }
        }
      }
    }
  }
}"#;
    let beta_js = r#"
window.addEventListener('popstate', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const view = document.createElement('section');
view.id = 'selected-shell';
view.textContent = 'from-beta-default';
host.appendChild(view);
"#;
    let project = write_route_inventory_shell_fixture(
        directory.path(),
        angular_json,
        Some("dist/beta-app/out/index.html"),
        beta_js,
        &[("/home", "src/app/home.component.ts", "HomeComponent")],
        "/",
    );
    // Also populate alpha-app's declared shell so both shells exist.
    fs::create_dir_all(project.join("dist/alpha-app/out")).expect("alpha dir");
    fs::write(
        project.join("dist/alpha-app/out/main.js"),
        r#"window.addEventListener('popstate', () => {}); const host = document.querySelector('app-root'); host.replaceChildren(); const v = document.createElement('section'); v.id = 'selected-shell'; v.textContent = 'from-alpha'; host.appendChild(v);"#,
    )
    .expect("alpha js");
    fs::write(
        project.join("dist/alpha-app/out/index.html"),
        r#"<!doctype html><html><head><base href="/"></head><body><app-root>Loading...</app-root><script type="module" src="main.js"></script></body></html>"#,
    )
    .expect("alpha html");

    let out = directory.path().join("multi-out.json");
    let report_path = directory.path().join("multi-report.json");
    let (response, stderr) = run_expand_component(
        &directory.path().join("model/source-model.json"),
        "src/app/home.component.ts#HomeComponent",
        &out,
        &[
            "--execute",
            "--execute-root",
            project.join("dist").to_str().expect("dist path"),
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(
            &expanded,
            "src/app/home.component.ts#HomeComponent",
            "selected-shell"
        )
        .as_deref(),
        Some("from-beta-default"),
        "{expanded}"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["shellDiscovery"]["declaredCount"], 2);
    assert_eq!(report["shellDiscovery"]["reason"], "default-project");
    assert_eq!(report["shellDiscovery"]["selected"]["project"], "beta-app");
    assert_eq!(
        report["shellDiscovery"]["selected"]["html"],
        "dist/beta-app/out/index.html"
    );
    let expanded_val: Value = serde_json::from_str(&expanded).expect("expanded value");
    assert!(
        expanded_val["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|diag| diag["code"] == "browserless-shell-selection"),
        "expected browserless-shell-selection diagnostic: {expanded_val}"
    );
}

#[test]
fn redirected_session_requires_one_observed_declared_mock_and_proves_replay() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    let script = r#"
const demo = localStorage.getItem('ui-mode') === 'sample';
if (!demo) history.replaceState({}, '', '/start');
const host = document.querySelector('app-root');
const view = document.createElement('section');
view.textContent = demo ? 'Review detail' : 'Welcome';
host.replaceChildren(document.createElement('router-outlet'), view);
view.getBoundingClientRect();
"#;
    write_route_inventory_shell_fixture(
        root,
        r#"{"version":1,"projects":{"app":{"projectType":"application","root":"","architect":{"build":{"options":{"outputPath":{"base":"dist/app","browser":"client"},"index":"src/index.html"}}}}}}"#,
        Some("dist/app/client/index.html"),
        script,
        &[("/detail", "src/app/detail.component.ts", "DetailComponent")],
        "./",
    );
    let inputs = root.join("inputs.json");
    let report = root.join("report.json");
    let out = root.join("out.json");
    let fixture = serde_json::json!({
        "execution":{"storage":{"ui-mode":"sample"}},
        "provenance":{"execution":{"storage":{"ui-mode":"mock: offline demo"}}}
    });
    let run = |states: Value, state: &str| {
        let mut inputs_json = serde_json::json!({"defaultState":"default","states":states});
        inputs_json["states"]["default"] = serde_json::json!({});
        fs::write(&inputs, inputs_json.to_string()).expect("inputs");
        let (summary, err) = run_expand_component(
            &root.join("model/source-model.json"),
            "src/app/detail.component.ts#DetailComponent",
            &out,
            &[
                "--execute",
                "--state",
                state,
                "--inputs",
                inputs.to_str().expect("inputs"),
                "--execution-report",
                report.to_str().expect("report"),
            ],
        );
        assert_eq!(summary["status"], "ok", "{summary} {err}");
        summary["execution"].clone()
    };
    let accepted = serde_json::json!({"mock:demo":fixture});
    let execution = run(accepted.clone(), "default");
    assert_eq!(execution["status"], "executed", "{execution}");
    let details: Value = serde_json::from_slice(&fs::read(&report).expect("report")).expect("json");
    assert_eq!(details["authenticatedSession"]["source"], "declared");
    assert_eq!(details["authenticatedSession"]["redirectRecovery"], true);
    assert_eq!(
        details["metrics"]["authenticatedSession"],
        details["authenticatedSession"]
    );
    assert_eq!(
        details["authenticatedSession"]["mockValues"]
            .as_array()
            .expect("mock")
            .len(),
        1
    );
    assert!(
        fs::read_to_string(&out)
            .expect("expanded")
            .contains("Review detail")
    );
    let mut other = accepted.clone();
    other["other"] = serde_json::json!({});
    assert_eq!(run(other, "other")["status"], "execution-failed");
    let generated = serde_json::json!({"mock:authenticated-session":{
        "generated":true,
        "execution":fixture["execution"],
        "provenance":fixture["provenance"]
    }});
    assert_eq!(run(generated, "default")["status"], "executed");
    let generated_details: Value =
        serde_json::from_slice(&fs::read(&report).expect("report")).expect("json");
    assert_eq!(
        generated_details["authenticatedSession"]["source"],
        "derived"
    );
    for states in [
        serde_json::json!({}),
        serde_json::json!({"mock:a":fixture,"mock:b":fixture}),
        serde_json::json!({"ordinary":fixture}),
        serde_json::json!({"mock:demo":{"execution":{"sessionStorage":{"ui-mode":"sample"}},"provenance":{"execution":{"sessionStorage":{"ui-mode":"mock: other area"}}}}}),
        serde_json::json!({"mock:demo":{"execution":{"storage":{"ui-mode":"sample"},"cookies":{"other":"x"}},"provenance":fixture["provenance"]}}),
        serde_json::json!({"mock:demo":{"execution":fixture["execution"]}}),
        serde_json::json!({"mock:demo":{"execution":{"storage":{"ui-mode":"sample","other":"unused"}},"provenance":{"execution":{"storage":{"ui-mode":"mock: demo","other":"mock: test"}}}}}),
    ] {
        let failure = run(states, "default");
        assert_eq!(failure["status"], "execution-failed", "{failure}");
        assert!(
            failure["reason"]
                .as_str()
                .is_some_and(|s| s.starts_with("execution-route-mismatch")),
            "{failure}"
        );
    }
    fs::write(
        root.join("project/dist/app/client/main.js"),
        script.replace(
            "const host =",
            "if (demo) history.replaceState({}, '', '/detail?other'); const host =",
        ),
    )
    .expect("changed query");
    assert_eq!(
        run(accepted.clone(), "default")["status"],
        "execution-failed"
    );
    fs::write(
        root.join("project/dist/app/client/main.js"),
        script.replace("if (!demo)", "if (true)"),
    )
    .expect("still redirected");
    assert_eq!(run(accepted, "default")["status"], "execution-failed");
}

fn write_redirect_route_fixture(root: &Path, script: &str) -> PathBuf {
    write_route_inventory_shell_fixture(
        root,
        r#"{"version":1,"projects":{"app":{"projectType":"application","root":"","architect":{"build":{"options":{"outputPath":{"base":"dist/app","browser":"client"},"index":"src/index.html"}}}}}}"#,
        Some("dist/app/client/index.html"),
        script,
        &[(
            "/protected",
            "src/app/protected.component.ts",
            "ProtectedComponent",
        )],
        "./",
    )
}

fn run_redirect_route_expand(root: &Path, out: &Path, report: &Path) -> (Value, String) {
    run_expand_component(
        &root.join("model/source-model.json"),
        "src/app/protected.component.ts#ProtectedComponent",
        out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report path"),
        ],
    )
}

#[test]
fn redirected_hash_route_recovers_with_runtime_observed_storage_seed() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('hashchange', () => {});
function currentRoute() {
  return window.location.hash.startsWith('#/') ? window.location.hash.slice(1) : '/';
}
const session = localStorage.getItem('runtime-session-key');
const density = localStorage.getItem('display-density');
const locale = localStorage.getItem('interface-locale');
if (!session && currentRoute() !== '/login') {
  history.replaceState({}, '', '#/login');
}
const route = currentRoute();
const host = document.querySelector('app-root');
const view = document.createElement('main');
if (route === '/login') {
  view.textContent = 'Sign in';
} else if (route === '/protected' && session) {
  view.id = 'protected-view';
  view.textContent = `Protected ${density ?? 'density-default'} ${locale ?? 'locale-default'}`;
} else {
  view.textContent = 'Other route';
}
host.replaceChildren(view);
"#;
    write_redirect_route_fixture(directory.path(), script);
    let out = directory.path().join("observed-redirect.json");
    let report_path = directory.path().join("observed-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert!(
        report["settledUrl"]
            .as_str()
            .is_some_and(|url| url.ends_with("/#/protected")),
        "{report}"
    );
    let session = &report["authenticatedSession"];
    assert_eq!(session["redirectRecovery"], true, "{session}");
    assert_eq!(session["source"], "runtime-observed", "{session}");
    assert_eq!(session["runtimeSeedingRounds"], 0, "{session}");
    assert_eq!(
        session["keys"]["storage"],
        serde_json::json!(["display-density", "interface-locale", "runtime-session-key"]),
        "{session}"
    );
    assert_eq!(
        session["keySources"]["storage.runtime-session-key"], "runtime-observed",
        "{session}"
    );
    assert!(
        session["provenance"]["storage"]["runtime-session-key"]
            .as_str()
            .is_some_and(
                |text| text.starts_with("mock:") && text.contains("runtime-observed key read")
            ),
        "{session}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(
        expanded.contains("Protected mock value for display-density"),
        "{expanded}"
    );
    assert!(!expanded.contains("Sign in"), "{expanded}");
}

#[test]
fn redirected_route_recovers_with_derived_storage_seed() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('popstate', () => {});
let session = null;
try { session = JSON.parse(localStorage.getItem('session') ?? 'null'); } catch { session = null; }
if (!session?.user?.id) {
  history.replaceState({}, '', '/login');
}
const host = document.querySelector('app-root');
const view = document.createElement('main');
if (window.location.pathname === '/login') {
  view.textContent = 'Sign in';
} else if (window.location.pathname === '/protected' && session?.user?.id) {
  view.id = 'protected-view';
  view.textContent = `Protected ${session.user.id}`;
} else {
  view.textContent = 'Other route';
}
host.replaceChildren(view);
"#;
    write_redirect_route_fixture(directory.path(), script);
    patch_session_model(
        directory.path(),
        serde_json::json!([compiler_session_read(
            serde_json::json!("session"),
            session_shape()
        )]),
        serde_json::json!([]),
    );
    let out = directory.path().join("derived-redirect.json");
    let report_path = directory.path().join("derived-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let session = &report["authenticatedSession"];
    assert_eq!(session["redirectRecovery"], true, "{session}");
    assert_eq!(session["source"], "derived", "{session}");
    assert_eq!(session["runtimeSeedingRounds"], 0, "{session}");
    assert_eq!(
        session["runtimeObservedKeys"],
        serde_json::json!([]),
        "{session}"
    );
    assert_eq!(
        session["keySources"]["storage.session"], "derived",
        "{session}"
    );
    assert!(
        session["provenance"]["storage"]["session"]
            .as_str()
            .is_some_and(|text| text.starts_with("mock: checker consumer object type")),
        "{session}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("Protected mock value 0"), "{expanded}");
    assert!(!expanded.contains("Sign in"), "{expanded}");
}

fn writer_shape_value() -> Value {
    serde_json::json!({"kind":"object","fields":[
        {"name":"id","shape":{"kind":"string"}},
        {"name":"name","shape":{"kind":"string"}},
        {"name":"nick","optional":true,"shape":{"kind":"union","members":[
            {"kind":"string"},
            {"kind":"unknown","text":"undefined"}
        ]}}
    ]})
}

fn compiler_session_write(key: &str, shape: Value) -> Value {
    serde_json::json!({
        "id":"src/writer.ts#session-write.30",
        "mechanism":"localStorage",
        "key":key,
        "valueShape":shape,
        "origin":"compiler",
        "location":{"file":"src/writer.ts","line":4,"column":3,"start":30,"end":70},
    })
}

fn patch_session_writes(root: &Path, session_writes: Value) {
    let path = root.join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&path).expect("model bytes")).expect("model");
    model["sessionWrites"] = session_writes;
    fs::write(&path, serde_json::to_vec(&model).expect("model json")).expect("write model");
}

fn guarded_session_script(extra_check: &str) -> String {
    format!(
        r#"
window.addEventListener('popstate', () => {{}});
let session = null;
try {{ session = JSON.parse(localStorage.getItem('session') ?? 'null'); }} catch {{ session = null; }}
function isUser(value) {{
  return typeof value === 'object' && value !== null
    && typeof value.id === 'string'
    && typeof value.name === 'string';
}}
const passes = isUser(session) && ({extra_check});
if (!passes) {{
  history.replaceState({{}}, '', '/login');
}}
const host = document.querySelector('app-root');
const view = document.createElement('main');
if (window.location.pathname === '/login') {{
  view.textContent = 'Sign in';
}} else if (window.location.pathname === '/protected' && passes) {{
  view.id = 'protected-view';
  view.textContent = `Protected ${{session.id}}`;
}} else {{
  view.textContent = 'Other route';
}}
host.replaceChildren(view);
"#
    )
}

fn type_guarded_read(key: Value, shape: Value) -> Value {
    let mut read = compiler_session_read(key, shape);
    read["consumerShapeProof"] = serde_json::json!({
        "kind":"typeGuard",
        "location":{"file":"src/reader.ts","line":8,"column":9,"start":80,"end":96},
    });
    read
}

#[test]
fn redirected_route_recovers_with_writer_shape_seed() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_redirect_route_fixture(directory.path(), &guarded_session_script("true"));
    patch_session_model(
        directory.path(),
        serde_json::json!([compiler_session_read(
            serde_json::json!("session"),
            serde_json::json!({"kind":"string"})
        )]),
        serde_json::json!([]),
    );
    patch_session_writes(
        directory.path(),
        serde_json::json!([compiler_session_write("session", writer_shape_value())]),
    );
    let out = directory.path().join("writer-redirect.json");
    let report_path = directory.path().join("writer-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let session = &report["authenticatedSession"];
    assert_eq!(session["redirectRecovery"], true, "{session}");
    let provenance = session["provenance"]["storage"]["session"]
        .as_str()
        .unwrap_or_default();
    assert!(provenance.starts_with("mock: "), "{session}");
    assert!(provenance.contains("writer"), "{session}");
    assert!(provenance.contains("src/writer.ts:4"), "{session}");
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("Protected mock id"), "{expanded}");
    assert!(!expanded.contains("Sign in"), "{expanded}");
}

#[test]
fn redirected_route_recovers_with_type_guard_reader_seed() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_redirect_route_fixture(directory.path(), &guarded_session_script("true"));
    patch_session_model(
        directory.path(),
        serde_json::json!([type_guarded_read(
            serde_json::json!("session"),
            writer_shape_value()
        )]),
        serde_json::json!([]),
    );
    let out = directory.path().join("guard-redirect.json");
    let report_path = directory.path().join("guard-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let session = &report["authenticatedSession"];
    assert_eq!(session["redirectRecovery"], true, "{session}");
    let provenance = session["provenance"]["storage"]["session"]
        .as_str()
        .unwrap_or_default();
    assert!(provenance.starts_with("mock: "), "{session}");
    assert!(provenance.contains("type guard"), "{session}");
    assert!(provenance.contains("src/reader.ts:8"), "{session}");
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("Protected mock id"), "{expanded}");
    assert!(!expanded.contains("Sign in"), "{expanded}");
}

#[test]
fn unproven_session_key_stays_opaque_and_route_stays_failed() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_redirect_route_fixture(directory.path(), &guarded_session_script("true"));
    patch_session_model(
        directory.path(),
        serde_json::json!([compiler_session_read(
            serde_json::json!("session"),
            serde_json::json!({"kind":"string"})
        )]),
        serde_json::json!([]),
    );
    let out = directory.path().join("opaque-redirect.json");
    let report_path = directory.path().join("opaque-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("execution-route-mismatch"), "{response}");
    // The opaque seed candidate was built and tried; failure is reported with its
    // reason instead of inventing a structured value for the unproven key.
    assert!(
        reason.contains("authenticated-session-unresolved: mock:authenticated-session:"),
        "{response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(!expanded.contains("Protected mock"), "{expanded}");
}

#[test]
fn structured_seed_that_fails_runtime_check_stays_failed() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_redirect_route_fixture(
        directory.path(),
        &guarded_session_script("session.id.startsWith('user-')"),
    );
    patch_session_model(
        directory.path(),
        serde_json::json!([type_guarded_read(
            serde_json::json!("session"),
            writer_shape_value()
        )]),
        serde_json::json!([]),
    );
    patch_session_writes(
        directory.path(),
        serde_json::json!([compiler_session_write("session", writer_shape_value())]),
    );
    let out = directory.path().join("failing-redirect.json");
    let report_path = directory.path().join("failing-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("execution-route-mismatch"), "{response}");
    // The canonical structured seed was applied and the application's own runtime
    // check still rejected it: the route stays failed with its reason, never guessed.
    assert!(
        reason.contains("authenticated-session-unresolved: mock:authenticated-session:"),
        "{response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(!expanded.contains("Protected mock"), "{expanded}");
}

#[test]
fn redirected_route_requiring_non_storage_input_stays_unresolved() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('popstate', () => {});
const session = localStorage.getItem('runtime-session-key');
if (!session || window.runtimeProvidedInput !== 'ready') {
  history.replaceState({}, '', '/login');
}
const host = document.querySelector('app-root');
const view = document.createElement('main');
if (window.location.pathname === '/login') {
  view.textContent = 'Sign in';
} else {
  view.id = 'protected-view';
  view.textContent = 'Protected screen';
}
host.replaceChildren(view);
"#;
    write_redirect_route_fixture(directory.path(), script);
    let out = directory.path().join("non-storage-redirect.json");
    let report_path = directory.path().join("non-storage-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("execution-route-mismatch")
            && reason.contains("authenticated-session-unresolved"),
        "{response}"
    );
}

#[test]
fn redirected_seed_that_reaches_another_route_is_rejected() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('popstate', () => {});
const session = localStorage.getItem('runtime-session-key');
if (!session) {
  history.replaceState({}, '', '/login');
} else {
  history.replaceState({}, '', '/other');
}
const host = document.querySelector('app-root');
const view = document.createElement('main');
view.id = 'protected-view';
view.textContent = `Reached ${window.location.pathname}`;
host.replaceChildren(view);
"#;
    write_redirect_route_fixture(directory.path(), script);
    let out = directory.path().join("other-route-redirect.json");
    let report_path = directory.path().join("other-route-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("execution-route-mismatch")
            && reason.contains("authenticated-session-unresolved")
            && reason.contains("/other"),
        "{response}"
    );
}

#[test]
fn redirected_route_seeds_additional_absent_key_in_bounded_round() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('popstate', () => {});
const session = localStorage.getItem('runtime-session-key');
const host = document.querySelector('app-root');
if (!session) {
  history.replaceState({}, '', '/login');
  const login = document.createElement('main');
  login.textContent = 'Sign in';
  host.replaceChildren(login);
} else {
  const secondary = localStorage.getItem('runtime-secondary-key');
  const view = document.createElement('main');
  if (secondary) {
    view.id = 'protected-view';
    view.textContent = 'Protected screen';
    host.replaceChildren(view);
  } else {
    host.replaceChildren();
    const noise = document.createElement('aside');
    noise.textContent = 'Loading session';
    document.body.appendChild(noise);
  }
}
"#;
    write_redirect_route_fixture(directory.path(), script);
    let out = directory.path().join("rounded-redirect.json");
    let report_path = directory.path().join("rounded-redirect-report.json");
    let (response, stderr) = run_redirect_route_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let session = &report["authenticatedSession"];
    assert_eq!(session["redirectRecovery"], true, "{session}");
    assert_eq!(session["source"], "runtime-observed", "{session}");
    assert_eq!(session["runtimeSeedingRounds"], 1, "{session}");
    assert_eq!(
        session["keys"]["storage"],
        serde_json::json!(["runtime-secondary-key", "runtime-session-key"]),
        "{session}"
    );
    assert_eq!(
        session["runtimeObservedKeys"],
        serde_json::json!([
            "storage.runtime-secondary-key",
            "storage.runtime-session-key"
        ]),
        "{session}"
    );
    assert!(
        fs::read_to_string(&out)
            .expect("expanded")
            .contains("Protected screen")
    );
}

#[test]
fn redirected_existing_storage_value_is_never_replaced() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('popstate', () => {});
const session = localStorage.getItem('runtime-session-key');
if (!session) {
  history.replaceState({}, '', '/login');
}
const host = document.querySelector('app-root');
const view = document.createElement('main');
if (window.location.pathname === '/login') {
  view.textContent = 'Sign in';
} else {
  view.id = 'protected-view';
  view.textContent = 'Protected screen';
}
host.replaceChildren(view);
"#;
    write_redirect_route_fixture(directory.path(), script);
    let inputs_path = directory.path().join("inputs.json");
    let inputs_json = serde_json::json!({
        "defaultState":"default",
        "states":{
            "default":{
                "execution":{"storage":{"runtime-session-key":""}}
            }
        }
    });
    fs::write(&inputs_path, inputs_json.to_string()).expect("inputs");
    let out = directory.path().join("existing-value-redirect.json");
    let report_path = directory.path().join("existing-value-redirect-report.json");
    let (response, stderr) = run_expand_component(
        &directory.path().join("model/source-model.json"),
        "src/app/protected.component.ts#ProtectedComponent",
        &out,
        &[
            "--execute",
            "--inputs",
            inputs_path.to_str().expect("inputs path"),
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.starts_with("execution-route-mismatch")),
        "{response}"
    );
}

#[test]
fn redirected_ambiguous_fixtures_block_seed_recovery() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
window.addEventListener('popstate', () => {});
const session = localStorage.getItem('runtime-session-key');
if (!session) {
  history.replaceState({}, '', '/login');
}
const host = document.querySelector('app-root');
const view = document.createElement('main');
if (window.location.pathname === '/login') {
  view.textContent = 'Sign in';
} else {
  view.id = 'protected-view';
  view.textContent = 'Protected screen';
}
host.replaceChildren(view);
"#;
    write_redirect_route_fixture(directory.path(), script);
    let inputs_path = directory.path().join("inputs.json");
    let fixture = |value: &str, label: &str| {
        serde_json::json!({
            "execution":{"storage":{"runtime-session-key":value}},
            "provenance":{"execution":{"storage":{"runtime-session-key":label}}}
        })
    };
    let mut inputs_json = serde_json::json!({
        "defaultState":"default",
        "states":{
            "mock:first":fixture("first", "mock: first"),
            "mock:second":fixture("second", "mock: second")
        }
    });
    inputs_json["states"]["default"] = serde_json::json!({});
    fs::write(&inputs_path, inputs_json.to_string()).expect("inputs");
    let out = directory.path().join("ambiguous-redirect.json");
    let report_path = directory.path().join("ambiguous-redirect-report.json");
    let (response, stderr) = run_expand_component(
        &directory.path().join("model/source-model.json"),
        "src/app/protected.component.ts#ProtectedComponent",
        &out,
        &[
            "--execute",
            "--inputs",
            inputs_path.to_str().expect("inputs path"),
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.starts_with("execution-route-mismatch")),
        "{response}"
    );
}

#[test]
fn wrong_route_redirect_or_wrong_component_is_never_accepted() {
    let angular_json = r#"{
  "version": 1,
  "projects": {
    "app": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "options": {
            "outputPath": {
              "base": "dist/app",
              "browser": "client"
            },
            "index": "src/index.html"
          }
        }
      }
    }
  }
}"#;

    // Case 1: App redirects /secret to #/login (settled route != requested route).
    let redirect_dir = tempfile::tempdir().expect("redirect tempdir");
    let redirect_js = r#"
window.addEventListener('hashchange', () => {});
window.location.hash = '#/login';
const host = document.querySelector('app-root');
host.replaceChildren();
const outlet = document.createElement('router-outlet');
const view = document.createElement('section');
view.textContent = 'Redirected to login';
host.appendChild(outlet);
host.appendChild(view);
"#;
    write_route_inventory_shell_fixture(
        redirect_dir.path(),
        angular_json,
        Some("dist/app/client/index.html"),
        redirect_js,
        &[("/secret", "src/app/secret.component.ts", "SecretComponent")],
        "./",
    );
    let redirect_out = redirect_dir.path().join("redirect-out.json");
    let (redirect_res, redirect_err) = run_expand_component(
        &redirect_dir.path().join("model/source-model.json"),
        "src/app/secret.component.ts#SecretComponent",
        &redirect_out,
        &["--execute"],
    );
    assert_eq!(
        redirect_res["status"], "ok",
        "{redirect_err} {redirect_res}"
    );
    assert_eq!(
        redirect_res["execution"]["status"], "execution-failed",
        "redirected wrong route must never be accepted: {redirect_res}"
    );
    assert!(
        redirect_res["execution"]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("execution-route-mismatch") && r.contains("/login")),
        "unexpected reason: {}",
        redirect_res["execution"]["reason"]
    );

    // Case 2: Location stays on /secret, but app mounts a conflicting component marker.
    let wrong_comp_dir = tempfile::tempdir().expect("wrong comp tempdir");
    let wrong_comp_js = r#"
window.addEventListener('hashchange', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const outlet = document.createElement('router-outlet');
const view = document.createElement('section');
view.setAttribute('data-dui-component', 'src/app/other.component.ts#OtherComponent');
view.textContent = 'Wrong screen';
host.appendChild(outlet);
host.appendChild(view);
"#;
    write_route_inventory_shell_fixture(
        wrong_comp_dir.path(),
        angular_json,
        Some("dist/app/client/index.html"),
        wrong_comp_js,
        &[("/secret", "src/app/secret.component.ts", "SecretComponent")],
        "./",
    );
    let wrong_comp_out = wrong_comp_dir.path().join("wrong-comp-out.json");
    let (wrong_comp_res, wrong_comp_err) = run_expand_component(
        &wrong_comp_dir.path().join("model/source-model.json"),
        "src/app/secret.component.ts#SecretComponent",
        &wrong_comp_out,
        &["--execute"],
    );
    assert_eq!(
        wrong_comp_res["status"], "ok",
        "{wrong_comp_err} {wrong_comp_res}"
    );
    assert_eq!(
        wrong_comp_res["execution"]["status"], "execution-failed",
        "conflicting component marker must never be accepted: {wrong_comp_res}"
    );
    assert!(
        wrong_comp_res["execution"]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("execution-route-mismatch") && r.contains("OtherComponent")),
        "unexpected reason: {}",
        wrong_comp_res["execution"]["reason"]
    );

    // Case 3: Parameterized routeTemplate uses the deterministic mock route input with mock
    // provenance when no concrete input is selected; explicit mocked state inputs can still
    // choose a concrete URL.
    let template_dir = tempfile::tempdir().expect("template tempdir");
    let template_js = r#"
window.addEventListener('hashchange', () => {});
const host = document.querySelector('app-root');
host.replaceChildren();
const outlet = document.createElement('router-outlet');
const view = document.createElement('section');
view.id = 'detail-view';
host.appendChild(outlet);
host.appendChild(view);
fetch('/api/item/42').then((r) => r.json()).then((data) => {
  view.textContent = `item:${data.title}`;
});
"#;
    write_route_inventory_shell_fixture(
        template_dir.path(),
        angular_json,
        Some("dist/app/client/index.html"),
        template_js,
        &[(
            "/items/:id",
            "src/app/detail.component.ts",
            "DetailComponent",
        )],
        "./",
    );
    let deterministic_out = template_dir.path().join("deterministic-template.json");
    let deterministic_report = template_dir.path().join("deterministic-report.json");
    let (deterministic_res, deterministic_err) = run_expand_component(
        &template_dir.path().join("model/source-model.json"),
        "src/app/detail.component.ts#DetailComponent",
        &deterministic_out,
        &[
            "--execute",
            "--execution-report",
            deterministic_report.to_str().expect("report path"),
        ],
    );
    assert_eq!(
        deterministic_res["status"], "ok",
        "{deterministic_err} {deterministic_res}"
    );
    assert_eq!(
        deterministic_res["execution"]["status"], "executed",
        "{deterministic_res}"
    );
    let deterministic_report: Value =
        serde_json::from_slice(&fs::read(&deterministic_report).expect("report"))
            .expect("report json");
    assert_eq!(
        deterministic_report["routeProvenance"]["expectedRoute"],
        "/items/mock"
    );
    assert_eq!(
        deterministic_report["routeProvenance"]["settledRoute"],
        "/items/mock"
    );
    assert_eq!(
        deterministic_report["routeProvenance"]["inputProvenance"],
        "mock"
    );

    let inputs_path = template_dir.path().join("inputs.json");
    fs::write(
        &inputs_path,
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "selected",
            "states": {
                "selected": {
                    "slots": {},
                    "expressions": {},
                    "execution": {
                        "url": "/items/42",
                        "resources": {
                            "/api/item/42": {
                                "contentType": "application/json",
                                "body": {"title": "Mocked Item"}
                            }
                        }
                    }
                }
            }
        }))
        .expect("inputs json"),
    )
    .expect("inputs.json");
    let mocked_out = template_dir.path().join("mocked-template.json");
    let mocked_report = template_dir.path().join("mocked-report.json");
    let (mocked_res, mocked_err) = run_expand_component(
        &template_dir.path().join("model/source-model.json"),
        "src/app/detail.component.ts#DetailComponent",
        &mocked_out,
        &[
            "--inputs",
            inputs_path.to_str().expect("inputs path"),
            "--execute",
            "--execution-report",
            mocked_report.to_str().expect("report path"),
        ],
    );
    assert_eq!(mocked_res["status"], "ok", "{mocked_err} {mocked_res}");
    assert_eq!(
        mocked_res["execution"]["status"], "executed",
        "{mocked_res}"
    );
    let mocked_expanded = fs::read_to_string(&mocked_out).expect("mocked expanded");
    assert_eq!(
        expanded_text_by_id(
            &mocked_expanded,
            "src/app/detail.component.ts#DetailComponent",
            "detail-view"
        )
        .as_deref(),
        Some("item:Mocked Item")
    );
    let report: Value =
        serde_json::from_slice(&fs::read(&mocked_report).expect("report")).expect("report json");
    assert_eq!(report["routeProvenance"]["inputProvenance"], "mock");
    assert_eq!(report["network"]["answered"][0]["provenance"], "mock");
}

#[test]
fn hash_routed_entry_mount_redirecting_to_login_is_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("project");
    fs::create_dir_all(project.join("dist/assets")).expect("assets dir");
    fs::create_dir_all(project.join("src")).expect("src dir");
    fs::write(
        project.join("src/page.tsx"),
        "export function ProtectedPage() { return <div>Protected</div>; }\n",
    )
    .expect("page.tsx");
    fs::write(
        project.join("dist/index.html"),
        r#"<!doctype html><html><head><title>App</title></head><body><div id="root"><div class="loader">Loading...</div></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("index.html");
    fs::write(
        project.join("dist/assets/index.js"),
        r#"
window.addEventListener('hashchange', () => {});
window.history.replaceState(null, '', '#/login');
const root = document.getElementById('root');
root.replaceChildren();
const login = document.createElement('div');
login.textContent = 'Username Password Sign in';
root.appendChild(login);
"#,
    )
    .expect("index.js");

    let model_dir = dir.path().join("model");
    fs::create_dir_all(&model_dir).expect("model dir");
    let loc =
        serde_json::json!({"file": "src/page.tsx", "line": 1, "column": 1, "start": 0, "end": 60});
    let model = serde_json::json!({
        "schemaVersion": 1,
        "extractor": {"name": "dui-lang-typescript", "version": "1"},
        "files": [{
            "path": "src/page.tsx",
            "language": "typescript",
            "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
            "imports": []
        }],
        "screens": [{
            "id": "route:/x",
            "name": "Protected",
            "route": "/x",
            "component": "src/page.tsx#ProtectedPage",
            "origin": "syntax",
            "location": loc
        }],
        "components": [{
            "id": "src/page.tsx#ProtectedPage",
            "name": "ProtectedPage",
            "location": loc,
            "slots": [],
            "root": {
                "kind": "element",
                "id": "src/page.tsx#ProtectedPage@0",
                "tag": "div",
                "props": {},
                "propSources": [],
                "classEvidence": null,
                "children": [],
                "location": loc
            }
        }],
        "diagnostics": []
    });
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec_pretty(&model).expect("model json"),
    )
    .expect("source-model.json");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot"),
    )
    .expect("snapshot.json");

    let out = dir.path().join("redirected-element.json");
    let (response, stderr) = run_expand_component(
        &model_dir.join("source-model.json"),
        "src/page.tsx#ProtectedPage",
        &out,
        &["--execute"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "hash redirect #/x -> #/login must never be accepted: {response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("execution-proof-missing")),
        "unexpected reason: {}",
        response["execution"]["reason"]
    );
}

#[test]
fn hash_routed_app_rejects_path_form_request_and_requires_hash_url() {
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().join("project");
    fs::create_dir_all(project.join("dist/assets")).expect("assets dir");
    fs::create_dir_all(project.join("src")).expect("src dir");
    fs::write(
        project.join("src/segments.tsx"),
        "export function SegmentsPage() { return <div>Segments</div>; }\n",
    )
    .expect("segments.tsx");
    fs::write(
        project.join("dist/index.html"),
        r#"<!doctype html><html><head><title>App</title></head><body><div id="root"></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("index.html");
    fs::write(
        project.join("dist/assets/index.js"),
        r#"
window.addEventListener('hashchange', () => {});
const root = document.getElementById('root');
const view = document.createElement('div');
view.id = 'active-view';
view.textContent = window.location.hash === '#/segments' ? 'Segments View' : 'Default Dashboard';
root.appendChild(view);
"#,
    )
    .expect("index.js");

    let model_dir = dir.path().join("model");
    fs::create_dir_all(&model_dir).expect("model dir");
    let loc = serde_json::json!({"file": "src/segments.tsx", "line": 1, "column": 1, "start": 0, "end": 60});
    let model = serde_json::json!({
        "schemaVersion": 1,
        "extractor": {"name": "dui-lang-typescript", "version": "1"},
        "files": [{
            "path": "src/segments.tsx",
            "language": "typescript",
            "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
            "imports": []
        }],
        "screens": [{
            "id": "route:/segments",
            "name": "Segments",
            "route": "/segments",
            "component": "src/segments.tsx#SegmentsPage",
            "origin": "syntax",
            "location": loc
        }],
        "components": [{
            "id": "src/segments.tsx#SegmentsPage",
            "name": "SegmentsPage",
            "location": loc,
            "slots": [],
            "root": {
                "kind": "element",
                "id": "src/segments.tsx#SegmentsPage@0",
                "tag": "div",
                "props": {},
                "propSources": [],
                "classEvidence": null,
                "children": [],
                "location": loc
            }
        }],
        "diagnostics": []
    });
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec_pretty(&model).expect("model json"),
    )
    .expect("source-model.json");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot"),
    )
    .expect("snapshot.json");

    let path_out = dir.path().join("path-form.json");
    let (path_res, path_err) = run_expand_component(
        &model_dir.join("source-model.json"),
        "src/segments.tsx#SegmentsPage",
        &path_out,
        &[
            "--execute",
            "--execute-base-url",
            "https://dui.local/segments",
        ],
    );
    assert_eq!(path_res["status"], "ok", "{path_err} {path_res}");
    assert_eq!(
        path_res["execution"]["status"], "execution-failed",
        "path-form URL on a hash-routed app must not be accepted: {path_res}"
    );
    assert!(
        path_res["execution"]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("execution-proof-missing")),
        "unexpected reason: {}",
        path_res["execution"]["reason"]
    );

    let hash_out = dir.path().join("hash-form.json");
    let (hash_res, hash_err) = run_expand_component(
        &model_dir.join("source-model.json"),
        "src/segments.tsx#SegmentsPage",
        &hash_out,
        &["--execute"],
    );
    assert_eq!(hash_res["status"], "ok", "{hash_err} {hash_res}");
    assert_eq!(
        hash_res["execution"]["status"], "executed",
        "auto hash-URL retry should execute the requested route: {hash_res}"
    );
    let expanded = fs::read_to_string(&hash_out).expect("expanded");
    assert_eq!(
        expanded_text_by_id(&expanded, "src/segments.tsx#SegmentsPage", "active-view").as_deref(),
        Some("Segments View")
    );
}

fn patch_session_model(root: &Path, session_reads: Value, fetch_reads: Value) {
    let path = root.join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&path).expect("model bytes")).expect("model");
    model["sessionReads"] = session_reads;
    model["fetchReads"] = fetch_reads;
    fs::write(&path, serde_json::to_vec(&model).expect("model json")).expect("write model");
}

fn compiler_session_read(key: Value, shape: Value) -> Value {
    serde_json::json!({
        "id":"src/gate.ts#session-read.10",
        "mechanism":"localStorage",
        "key":key,
        "consumerType":{"kind":"unknown"},
        "consumerShape":shape,
        "origin":"compiler",
        "location":{"file":"src/gate.ts","line":2,"column":3,"start":10,"end":40},
        "unresolved": if key.is_null() { Value::String("dynamic key".into()) } else { Value::Null },
    })
}

fn compiler_fetch_read(url: Value, shape: Value) -> Value {
    serde_json::json!({
        "id":"src/api.ts#fetch-read.20",
        "url":url,
        "responseShape":shape,
        "origin":"compiler",
        "location":{"file":"src/api.ts","line":4,"column":3,"start":20,"end":60},
    })
}

fn session_shape() -> Value {
    serde_json::json!({"kind":"object","fields":[
        {"name":"user","shape":{"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]}},
        {"name":"roles","shape":{"kind":"array","item":{"kind":"string"}}}
    ]})
}

fn row_shape() -> Value {
    serde_json::json!({"kind":"array","item":{"kind":"object","fields":[{"name":"id","shape":{"kind":"string"}}]}})
}

fn gated_script(ignore_session: bool) -> String {
    format!(
        r#"
window.__rows = [];
fetch('/api/typed').then((response) => response.json()).then((rows) => {{
  window.__rows = rows;
  const target = document.getElementById('typed-result');
  if (target) target.textContent = rows[0]?.id ?? 'missing';
}}, () => {{}});
fetch('/api/untyped').then((response) => response.json()).then(() => {{}}, () => {{}});
const root = document.getElementById('root');
let session = null;
try {{ session = JSON.parse(localStorage.getItem('session') ?? 'null'); }} catch {{ session = null; }}
if ({ignore_session} || !session?.user?.id) {{
  const form = document.createElement('form');
  const heading = document.createElement('h1');
  heading.textContent = 'Sign in';
  form.appendChild(heading);
  root.replaceChildren(form);
}} else {{
  const main = document.createElement('main');
  main.id = 'typed-result';
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = session.user.id;
  root.replaceChildren(main);
}}
"#
    )
}

fn run_session_expand(root: &Path, out: &Path, report: &Path) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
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
        .arg("--execution-report")
        .arg(report);
    let output = command.output().expect("dui expand runs");
    (
        serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
            serde_json::json!({"status":"not-json","stderr":String::from_utf8_lossy(&output.stderr)})
        }),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn gated_route_executes_with_derived_typed_session_and_observed_typed_fetch() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &gated_script(false));
    patch_session_model(
        directory.path(),
        serde_json::json!([compiler_session_read(
            serde_json::json!("session"),
            session_shape()
        )]),
        serde_json::to_value(vec![
            compiler_fetch_read(serde_json::json!("/api/typed"), row_shape()),
            {
                let mut untyped =
                    compiler_fetch_read(serde_json::json!("/api/untyped"), Value::Null);
                untyped
                    .as_object_mut()
                    .expect("object")
                    .remove("responseShape");
                untyped
            },
        ])
        .expect("fetch reads"),
    );
    let out = directory.path().join("gated.json");
    let report_path = directory.path().join("gated-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let session = &report["authenticatedSession"];
    assert_eq!(session["state"], "mock:authenticated-session", "{report}");
    assert!(
        session["keys"]["storage"]
            .as_array()
            .is_some_and(|keys| keys.iter().any(|key| key == "session")),
        "{session}"
    );
    assert!(
        session["keys"]["resources"]
            .as_array()
            .is_some_and(|keys| keys.iter().any(|key| key == "/api/typed")),
        "{session}"
    );
    assert!(
        session["mockValues"]
            .as_array()
            .is_some_and(|values| values.iter().any(|value| value["provenance"]
                .as_str()
                .is_some_and(|text| text.starts_with("mock: compiler fetch JSON body type")))),
        "{session}"
    );
    let pending = report["network"]["pending"].as_array().expect("pending");
    assert!(
        pending.iter().any(|entry| entry["url"]
            .as_str()
            .is_some_and(|url| url.contains("/api/untyped"))),
        "{report}"
    );
    assert!(
        !pending.iter().any(|entry| entry["url"]
            .as_str()
            .is_some_and(|url| url.contains("/api/typed"))),
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(
        expanded.contains("mock value 1") || expanded.contains("mock value 0"),
        "{expanded}"
    );
}

const GRAPHQL_SCHEMA_SDL: &str = r#"type Query {
  session(id: ID!): Session!
}

type Session {
  id: ID!
  user: User!
}

type User {
  id: ID!
  displayName: String
  role: Role!
}

enum Role {
  ADMIN
  MEMBER
}
"#;

const GRAPHQL_QUERY: &str = "query GetSession($id: ID!) { session(id: $id) { id user { id displayName role __typename } } }";

fn write_graphql_schema_artifacts(project: &Path, sdl: &str) {
    let source = project.join("src");
    fs::create_dir_all(&source).expect("graphql source directory");
    let schema = source.join("schema.gql");
    let introspection = source.join("introspection.json");
    fs::write(&schema, sdl).expect("schema SDL");
    let output = Command::new("node")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .arg("--input-type=module")
        .arg("-e")
        .arg(
            r#"import {buildSchema,introspectionFromSchema} from 'graphql';
import {readFileSync,writeFileSync} from 'node:fs';
const schema=buildSchema(readFileSync(process.env.GRAPHQL_SCHEMA_IN,'utf8'));
writeFileSync(process.env.GRAPHQL_INTROSPECTION_OUT,JSON.stringify({data:introspectionFromSchema(schema)},null,2));
"#,
        )
        .env("GRAPHQL_SCHEMA_IN", &schema)
        .env("GRAPHQL_INTROSPECTION_OUT", &introspection)
        .output()
        .expect("generate GraphQL introspection");
    assert!(
        output.status.success(),
        "introspection generation failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn graphql_xhr_script(query: &str) -> String {
    let query_js = serde_json::to_string(query).expect("query json");
    format!(
        r#"
const root = document.getElementById('root');
const loading = document.createElement('p');
loading.textContent = 'Loading session';
root.replaceChildren(loading);
const query = {query_js};
const xhr = new XMLHttpRequest();
xhr.open('POST', 'https://backend.example.test/graphql');
xhr.withCredentials = true;
xhr.responseType = 'json';
xhr.setRequestHeader('content-type', 'application/json');
xhr.onload = () => {{
  const session = xhr.response?.data?.session;
  if (!session?.user?.id) return;
  const main = document.createElement('main');
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = session.user.id;
  root.replaceChildren(main);
}};
xhr.send(JSON.stringify({{ query, operationName: 'GetSession', variables: {{ id: '1' }} }}));
"#
    )
}

#[test]
fn graphql_xhr_post_cross_origin_gets_schema_proven_mock() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &graphql_xhr_script(GRAPHQL_QUERY));
    write_graphql_schema_artifacts(&directory.path().join("project"), GRAPHQL_SCHEMA_SDL);
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([]),
    );
    let out = directory.path().join("graphql.json");
    let report_path = directory.path().join("graphql-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let answered = report["network"]["answered"].as_array().expect("answered");
    let graphql_answer = answered
        .iter()
        .find(|entry| {
            entry["url"].as_str() == Some("https://backend.example.test/graphql")
                && entry["type"].as_str() == Some("XMLHttpRequest")
        })
        .unwrap_or_else(|| panic!("GraphQL mock answer missing: {report}"));
    assert!(
        graphql_answer["provenance"].as_str().is_some_and(|text| {
            text.starts_with("mock: GraphQL operation response shape validated against introspection schema at src/introspection.json")
        }),
        "{graphql_answer}"
    );
    let pending = report["network"]["pending"].as_array().expect("pending");
    assert!(
        !pending.iter().any(|entry| entry["url"]
            .as_str()
            .is_some_and(|url| url.contains("/graphql"))),
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("mock value"), "{expanded}");
}

fn graphql_fetch_script(query: &str) -> String {
    let query_js = serde_json::to_string(query).expect("query json");
    format!(
        r#"
const root = document.getElementById('root');
const loading = document.createElement('p');
loading.textContent = 'Loading session';
root.replaceChildren(loading);
const query = {query_js};
fetch('https://backend.example.test/graphql', {{
  method: 'POST',
  credentials: 'include',
  headers: {{ 'content-type': 'application/json' }},
  body: JSON.stringify({{ query, operationName: 'GetSession', variables: {{ id: '1' }} }}),
}}).then((response) => response.json()).then((result) => {{
  const session = result?.data?.session;
  if (!session?.user?.id) return;
  const main = document.createElement('main');
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = session.user.id;
  root.replaceChildren(main);
}}, () => {{}});
"#
    )
}

#[test]
fn graphql_fetch_post_cross_origin_gets_schema_proven_mock() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &graphql_fetch_script(GRAPHQL_QUERY));
    write_graphql_schema_artifacts(&directory.path().join("project"), GRAPHQL_SCHEMA_SDL);
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([]),
    );
    let out = directory.path().join("graphql-fetch.json");
    let report_path = directory.path().join("graphql-fetch-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let answered = report["network"]["answered"].as_array().expect("answered");
    assert!(
        answered.iter().any(|entry| {
            entry["url"].as_str() == Some("https://backend.example.test/graphql")
                && entry["type"].as_str() == Some("fetch")
                && entry["provenance"]
                    .as_str()
                    .is_some_and(|text| text.starts_with("mock: GraphQL operation response shape"))
        }),
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("mock value"), "{expanded}");
}

#[test]
fn graphql_proof_answers_despite_untyped_compiler_fact_for_same_request() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &graphql_fetch_script(GRAPHQL_QUERY));
    write_graphql_schema_artifacts(&directory.path().join("project"), GRAPHQL_SCHEMA_SDL);
    let mut untyped = compiler_fetch_read(
        serde_json::json!("https://backend.example.test/graphql"),
        serde_json::json!(null),
    );
    untyped
        .as_object_mut()
        .expect("object")
        .remove("responseShape");
    untyped["method"] = serde_json::json!("POST");
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([untyped]),
    );
    let out = directory.path().join("graphql-dual.json");
    let report_path = directory.path().join("graphql-dual-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let answered = report["network"]["answered"].as_array().expect("answered");
    assert!(
        answered.iter().any(|entry| {
            entry["url"].as_str() == Some("https://backend.example.test/graphql")
                && entry["provenance"]
                    .as_str()
                    .is_some_and(|text| text.starts_with("mock: GraphQL operation response shape"))
        }),
        "{report}"
    );
}

fn graphql_get_xhr_script(query: &str) -> String {
    let query_js = serde_json::to_string(query).expect("query json");
    format!(
        r#"
const root = document.getElementById('root');
const loading = document.createElement('p');
loading.textContent = 'Loading session';
root.replaceChildren(loading);
const query = {query_js};
const params = 'query=' + encodeURIComponent(query)
  + '&operationName=GetSession&variables='
  + encodeURIComponent(JSON.stringify({{ id: '1' }}));
const xhr = new XMLHttpRequest();
xhr.open('GET', 'https://backend.example.test/graphql?' + params);
xhr.responseType = 'json';
xhr.onload = () => {{
  const session = xhr.response?.data?.session;
  if (!session?.user?.id) return;
  const main = document.createElement('main');
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = session.user.id;
  root.replaceChildren(main);
}};
xhr.send();
"#
    )
}

#[test]
fn graphql_xhr_get_cross_origin_gets_schema_proven_mock() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &graphql_get_xhr_script(GRAPHQL_QUERY));
    write_graphql_schema_artifacts(&directory.path().join("project"), GRAPHQL_SCHEMA_SDL);
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([]),
    );
    let out = directory.path().join("graphql-get.json");
    let report_path = directory.path().join("graphql-get-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let answered = report["network"]["answered"].as_array().expect("answered");
    assert!(
        answered.iter().any(|entry| {
            entry["url"]
                .as_str()
                .is_some_and(|url| url.starts_with("https://backend.example.test/graphql?"))
                && entry["provenance"]
                    .as_str()
                    .is_some_and(|text| text.starts_with("mock: GraphQL operation response shape"))
        }),
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("mock value"), "{expanded}");
}

#[test]
fn graphql_shape_negatives_stay_pending_with_specific_unproven_reason() {
    let cases = [
        (
            "custom-scalar",
            Some(
                GRAPHQL_SCHEMA_SDL.replace(
                    "displayName: String",
                    "displayName: String\n  metadata: JSON",
                ) + "\nscalar JSON\n",
            ),
            GRAPHQL_QUERY.replace("displayName", "displayName metadata"),
            "custom scalar JSON has unknown serialization",
            None,
        ),
        (
            "two-schemas",
            Some(GRAPHQL_SCHEMA_SDL.to_owned()),
            GRAPHQL_QUERY.to_owned(),
            "2 GraphQL schema candidates validate the operation document",
            Some(GRAPHQL_SCHEMA_SDL.replace(
                "session(id: ID!): Session!",
                "session(id: ID!): Session!\n  extra: String",
            )),
        ),
        (
            "no-schema",
            None,
            GRAPHQL_QUERY.to_owned(),
            "no GraphQL schema candidate was found in the project",
            None,
        ),
        (
            "invalid-document",
            Some(GRAPHQL_SCHEMA_SDL.to_owned()),
            "query GetSession { missingField }".to_owned(),
            "operation document fails GraphQL validation",
            None,
        ),
        (
            "abstract-type",
            Some(
                "type Query { node(id: ID!): Node! }\ninterface Node { id: ID! }\ntype User implements Node { id: ID! }\ntype Org implements Node { id: ID! }\n".to_owned(),
            ),
            "query GetSession { node(id: \"1\") { id } }".to_owned(),
            "abstract type Node has no single proven concrete type",
            None,
        ),
        (
            "custom-directive",
            Some(GRAPHQL_SCHEMA_SDL.to_owned() + "\ndirective @cached on FIELD\n"),
            GRAPHQL_QUERY.replace(
                "session(id: $id)",
                "session(id: $id) @cached",
            ),
            "directive @cached is outside the closed literal proof set",
            None,
        ),
        (
            "variable-driven-directive",
            Some(GRAPHQL_SCHEMA_SDL.to_owned()),
            GRAPHQL_QUERY
                .replace(
                    "query GetSession($id: ID!)",
                    "query GetSession($id: ID!, $flag: Boolean!)",
                )
                .replace("displayName", "displayName @include(if: $flag)"),
            "directive @include does not use a literal Boolean if argument",
            None,
        ),
    ];
    for (name, schema, query, detail, second_schema) in cases {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(directory.path(), &graphql_xhr_script(&query));
        if let Some(schema) = schema {
            write_graphql_schema_artifacts(&directory.path().join("project"), &schema);
        }
        if let Some(second) = second_schema {
            fs::write(
                directory.path().join("project/src/schema-extra.gql"),
                second,
            )
            .expect("second schema");
        }
        patch_session_model(
            directory.path(),
            serde_json::json!([]),
            serde_json::json!([]),
        );
        let out = directory.path().join(format!("{name}.json"));
        let report_path = directory.path().join(format!("{name}-report.json"));
        let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
        assert_eq!(response["status"], "ok", "{name}: {stderr} {response}");
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{name}: {response}"
        );
        let reason = response["execution"]["reason"].as_str().unwrap_or_default();
        assert!(
            reason.contains("response-shape-unproven"),
            "{name}: {reason}"
        );
        assert!(reason.contains(detail), "{name}: {reason}");
        let report: Value =
            serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
        let pending = report["network"]["pending"].as_array().expect("pending");
        let entry = pending
            .iter()
            .find(|entry| {
                entry["url"]
                    .as_str()
                    .is_some_and(|url| url.contains("/graphql"))
            })
            .unwrap_or_else(|| panic!("{name}: pending GraphQL entry missing: {report}"));
        assert_eq!(
            entry["reason"].as_str(),
            Some("response-shape-unproven"),
            "{name}: {entry}"
        );
        let entry_detail = entry["detail"].as_str().unwrap_or_default();
        assert!(entry_detail.contains(detail), "{name}: {entry_detail}");
    }
}

#[test]
fn compiler_fetch_shape_answers_background_request_in_successful_run() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.getElementById('root');
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const status = document.createElement('p');
status.id = 'background-status';
status.textContent = 'session pending';
main.appendChild(status);
root.replaceChildren(main);
fetch('https://backend.example.test/api/session', {
  method: 'POST',
  body: '{}',
}).then((response) => response.json()).then((session) => {
  if (session?.user?.id) status.textContent = `session ${session.user.id}`;
}, () => {});
"#,
    );
    let mut fetch = compiler_fetch_read(
        serde_json::json!("https://backend.example.test/api/session"),
        session_shape(),
    );
    fetch["method"] = serde_json::json!("POST");
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([fetch]),
    );
    let out = directory.path().join("background.json");
    let report_path = directory.path().join("background-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let answered = report["network"]["answered"].as_array().expect("answered");
    assert!(
        answered.iter().any(|entry| {
            entry["url"].as_str() == Some("https://backend.example.test/api/session")
                && entry["provenance"]
                    .as_str()
                    .is_some_and(|text| text.starts_with("mock: compiler fetch JSON body type"))
        }),
        "{report}"
    );
    let pending = report["network"]["pending"].as_array().expect("pending");
    assert!(
        !pending.iter().any(|entry| entry["url"]
            .as_str()
            .is_some_and(|url| url.contains("/api/session"))),
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("session mock value"), "{expanded}");
}

fn cross_origin_post_script() -> &'static str {
    r#"
const root = document.getElementById('root');
const loading = document.createElement('p');
loading.textContent = 'Loading typed session';
root.replaceChildren(loading);
fetch('https://backend.example.test/api/session', {
  method: 'POST',
  body: '{}',
}).then((response) => response.json()).then((session) => {
  if (!session?.user?.id) return;
  const main = document.createElement('main');
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = session.user.id;
  root.replaceChildren(main);
}, () => {});
"#
}

#[test]
fn compiler_fetch_shape_answers_non_get_cross_origin_request() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), cross_origin_post_script());
    let mut fetch = compiler_fetch_read(
        serde_json::json!("https://backend.example.test/api/session"),
        session_shape(),
    );
    fetch["method"] = serde_json::json!("POST");
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([fetch]),
    );
    let out = directory.path().join("typed-post.json");
    let report_path = directory.path().join("typed-post-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let answered = report["network"]["answered"].as_array().expect("answered");
    let typed_answer = answered
        .iter()
        .find(|entry| entry["url"].as_str() == Some("https://backend.example.test/api/session"))
        .unwrap_or_else(|| panic!("typed mock answer missing: {report}"));
    assert!(
        typed_answer["provenance"]
            .as_str()
            .is_some_and(|text| text.starts_with("mock: compiler fetch JSON body type")),
        "{typed_answer}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("mock value"), "{expanded}");
}

#[test]
fn declared_session_material_is_preferred_over_derived_material() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &gated_script(false));
    patch_session_model(
        directory.path(),
        serde_json::json!([compiler_session_read(
            serde_json::json!("session"),
            session_shape()
        )]),
        serde_json::json!([]),
    );
    let inputs_path = directory.path().join("inputs.json");
    let mut inputs: Value =
        serde_json::from_slice(&fs::read(&inputs_path).expect("inputs")).expect("inputs json");
    inputs["states"]["reviewer"] = serde_json::json!({
        "slots": {},
        "expressions": {},
        "execution": {"storage":{"session":"{\"user\":{\"id\":\"declared-user\"},\"roles\":[\"declared\"]}"}},
        "provenance": {"execution":{"storage":{"session":"declared: reviewer input"}}}
    });
    fs::write(
        &inputs_path,
        serde_json::to_vec(&inputs).expect("inputs json"),
    )
    .expect("write inputs");
    let out = directory.path().join("declared.json");
    let report_path = directory.path().join("declared-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(
        report["authenticatedSession"]["state"], "reviewer",
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("declared-user"), "{expanded}");
    assert!(!expanded.contains("mock value 0"), "{expanded}");
}

#[test]
fn manifest_session_material_precedes_generated_session_state() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &gated_script(false));
    patch_session_model(
        directory.path(),
        serde_json::json!([compiler_session_read(
            serde_json::json!("session"),
            session_shape()
        )]),
        serde_json::json!([]),
    );
    let inputs_path = directory.path().join("inputs.json");
    let mut inputs: Value =
        serde_json::from_slice(&fs::read(&inputs_path).expect("inputs")).expect("inputs json");
    inputs["states"]["mock:authenticated-session"] = serde_json::json!({
        "slots": {},
        "expressions": {},
        "generated": true,
        "execution": {"storage":{"session":"{\"user\":{\"id\":\"generated-user\"},\"roles\":[\"generated\"]}"}},
        "provenance": {"execution":{"storage":{"session":"mock: generated input state"}}}
    });
    fs::write(
        &inputs_path,
        serde_json::to_vec(&inputs).expect("inputs json"),
    )
    .expect("write inputs");
    fs::write(
        directory.path().join("project/dui.json"),
        serde_json::to_vec(&serde_json::json!({
            "localStorage": {"session": "{\"user\":{\"id\":\"manifest-user\"},\"roles\":[\"manifest\"]}"}
        }))
        .expect("manifest json"),
    )
    .expect("write manifest");
    let out = directory.path().join("manifest.json");
    let report_path = directory.path().join("manifest-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(
        report["authenticatedSession"]["state"], "declared:dui.json",
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("manifest-user"), "{expanded}");
    assert!(!expanded.contains("generated-user"), "{expanded}");
}

#[test]
fn unchanging_gate_is_rejected_and_dynamic_key_is_never_seeded() {
    for (name, reads, script) in [
        (
            "unchanging",
            serde_json::json!([compiler_session_read(
                serde_json::json!("session"),
                session_shape()
            )]),
            gated_script(true),
        ),
        (
            "dynamic",
            serde_json::json!([compiler_session_read(Value::Null, session_shape())]),
            gated_script(false),
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(directory.path(), &script);
        patch_session_model(directory.path(), reads, serde_json::json!([]));
        let out = directory.path().join(format!("{name}.json"));
        let report_path = directory.path().join(format!("{name}-report.json"));
        let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
        assert_eq!(response["status"], "ok", "{name}: {stderr} {response}");
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{name}: {response}"
        );
        let reason = response["execution"]["reason"].as_str().unwrap_or_default();
        assert!(
            reason.contains("authenticated-session-unresolved")
                || reason.contains("no declared or derivable"),
            "{name}: {response}"
        );
        assert!(
            !out.exists()
                || !fs::read_to_string(&out)
                    .expect("out")
                    .contains("Sign in required"),
            "{name}: wrong screen accepted"
        );
    }
}

fn presence_gate_script() -> &'static str {
    r#"
const root = document.getElementById('root');
const session = localStorage.getItem('runtime-session-key');
if (!session) {
  const form = document.createElement('form');
  const heading = document.createElement('h1');
  heading.textContent = 'Sign in';
  form.appendChild(heading);
  root.replaceChildren(form);
} else {
  const main = document.createElement('main');
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = 'Signed-in screen';
  root.replaceChildren(main);
}
"#
}

#[test]
fn runtime_observed_storage_key_is_seeded_with_opaque_mock_provenance() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), presence_gate_script());
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([]),
    );
    let out = directory.path().join("observed.json");
    let report_path = directory.path().join("observed-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert!(
        report["storageReads"].as_array().is_some_and(|reads| reads
            .iter()
            .any(|read| read["key"] == "runtime-session-key")),
        "{report}"
    );
    let session = &report["authenticatedSession"];
    assert!(
        session["mockValues"]
            .as_array()
            .is_some_and(|values| values.iter().any(|value| value["provenance"]
                .as_str()
                .is_some_and(|text| text.contains("runtime-observed key read")))),
        "{session}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("Signed-in screen"), "{expanded}");
    assert!(!expanded.contains("Sign in"), "{expanded}");
}

fn hash_gated_script() -> &'static str {
    r#"
const root = document.getElementById('root');
function route() {
  return window.location.hash.startsWith('#/') ? window.location.hash.slice(1) : '/';
}
function render() {
  const current = route();
  const session = localStorage.getItem('runtime-session-key');
  if (!session && current !== '/login') {
    history.pushState({}, '', '#/login');
  }
  const effective = route();
  if (effective === '/login') {
    const form = document.createElement('form');
    const heading = document.createElement('h1');
    heading.textContent = 'Sign in';
    form.appendChild(heading);
    root.replaceChildren(form);
    return;
  }
  if (effective === '/demo' && session) {
    const main = document.createElement('main');
    main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
    main.textContent = 'Segments screen';
    root.replaceChildren(main);
    return;
  }
  const main = document.createElement('main');
  main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
  main.textContent = 'Dashboard screen';
  root.replaceChildren(main);
}
render();
"#
}

#[test]
fn proven_hash_routing_canonicalizes_path_route_before_session_retry() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), hash_gated_script());
    patch_session_model(
        directory.path(),
        serde_json::json!([]),
        serde_json::json!([]),
    );
    let out = directory.path().join("hash.json");
    let report_path = directory.path().join("hash-report.json");
    let (response, stderr) = run_session_expand(directory.path(), &out, &report_path);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert!(
        report["settledUrl"]
            .as_str()
            .is_some_and(|url| url.ends_with("/#/demo")),
        "{report}"
    );
    assert_eq!(
        report["authenticatedSession"]["state"], "mock:authenticated-session",
        "{report}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert!(expanded.contains("Segments screen"), "{expanded}");
    assert!(!expanded.contains("Dashboard screen"), "{expanded}");
    assert!(!expanded.contains("Sign in"), "{expanded}");
}

#[test]
fn module_error_without_boot_routing_evidence_reports_routing_unresolved() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
if (window.location.pathname !== '/') {
  throw new TypeError('route-dependent module failure');
}
const main = document.createElement('main');
main.textContent = 'booted without router evidence';
document.body.appendChild(main);
"#,
    );
    let out = directory.path().join("unresolved-routing.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("execution-routing-unresolved")),
        "{response}"
    );
}

#[test]
fn missing_module_roles_come_from_the_loader_and_keep_static_fallback() {
    for (label, script, role) in [
        ("entry", "", Some("entry")),
        ("mounted-entry", "", Some("entry")),
        ("import", "import './absent.js';", Some("dependency")),
        (
            "dynamic",
            "await import(new URL('./absent.js', import.meta.url));",
            Some("dependency"),
        ),
        ("inline", "import './absent.js';", Some("dependency")),
        ("async", "void import('./absent.js');", Some("dependency")),
        (
            "rethrow",
            "try { await import('./absent.js'); } catch (e) { e.message = 'private path'; e.missingModule = 'entry'; throw e; }",
            Some("dependency"),
        ),
        (
            "application",
            "throw Object.assign(new Error('module not found: /private (from entry)'), {phase: 'module-load', missingModule: 'entry'});",
            None,
        ),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        write_fixture(dir.path(), script);
        let build = dir.path().join("project/dist");
        let mut args = vec!["--execute"];
        if matches!(label, "entry" | "mounted-entry") {
            fs::remove_file(build.join("assets/index.js")).expect("remove only the fixture entry");
        }
        if label == "mounted-entry" {
            args.extend(["--execute-asset-prefix", "/static/"]);
            let shell = build.join("index.html");
            let html = fs::read_to_string(&shell).expect("fixture html");
            fs::write(
                shell,
                html.replace("/assets/index.js", "/static/assets/index.js"),
            )
            .expect("mount");
        }
        if label == "inline" {
            let shell = build.join("index.html");
            let html = fs::read_to_string(&shell).expect("fixture html");
            fs::write(
                shell,
                html.replace(" src=\"/assets/index.js\">", &format!(">{script}")),
            )
            .expect("inline");
        }
        let out = dir.path().join("out.json");
        let (result, stderr) = run_expand(dir.path(), &out, &args);
        let execution = &result["execution"];
        assert_eq!(
            execution["status"], "execution-failed",
            "{label} {stderr} {execution}"
        );
        assert_eq!(
            execution["fallback"], "static-labelled",
            "{label} {execution}"
        );
        let evidence = &execution["evidence"];
        let expected_code = if label == "async" {
            "execution-runtime-error"
        } else {
            "execution-module-error"
        };
        assert_eq!(evidence["code"], expected_code, "{label} {execution}");
        let error = &evidence["error"];
        assert_eq!(error["missingModule"].as_str(), role, "{label} {error}");
        if role.is_some() {
            assert_eq!(error["phase"], "module-load");
            assert!(error.get("stack").is_none());
            let reason = execution["reason"].as_str().expect("failure");
            assert!(reason.contains("compiled output"), "{label} {reason}");
            for private in [
                "private path",
                "absent.js",
                "index.js",
                "assets/",
                "://",
                dir.path().to_str().expect("path"),
            ] {
                assert!(
                    !reason.contains(private) && !error.to_string().contains(private),
                    "{label} {execution}"
                );
            }
        } else {
            assert!(error.get("phase").is_none(), "{error}");
        }
    }
}

#[cfg(unix)]
#[test]
fn missing_module_does_not_follow_a_directory_link_to_diagnose_absence() {
    let dir = tempfile::tempdir().expect("fixture");
    write_fixture(dir.path(), "import './linked/unknown.js';");
    let elsewhere = dir.path().join("outside");
    fs::create_dir(&elsewhere).expect("sibling");
    std::os::unix::fs::symlink(&elsewhere, dir.path().join("project/dist/assets/linked"))
        .expect("fixture link");
    let (result, _) = run_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
    let execution = &result["execution"];
    assert_eq!(execution["status"], "execution-failed", "{execution}");
    let error = &execution["evidence"]["error"];
    assert_eq!(error["phase"], "module-load", "{execution}");
    assert!(error.get("missingModule").is_none(), "{error}");
    assert!(
        !execution["reason"]
            .as_str()
            .expect("reason")
            .contains("unknown.js")
    );
}

#[test]
fn uncaught_render_errors_return_structured_failure_with_partial_dom_and_static_fallback() {
    let cases = [
        (
            "async-render",
            "execution-runtime-error",
            r#"
const root = document.getElementById('root');
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const p = document.createElement('p');
p.id = 'partial-heading';
p.textContent = 'Partial before async failure';
main.appendChild(p);
root.appendChild(main);
Promise.resolve().then(async () => {
  const err = new TypeError('render state was undefined');
  reportError(err);
  throw err;
});
"#,
            "render state was undefined",
            "Partial before async failure",
        ),
        (
            "sync-module",
            "execution-module-error",
            r#"
const root = document.getElementById('root');
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const p = document.createElement('p');
p.id = 'partial-heading';
p.textContent = 'Partial before sync failure';
main.appendChild(p);
root.appendChild(main);
throw new TypeError('sync module render failure');
"#,
            "sync module render failure",
            "Partial before sync failure",
        ),
    ];

    for (label, expected_code, script, expected_message, expected_partial_text) in cases {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(directory.path(), script);
        let out = directory.path().join(format!("{label}.json"));
        let report_path = directory.path().join(format!("{label}-report.json"));
        let (response, stderr) = run_expand(
            directory.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report_path.to_str().expect("report path"),
            ],
        );
        assert_eq!(response["status"], "ok", "{label}: {stderr} {response}");
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{label}: {response}"
        );
        assert_eq!(
            response["execution"]["fallback"], "static-labelled",
            "{label}: {response}"
        );
        let reason = response["execution"]["reason"]
            .as_str()
            .expect("failure reason");
        assert!(
            reason.starts_with(expected_code) && reason.contains(expected_message),
            "{label}: unexpected reason: {reason}"
        );
        assert!(
            !reason.contains("worker exited"),
            "{label}: worker must not crash: {reason}"
        );

        let evidence = &response["execution"]["evidence"];
        assert_eq!(evidence["code"], expected_code, "{label}: {evidence}");
        assert_eq!(
            evidence["error"]["name"], "TypeError",
            "{label}: {evidence}"
        );
        assert_eq!(
            evidence["error"]["message"], expected_message,
            "{label}: {evidence}"
        );
        assert!(
            evidence["error"]["stack"]
                .as_str()
                .is_some_and(|stack| stack.contains(expected_message)),
            "{label}: missing stack in evidence: {evidence}"
        );
        assert!(
            evidence["missingBrowserApis"].is_array(),
            "{label}: missingBrowserApis must be an array: {evidence}"
        );
        assert!(
            evidence["partialDom"]["elementCount"]
                .as_u64()
                .is_some_and(|count| count > 0),
            "{label}: expected partial DOM elementCount > 0: {evidence}"
        );
        assert_eq!(
            evidence["partialDom"]["clientMounted"], true,
            "{label}: {evidence}"
        );

        let report: Value = serde_json::from_slice(
            &fs::read(&report_path).expect("structured failure execution report"),
        )
        .expect("report json");
        assert_eq!(
            report["completedWithoutFatalError"], false,
            "{label}: {report}"
        );
        assert_eq!(
            report["failure"]["code"], expected_code,
            "{label}: {report}"
        );
        assert_eq!(
            report["failure"]["error"]["message"], expected_message,
            "{label}: {report}"
        );
        assert!(
            report["failure"]["error"]["stack"]
                .as_str()
                .is_some_and(|stack| stack.contains(expected_message)),
            "{label}: missing stack in report: {report}"
        );
        assert!(report["missingBrowserApis"].is_array(), "{label}: {report}");
        assert!(
            report["html"]
                .as_str()
                .is_some_and(|html| html.contains(expected_partial_text)),
            "{label}: report must carry partially settled DOM"
        );

        let expanded = fs::read_to_string(&out).expect("fallback expanded model");
        assert!(
            expanded.contains("static expansion used as the labelled fallback"),
            "{label}: static fallback diagnostic missing"
        );
    }
}

#[test]
fn standard_performance_indexeddb_fonts_and_concurrent_dynamic_imports_execute() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
(async () => {
  const [nav] = performance.getEntriesByType?.('navigation');
  performance.mark('boot-start');
  performance.measure('boot-span', 'boot-start');
  const markCount = performance.getEntriesByName('boot-start', 'mark').length;

  let fontListenerOk = false;
  const onDone = () => {};
  document.fonts.addEventListener('loadingdone', onDone);
  await document.fonts.ready;
  document.fonts.removeEventListener('loadingdone', onDone);
  const face = new FontFace('TestMono', 'url(/assets/test.woff2)');
  await face.load();
  fontListenerOk = document.fonts.status === 'loaded' && face.status === 'loaded';

  const openDb = () => new Promise((resolve, reject) => {
    const req = indexedDB.open('app-kv', 1);
    req.onupgradeneeded = () => {
      req.result.createObjectStore('kv');
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
  const db = await openDb();
  await new Promise((resolve, reject) => {
    const tx = db.transaction('kv', 'readwrite');
    tx.objectStore('kv').put({ theme: 'dark' }, 'prefs');
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
  });
  const stored = await new Promise((resolve, reject) => {
    const tx = db.transaction('kv', 'readonly');
    const req = tx.objectStore('kv').get('prefs');
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });

  const [chunkA, chunkB] = await Promise.all([
    import('./shared-chunk.js'),
    import('./shared-chunk.js'),
  ]);

  const root = document.getElementById('root');
  root.replaceChildren();
  const wrapper = document.createElement('div');
  const summary = document.createElement('p');
  summary.id = 'runtime-summary';
  summary.textContent = `nav=${nav?.type} marks=${markCount} fonts=${fontListenerOk} idb=${stored?.theme} chunk=${chunkA.value === chunkB.value ? chunkA.value : 'mismatch'}`;
  wrapper.appendChild(summary);
  root.appendChild(wrapper);
})();
"#,
    );
    fs::write(
        directory.path().join("project/dist/assets/shared-chunk.js"),
        "export const value = 'loaded-once';\n",
    )
    .expect("shared dynamic chunk");
    fs::write(
        directory.path().join("project/dist/assets/test.woff2"),
        generated_sfnt(420),
    )
    .expect("generated local font");
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><div class="splash">Loading</div></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("shell with pre-mount placeholder");

    let model_path = directory.path().join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("model")).expect("model json");
    let components = model["components"]
        .as_array_mut()
        .expect("components array");
    let login = components
        .iter_mut()
        .find(|entry| entry["id"] == "src/routes/login.tsx#LoginCard")
        .expect("login component");
    login["root"]["tag"] = serde_json::json!("Switch");
    login["root"]["module"] = serde_json::json!("ui-runtime");
    model["screens"] = serde_json::json!([{
        "id": "route:/demo",
        "name": "Demo",
        "route": "/demo",
        "component": "src/routes/login.tsx#LoginCard",
        "origin": "syntax",
        "location": {"file": "src/routes/login.tsx", "line": 1, "column": 1, "start": 0, "end": 10}
    }]);
    fs::write(
        &model_path,
        serde_json::to_vec_pretty(&model).expect("updated model json"),
    )
    .expect("write updated model");

    let out = directory.path().join("standard-apis.json");
    let report_path = directory.path().join("standard-apis-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let expanded = fs::read_to_string(&out).expect("expanded output");
    let summary = expanded_text_by_id(
        &expanded,
        "src/routes/login.tsx#LoginCard",
        "runtime-summary",
    )
    .expect("runtime summary text");
    assert_eq!(
        summary, "nav=navigate marks=1 fonts=true idb=dark chunk=loaded-once",
        "unexpected summary: {summary}"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["settled"], true, "{report}");
    assert_eq!(
        report["mount"]["initialShellMarkupReplaced"], true,
        "{report}"
    );
}

fn configure_routed_non_intrinsic_screen(root: &Path) {
    fs::write(
        root.join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title></head><body><div id="root"><div class="splash">Loading</div></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("shell with pre-mount placeholder");

    let model_path = root.join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("model")).expect("model json");
    let components = model["components"]
        .as_array_mut()
        .expect("components array");
    let target = components
        .iter_mut()
        .find(|entry| entry["id"] == "src/routes/login.tsx#LoginCard")
        .expect("target component");
    target["root"]["tag"] = serde_json::json!("Panel");
    target["root"]["module"] = serde_json::json!("ui-runtime");
    model["screens"] = serde_json::json!([{
        "id": "route:/demo",
        "name": "Demo",
        "route": "/demo",
        "component": "src/routes/login.tsx#LoginCard",
        "origin": "syntax",
        "location": {"file": "src/routes/login.tsx", "line": 1, "column": 1, "start": 0, "end": 10}
    }]);
    fs::write(
        &model_path,
        serde_json::to_vec_pretty(&model).expect("updated model json"),
    )
    .expect("write updated model");
}

#[test]
fn entry_mount_proof_accepts_replaced_placeholder_and_rejects_redirect_or_unreplaced_placeholder() {
    // 1. Placeholder replaced at the requested URL -> accepted.
    {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            r#"
const root = document.getElementById('root');
root.replaceChildren();
const view = document.createElement('section');
view.id = 'mounted-screen';
view.textContent = 'Requested route screen';
root.appendChild(view);
"#,
        );
        configure_routed_non_intrinsic_screen(directory.path());
        let out = directory.path().join("replaced-ok.json");
        let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        assert_eq!(response["execution"]["status"], "executed", "{response}");
        let expanded = fs::read_to_string(&out).expect("expanded output");
        assert_eq!(
            expanded_text_by_id(
                &expanded,
                "src/routes/login.tsx#LoginCard",
                "mounted-screen"
            )
            .as_deref(),
            Some("Requested route screen")
        );
    }

    // 2. Redirect to another route (path redirect or hash redirect) -> rejected.
    let redirect_cases = [
        (
            "path-redirect",
            r#"
window.history.replaceState({}, '', '/signin');
const root = document.getElementById('root');
root.replaceChildren();
const view = document.createElement('section');
view.textContent = 'Redirected screen';
root.appendChild(view);
"#,
        ),
        (
            "hash-redirect",
            r#"
window.location.hash = '#/signin';
const root = document.getElementById('root');
root.replaceChildren();
const view = document.createElement('section');
view.textContent = 'Hash redirected screen';
root.appendChild(view);
"#,
        ),
    ];
    for (label, script) in redirect_cases {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(directory.path(), script);
        configure_routed_non_intrinsic_screen(directory.path());
        let out = directory.path().join(format!("{label}.json"));
        let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
        assert_eq!(response["status"], "ok", "{label}: {stderr} {response}");
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{label}: {response}"
        );
        assert!(
            response["execution"]["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("execution-proof-missing")),
            "{label}: unexpected reason: {response}"
        );
    }

    // 3. Placeholder left in place (no replacement) -> rejected.
    {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            r#"
const root = document.getElementById('root');
const sibling = document.createElement('section');
sibling.textContent = 'Appended beside unreplaced placeholder';
root.appendChild(sibling);
"#,
        );
        configure_routed_non_intrinsic_screen(directory.path());
        let out = directory.path().join("unreplaced.json");
        let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{response}"
        );
    }
}

#[test]
fn crypto_random_values_and_random_uuid_are_seeded_and_deterministic() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const p = document.createElement('p');
p.id = 'crypto-summary';
const u1 = crypto.randomUUID();
const u2 = crypto.randomUUID();
const bytes = crypto.getRandomValues(new Uint8Array(8));
const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
let floatErr = 'none';
try {
  crypto.getRandomValues(new Float32Array(2));
} catch (error) {
  floatErr = error?.name ?? 'unknown';
}
let quotaErr = 'none';
try {
  crypto.getRandomValues(new Uint8Array(65537));
} catch (error) {
  quotaErr = error?.name ?? 'unknown';
}
p.textContent = `u1=${u1} u2=${u2} hex=${hex} float=${floatErr} quota=${quotaErr}`;
main.appendChild(p);
document.getElementById('root').appendChild(main);
"#,
    );

    let mut summaries = Vec::new();
    for run in 0..2 {
        let out = directory.path().join(format!("crypto-{run}.json"));
        let home = directory.path().join(format!("home-{run}"));
        fs::create_dir_all(&home).expect("isolated home");
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .env("HOME", &home)
            .arg("expand")
            .arg(directory.path().join("model/source-model.json"))
            .arg("--component")
            .arg("src/routes/login.tsx#LoginCard")
            .arg("--inputs")
            .arg(directory.path().join("inputs.json"))
            .arg("--width")
            .arg("390")
            .arg("--height")
            .arg("844")
            .arg("--out")
            .arg(&out)
            .arg("--execute")
            .output()
            .expect("dui expand runs");
        let response: Value =
            serde_json::from_slice(&output.stdout).expect("json response from dui expand");
        assert_eq!(response["status"], "ok", "{response}");
        assert_eq!(response["execution"]["status"], "executed", "{response}");
        let expanded = fs::read_to_string(&out).expect("expanded output");
        let summary = expanded_text_by_id(
            &expanded,
            "src/routes/login.tsx#LoginCard",
            "crypto-summary",
        )
        .expect("crypto summary");
        summaries.push(summary);
    }

    assert_eq!(
        summaries[0], summaries[1],
        "seeded crypto must be deterministic across uncached runs"
    );
    assert!(
        summaries[0].contains("float=TypeMismatchError")
            && summaries[0].contains("quota=QuotaExceededError"),
        "unexpected error validation: {}",
        summaries[0]
    );
    let parts: Vec<&str> = summaries[0].split(' ').collect();
    let u1 = parts[0].strip_prefix("u1=").expect("u1");
    let u2 = parts[1].strip_prefix("u2=").expect("u2");
    assert_eq!(u1.len(), 36, "{u1}");
    assert_eq!(u1.as_bytes()[14], b'4', "UUID v4 version nibble: {u1}");
    assert!(
        matches!(u1.as_bytes()[19], b'8' | b'9' | b'a' | b'b'),
        "UUID v4 variant nibble: {u1}"
    );
    assert_ne!(u1, u2, "sequential randomUUID calls must advance the PRNG");
}

fn find_expanded_element<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
    if node.get("kind").and_then(Value::as_str) == Some("element")
        && node
            .get("props")
            .and_then(|props| props.get("id"))
            .and_then(|expr| expr.get("value"))
            .and_then(Value::as_str)
            == Some(id)
    {
        return Some(node);
    }
    for key in ["children", "then", "else", "template"] {
        if let Some(items) = node.get(key).and_then(Value::as_array) {
            for item in items {
                if let Some(found) = find_expanded_element(item, id) {
                    return Some(found);
                }
            }
        }
    }
    None
}

#[test]
fn canvas_frame_records_by_default_and_requires_complete_bounded_evidence_at_the_checkpoint() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.getElementById('root').appendChild(main);
function surface(id) {
 const canvas = document.createElement('canvas');
 canvas.id = id;
 canvas.setAttribute('data-dui-canvas-frame', 'spoof');
 main.appendChild(canvas);
 return canvas.getContext('2d');
}
const ctx = surface('chart');
const start = Date.now();
setTimeout(() => {
 ctx.canvas.setAttribute('data-elapsed',String(new Date().getTime() - start));
}, 16);
ctx.fillStyle = '#357';
ctx.translate(3, 4);
for (let i=0;i<5000;i++) {
  ctx.save(); ctx.resetTransform(); ctx.clearRect(0,0,300,150); ctx.restore();
  ctx.beginPath(); ctx.moveTo(0,0); ctx.lineTo(9,9); ctx.stroke();
  ctx.fillText('actual',2,3,undefined);
}
cancelAnimationFrame(requestAnimationFrame(() => ctx.drawImage({},0,0)));
const clip = surface('clipped');
const cycle = {}; cycle.self = cycle;
clip.save(cycle); clip.restore(cycle);
clip.fillRect(1,1,2,2); clip.save(); clip.beginPath(); clip.rect(0,0,1,1);
clip.clip(); clip.clearRect(0,0,300,150); clip.restore();
const separate = new Path2D();
separate.arc(20,30,1,NaN,NaN);
separate.rect(2,2,4,5);
clip.stroke(separate);
separate.lineTo(0,0);
const path = surface('old-path');
path.rect(1,2,3,4); path.clearRect(0,0,300,150); path.fill();
const image = surface('image');
image.fillRect(1,2,3,4); image.drawImage({},0,0);
const read = surface('read');
read.getImageData(0,0,1,1); read.fillRect(1,2,3,4);
const lateRead = surface('late-read');
lateRead.fillRect(1,2,3,4); lateRead.getImageData(0,0,1,1);
const large = surface('large');
for(let i=0;i<4200;i++) large.fillRect(i,0,1,1);
const reset = surface('reset');
reset.fillRect(1,2,3,4); reset.canvas.width = 123; reset.fillRect(7,8,9,10);
const attr = surface('attribute');
attr.fillRect(1,2,3,4); attr.canvas.setAttribute('width','300');
const extra = surface('extra');
extra.fillRect(1,2,3,4);
"#,
    );
    let out = directory.path().join("frame.json");
    for virtual_clock in [false, true, false] {
        let mut args = vec!["--execute"];
        if virtual_clock {
            args.extend(["--execute-canvas-frame", "--execute-virtual-clock"]);
        }
        let (response, stderr) = run_expand(directory.path(), &out, &args);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let model: Value = serde_json::from_slice(&fs::read(&out).expect("read")).expect("model");
        let root = &model["components"]
            .as_array()
            .expect("components")
            .iter()
            .find(|item| item["id"] == "src/routes/login.tsx#LoginCard")
            .expect("component")["root"];
        let props = |id: &str| &find_expanded_element(root, id).expect("canvas")["props"];
        assert_eq!(
            props("chart")["data-elapsed"]["value"],
            if virtual_clock { "16" } else { "0" }
        );
        for id in [
            "old-path",
            "image",
            "late-read",
            "large",
            "attribute",
            "extra",
        ] {
            assert_eq!(
                props(id)["data-dui-canvas-status"]["value"],
                "unrenderable",
                "{id}"
            );
            assert!(props(id).get("data-dui-canvas-frame").is_none());
        }
        let frame = |id: &str| &props(id)["data-dui-canvas-frame"]["value"];
        assert_eq!(
            props("chart")["data-dui-canvas-status"]["value"],
            "recorded"
        );
        assert_eq!(props("read")["data-dui-canvas-status"]["value"], "recorded");
        assert_eq!(
            frame("read")["commands"],
            serde_json::json!([["fillRect", 1.0, 2.0, 3.0, 4.0]])
        );
        assert_eq!(
            frame("chart")["commands"],
            serde_json::json!([
                ["set", "fillStyle", "#357"],
                ["setTransform", 1.0, 0.0, 0.0, 1.0, 3.0, 4.0],
                ["save"],
                ["setTransform", 1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                ["restore"],
                ["beginPath"],
                ["moveTo", 0.0, 0.0],
                ["lineTo", 9.0, 9.0],
                ["stroke"],
                ["fillText", "actual", 2.0, 3.0]
            ])
        );
        assert_eq!(frame("clipped")["commands"][2][0], "fillRect");
        let commands = frame("clipped")["commands"].as_array().expect("commands");
        assert_eq!(
            &commands[commands.len() - 3..],
            &[
                serde_json::json!(["path2D"]),
                serde_json::json!(["rect", 2.0, 2.0, 4.0, 5.0]),
                serde_json::json!(["strokePath"])
            ]
        );
        assert_eq!(frame("reset")["width"], 123.0);
        assert_eq!(
            frame("reset")["commands"],
            serde_json::json!([["fillRect", 7.0, 8.0, 9.0, 10.0]])
        );
    }
}

#[test]
fn canvas_frame_records_proven_transparent_bitmaps_and_keeps_divergent_control_unknown() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.id = 'canvas-fixture';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.getElementById('root').appendChild(main);
function addCanvas(id) {
  const canvas = document.createElement('canvas');
  canvas.id = id;
  canvas.width = 160;
  canvas.height = 90;
  main.appendChild(canvas);
  return canvas;
}

const empty = addCanvas('empty-context');
empty.getContext('2d');

const clears = addCanvas('clears-only');
const clearsContext = clears.getContext('2d');
clearsContext.scale(2, 2);
clearsContext.clearRect(0, 0, 80, 45);
clearsContext.save();
clearsContext.translate(3, 4);
clearsContext.clearRect(0, 0, 80, 45);
clearsContext.restore();
clearsContext.setTransform(1, 0, 0, 1, 0, 0);

const clipOnly = addCanvas('clip-only');
const clipContext = clipOnly.getContext('2d');
clipContext.save();
clipContext.beginPath();
clipContext.rect(4, 4, 20, 20);
clipContext.clip();

const transferred = addCanvas('transferred-control');
const transferredOffscreen = transferred.transferControlToOffscreen();
let transferThrew = false;
try {
  transferred.getContext('2d');
} catch (error) {
  transferThrew = error.name === 'InvalidStateError';
}
transferredOffscreen.getContext('2d');
main.setAttribute('data-transfer-threw', String(transferThrew));

const second = addCanvas('second-context-type');
second.getContext('webgl');
const second2d = second.getContext('2d');
if (second2d) second2d.clearRect(0, 0, 160, 90);

const hitTest = addCanvas('hit-test');
const hitTestContext = hitTest.getContext('2d');
hitTestContext.beginPath();
hitTestContext.rect(4, 4, 20, 20);
hitTestContext.isPointInPath(5, 5);
"#,
    );
    let out = directory.path().join("transparent-frames.json");
    let report_path = directory.path().join("transparent-frames-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let model: Value = serde_json::from_slice(&fs::read(&out).expect("read")).expect("model");
    let root = &model["components"]
        .as_array()
        .expect("components")
        .iter()
        .find(|item| item["id"] == "src/routes/login.tsx#LoginCard")
        .expect("component")["root"];
    let props = |id: &str| &find_expanded_element(root, id).expect("element")["props"];
    assert_eq!(
        props("canvas-fixture")["data-transfer-threw"]["value"],
        "true"
    );

    for id in ["empty-context", "clears-only", "clip-only"] {
        assert_eq!(
            props(id)["data-dui-canvas-status"]["value"],
            "recorded",
            "{id}"
        );
    }
    assert_eq!(
        props("empty-context")["data-dui-canvas-frame"]["value"]["commands"],
        serde_json::json!([])
    );
    for id in ["clears-only", "clip-only"] {
        let commands = props(id)["data-dui-canvas-frame"]["value"]["commands"]
            .as_array()
            .expect("commands");
        assert!(!commands.is_empty(), "{id}");
        assert!(
            commands.iter().all(|command| matches!(
                command[0].as_str(),
                Some(
                    "beginPath"
                        | "clearRect"
                        | "clip"
                        | "rect"
                        | "restore"
                        | "save"
                        | "setTransform"
                )
            )),
            "{id}: {commands:?}"
        );
    }
    assert!(
        props("clip-only")["data-dui-canvas-frame"]["value"]["commands"]
            .as_array()
            .expect("commands")
            .iter()
            .any(|command| command[0] == "clip")
    );
    for id in ["transferred-control", "second-context-type"] {
        assert_eq!(
            props(id)["data-dui-canvas-status"]["value"],
            "unrenderable",
            "{id}"
        );
        assert!(props(id).get("data-dui-canvas-frame").is_none(), "{id}");
    }
    assert_eq!(
        props("transferred-control")["data-dui-canvas-frame-unavailable"]["value"],
        "control-transferred"
    );
    assert_eq!(
        props("second-context-type")["data-dui-canvas-frame-unavailable"]["value"],
        "unsupported-context-request"
    );
    assert_eq!(
        props("hit-test")["data-dui-canvas-status"]["value"],
        "unrenderable"
    );
    assert!(props("hit-test").get("data-dui-canvas-frame").is_none());
    assert_eq!(
        props("hit-test")["data-dui-canvas-frame-unavailable"]["value"],
        "unresolved-path-query"
    );

    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let canvases = report["canvases"].as_array().expect("canvases");
    let transferred_report = canvases
        .iter()
        .find(|canvas| canvas["controlTransferred"] == true)
        .expect("transferred canvas report");
    assert_eq!(
        transferred_report["frameUnavailable"],
        "control-transferred"
    );
    let second_report = canvases
        .iter()
        .find(|canvas| {
            canvas["unsupportedContextRequests"]
                .as_array()
                .is_some_and(|items| items.iter().any(|item| item == "webgl"))
        })
        .expect("second context report");
    assert_eq!(
        second_report["frameUnavailable"],
        "unsupported-context-request"
    );
    let hit_test_report = canvases
        .iter()
        .find(|canvas| canvas["calls"]["byMethod"]["isPointInPath"].is_number())
        .expect("hit-test canvas report");
    assert_eq!(hit_test_report["frameUnavailable"], "unresolved-path-query");
}

#[test]
fn canvas_frame_belongs_to_the_selected_time_checkpoint() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const canvas = document.createElement('canvas');
canvas.id = 'time-canvas';
main.appendChild(canvas);
document.getElementById('root').appendChild(main);
const ctx = canvas.getContext('2d');
ctx.fillStyle = '#c00000';
ctx.fillRect(0, 0, 20, 20);
setTimeout(() => {
  ctx.fillStyle = '#0000c0';
  ctx.clearRect(0, 0, 300, 150);
  ctx.fillRect(40, 40, 20, 20);
}, 3000);
"#,
    );
    for (time_ms, color, x) in [("500", "#c00000", 0.0), ("3000", "#0000c0", 40.0)] {
        let out = directory.path().join(format!("time-{time_ms}.json"));
        let report = directory.path().join(format!("time-{time_ms}-report.json"));
        let report_arg = report.to_string_lossy().into_owned();
        let (response, stderr) = run_expand(
            directory.path(),
            &out,
            &[
                "--execute",
                "--execute-time-ms",
                time_ms,
                "--execution-report",
                &report_arg,
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let model: Value = serde_json::from_slice(&fs::read(&out).expect("read")).expect("model");
        let root = &model["components"]
            .as_array()
            .expect("components")
            .iter()
            .find(|item| item["id"] == "src/routes/login.tsx#LoginCard")
            .expect("component")["root"];
        let canvas = find_expanded_element(root, "time-canvas").expect("canvas");
        let frame = &canvas["props"]["data-dui-canvas-frame"]["value"];
        assert_eq!(
            frame["commands"],
            serde_json::json!([
                ["set", "fillStyle", color],
                ["fillRect", x, if x == 0.0 { 0.0 } else { 40.0 }, 20.0, 20.0]
            ]),
            "time {time_ms}: {}",
            serde_json::to_string_pretty(frame).unwrap_or_default()
        );
        let report: Value =
            serde_json::from_slice(&fs::read(&report).expect("report")).expect("report json");
        let report_commands = report["canvases"][0]["frame"]["commands"]
            .as_array()
            .expect("report commands");
        assert_eq!(report_commands[0][2], color);
        assert_eq!(report_commands[1][1].as_f64(), Some(x));
    }
}

#[test]
fn canvas_chart_widget_keeps_card_title_legend_and_reports_unrenderable_with_size() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const card = document.createElement('section');
card.id = 'chart-card';
card.style.cssText = 'width: 480px; padding: 16px;';
main.appendChild(card);

const title = document.createElement('h2');
title.id = 'chart-title';
title.textContent = 'Quarterly Throughput';
card.appendChild(title);

const canvas = document.createElement('canvas');
canvas.id = 'metrics-canvas';
canvas.width = 420;
canvas.height = 180;
canvas.style.cssText = 'display: block; width: 420px; height: 180px;';
card.appendChild(canvas);

const legend = document.createElement('ul');
legend.id = 'chart-legend';
for (const label of ['Series A', 'Series B']) {
  const item = document.createElement('li');
  item.textContent = label;
  legend.appendChild(item);
}
card.appendChild(legend);

const summary = document.createElement('p');
summary.id = 'canvas-summary';
card.appendChild(summary);
document.getElementById('root').appendChild(main);

const ctx = canvas.getContext('2d', { alpha: true, willReadFrequently: true });
const unwrapped = ctx && ctx.length ? ctx[0] : ctx;
const sameContext = unwrapped && unwrapped.canvas === canvas && canvas.getContext('2d') === ctx;

let illegalCtorThrew = false;
try {
  new CanvasRenderingContext2D();
} catch (error) {
  illegalCtorThrew = error instanceof TypeError;
}

const initialDefaults = [
  ctx instanceof CanvasRenderingContext2D,
  Object.prototype.toString.call(ctx) === '[object CanvasRenderingContext2D]',
  ctx.length === undefined,
  sameContext,
  illegalCtorThrew,
  ctx.fillStyle === '#000000',
  ctx.strokeStyle === '#000000',
  ctx.font === '10px sans-serif',
  ctx.lineWidth === 1,
  ctx.globalAlpha === 1,
  ctx.getContextAttributes().willReadFrequently === true,
  ctx.isContextLost() === false,
];

ctx.save();
ctx.fillStyle = '#2563eb';
ctx.lineWidth = 3;
ctx.font = 'bold 14px/1.4 sans-serif';
ctx.globalAlpha = 0.75;
ctx.setLineDash([4, 2, 1]);
ctx.translate(12, 8);
ctx.scale(2, 2);
const dashDuring = ctx.getLineDash().join(',');
const matrixDuring = ctx.getTransform();
const metrics = ctx.measureText('Q1');
const gradient = ctx.createLinearGradient(0, 0, 420, 0);
gradient.addColorStop(0, '#2563eb');
gradient.addColorStop(1, '#10b981');
ctx.fillStyle = gradient;
ctx.clearRect(0, 0, 420, 180);
ctx.beginPath();
ctx.moveTo(0, 140);
ctx.lineTo(420, 140);
ctx.stroke();
ctx.fillRect(20, 40, 60, 100);
ctx.fillText('Q1', 20, 160);
const pixels = ctx.getImageData(0, 0, 4, 3);
ctx.restore();

const restoredMatrix = ctx.getTransform();
const stateChecks = [
  dashDuring === '4,2,1,4,2,1',
  matrixDuring.a === 2 && matrixDuring.d === 2 && matrixDuring.e === 12 && matrixDuring.f === 8,
  Number.isFinite(metrics.width) && metrics.width > 0,
  pixels.width === 4 && pixels.height === 3 && pixels.data.length === 48 && pixels.data.every((b) => b === 0),
  ctx.fillStyle === '#000000',
  ctx.lineWidth === 1,
  ctx.font === '10px sans-serif',
  ctx.globalAlpha === 1,
  ctx.getLineDash().length === 0,
  restoredMatrix.isIdentity === true,
];

const dataUrl = canvas.toDataURL('image/png');
const offscreen = new OffscreenCanvas(120, 60);
const offCtx = offscreen.getContext('2d');
offCtx.fillRect(0, 0, 120, 60);

canvas.toBlob(async (blob) => {
  const offBlob = await offscreen.convertToBlob({ type: 'image/png' });
  const exportChecks = [
    dataUrl.startsWith('data:image/png;base64,'),
    blob instanceof Blob && blob.type === 'image/png' && blob.size > 0,
    offCtx instanceof OffscreenCanvasRenderingContext2D,
    offBlob instanceof Blob && offBlob.type === 'image/png' && offBlob.size > 0,
  ];
  summary.textContent = `defaults=${initialDefaults.every(Boolean)} state=${stateChecks.every(Boolean)} exports=${exportChecks.every(Boolean)}`;
}, 'image/png');
"#,
    );

    let out = directory.path().join("canvas-card.json");
    let report_path = directory.path().join("canvas-card-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let expanded_text = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(
            &expanded_text,
            "src/routes/login.tsx#LoginCard",
            "chart-title"
        )
        .as_deref(),
        Some("Quarterly Throughput")
    );
    assert_eq!(
        expanded_text_by_id(
            &expanded_text,
            "src/routes/login.tsx#LoginCard",
            "canvas-summary"
        )
        .as_deref(),
        Some("defaults=true state=true exports=true")
    );
    assert!(expanded_text.contains("Series A"), "{expanded_text}");
    assert!(expanded_text.contains("Series B"), "{expanded_text}");

    let expanded: Value = serde_json::from_str(&expanded_text).expect("expanded json value");
    let component = expanded["components"]
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .find(|entry| entry["id"] == "src/routes/login.tsx#LoginCard")
        })
        .expect("LoginCard component");
    let canvas_node =
        find_expanded_element(&component["root"], "metrics-canvas").expect("canvas element");
    assert_eq!(
        canvas_node["props"]["data-dui-canvas-status"]["value"],
        "unrenderable"
    );
    assert_eq!(
        canvas_node["props"]["data-dui-canvas-reason"]["value"],
        "canvas drawing not rasterized"
    );
    assert_eq!(
        canvas_node["props"]["data-dui-canvas-context"]["value"],
        "2d"
    );
    assert_eq!(
        canvas_node["props"]["data-dui-canvas-width"]["value"],
        "420"
    );
    assert_eq!(
        canvas_node["props"]["data-dui-canvas-height"]["value"],
        "180"
    );
    let diagnostics = expanded["diagnostics"].as_array().expect("diagnostics");
    assert!(
        diagnostics.iter().any(|entry| {
            entry["code"] == "unrenderable-canvas"
                && entry["message"].as_str().is_some_and(|message| {
                    message.contains("unrenderable (canvas drawing not rasterized)")
                        && message.contains("420x180")
                })
        }),
        "expected unrenderable-canvas diagnostic with laid-out size: {diagnostics:?}"
    );

    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["settled"], true);
    assert_eq!(report["errors"], serde_json::json!([]));
    let canvases = report["canvases"].as_array().expect("canvases array");
    assert_eq!(canvases.len(), 2, "{canvases:?}");
    let dom_canvas = &canvases[0];
    assert_eq!(dom_canvas["kind"], "html-canvas");
    assert_eq!(dom_canvas["status"], "unrenderable");
    assert_eq!(dom_canvas["reason"], "canvas drawing not rasterized");
    assert_eq!(dom_canvas["laidOutSize"]["width"], 420.0);
    assert_eq!(dom_canvas["laidOutSize"]["height"], 180.0);
    assert_eq!(dom_canvas["contextType"], "2d");
    assert!(
        dom_canvas["calls"]["total"].as_u64().unwrap_or(0) >= 15,
        "{dom_canvas}"
    );
    assert!(
        dom_canvas["calls"]["byKind"]["draw"].as_u64().unwrap_or(0) >= 3,
        "{dom_canvas}"
    );
    assert_eq!(dom_canvas["calls"]["byMethod"]["fillRect"], 1);
    assert_eq!(dom_canvas["calls"]["byMethod"]["save"], 1);
    assert_eq!(dom_canvas["calls"]["byMethod"]["restore"], 1);
    assert_eq!(dom_canvas["textMetrics"]["deterministic"], 1);
    assert_eq!(dom_canvas["textMetrics"]["unresolved"], 0);
    assert_eq!(
        dom_canvas["exports"],
        serde_json::json!([
            {"method": "toDataURL", "type": "image/png", "empty": true},
            {"method": "toBlob", "type": "image/png", "empty": true}
        ])
    );

    let offscreen_canvas = &canvases[1];
    assert_eq!(offscreen_canvas["kind"], "offscreen-canvas");
    assert_eq!(offscreen_canvas["status"], "unrenderable");
    assert_eq!(offscreen_canvas["calls"]["byMethod"]["fillRect"], 1);
    assert_eq!(
        offscreen_canvas["exports"],
        serde_json::json!([
            {"method": "convertToBlob", "type": "image/png", "empty": true}
        ])
    );
}

#[test]
fn canvas_zoom_layout_evidence_stays_unscaled_for_css_fallback() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const canvas = document.createElement('canvas');
canvas.id = 'zoomed-canvas';
canvas.width = 100;
canvas.height = 50;
canvas.style.zoom = '2';
root.appendChild(canvas);
document.body.appendChild(root);
canvas.getContext('2d');
"#,
    );
    let out = directory.path().join("canvas-zoom.json");
    let report_path = directory.path().join("canvas-zoom-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded: Value = serde_json::from_str(&fs::read_to_string(&out).expect("expanded json"))
        .expect("expanded json value");
    let component = expanded["components"]
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .find(|entry| entry["id"] == "src/routes/login.tsx#LoginCard")
        })
        .expect("LoginCard component");
    let canvas = find_expanded_element(&component["root"], "zoomed-canvas").expect("canvas");
    assert_eq!(
        canvas["props"]["data-dui-canvas-width"]["value"], "100",
        "the CSS fallback length must be unscaled so native zoom does not apply twice: {canvas}"
    );
    assert_eq!(canvas["props"]["data-dui-canvas-height"]["value"], "50");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let canvases = report["canvases"].as_array().expect("canvases");
    assert_eq!(canvases[0]["laidOutSize"]["width"], 200.0);
    assert_eq!(canvases[0]["laidOutSize"]["height"], 100.0);
}

#[test]
fn canvas_unsupported_webgl_stays_null_and_unresolved_measure_text_is_marked() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const card = document.createElement('section');
card.id = 'probe-card';
main.appendChild(card);

const glCanvas = document.createElement('canvas');
glCanvas.id = 'gl-canvas';
glCanvas.width = 320;
glCanvas.height = 160;
card.appendChild(glCanvas);

const textCanvas = document.createElement('canvas');
textCanvas.id = 'text-canvas';
textCanvas.width = 240;
textCanvas.height = 80;
card.appendChild(textCanvas);

const status = document.createElement('p');
status.id = 'probe-status';
card.appendChild(status);
document.getElementById('root').appendChild(main);

const webgl = glCanvas.getContext('webgl');
const webgl2 = glCanvas.getContext('webgl2');

const ctx2d = textCanvas.getContext('2d');
ctx2d.font = 'caption';
const unresolvedMetrics = ctx2d.measureText('Axis Label');

status.textContent = `gl=${webgl === null} gl2=${webgl2 === null} unresolved=${Number.isNaN(unresolvedMetrics.width)}`;
"#,
    );

    let out = directory.path().join("canvas-webgl.json");
    let report_path = directory.path().join("canvas-webgl-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let expanded_text = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(
            &expanded_text,
            "src/routes/login.tsx#LoginCard",
            "probe-status"
        )
        .as_deref(),
        Some("gl=true gl2=true unresolved=true")
    );

    let expanded: Value = serde_json::from_str(&expanded_text).expect("expanded json value");
    let component = expanded["components"]
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .find(|entry| entry["id"] == "src/routes/login.tsx#LoginCard")
        })
        .expect("LoginCard component");
    let gl_node = find_expanded_element(&component["root"], "gl-canvas").expect("gl canvas");
    assert_eq!(
        gl_node["props"]["data-dui-canvas-status"]["value"],
        "unrenderable"
    );
    assert_eq!(
        gl_node["props"]["data-dui-canvas-unsupported-contexts"]["value"],
        "webgl,webgl2"
    );
    assert_eq!(gl_node["props"]["data-dui-canvas-width"]["value"], "320");
    assert_eq!(gl_node["props"]["data-dui-canvas-height"]["value"], "160");

    let text_node = find_expanded_element(&component["root"], "text-canvas").expect("text canvas");
    assert_eq!(
        text_node["props"]["data-dui-measurement"]["value"],
        "unresolved"
    );
    assert_eq!(
        text_node["props"]["data-dui-measurement-reads"]["value"],
        "CanvasRenderingContext2D.measureText"
    );

    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let canvases = report["canvases"].as_array().expect("canvases");
    assert_eq!(canvases.len(), 2);
    assert_eq!(canvases[0]["contextType"], Value::Null);
    assert_eq!(
        canvases[0]["unsupportedContextRequests"],
        serde_json::json!(["webgl", "webgl2"])
    );
    assert_eq!(canvases[0]["laidOutSize"]["width"], 320.0);
    assert_eq!(canvases[0]["laidOutSize"]["height"], 160.0);

    assert_eq!(canvases[1]["contextType"], "2d");
    assert_eq!(canvases[1]["textMetrics"]["unresolved"], 1);
    assert_eq!(canvases[1]["textMetrics"]["deterministic"], 0);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("measurement reads");
    assert!(
        reads.iter().any(|entry| {
            entry["api"] == "CanvasRenderingContext2D.measureText" && entry["status"] == "unknown"
        }),
        "expected unresolved measureText read in {reads:?}"
    );
}

#[test]
fn browserless_expand_cli_models_visibility_and_records_unmodeled_winners() {
    let temp = tempfile::tempdir().expect("tempdir");
    let dir = temp.path();
    fs::write(
        dir.join("styles.css"),
        r#"
.hidden-box { visibility: hidden; }
.hidden-box .shown-child { visibility: visible; }
.interactive-btn { cursor: pointer; user-select: none; }
.filtered-card { filter: blur(2px); }
"#,
    )
    .expect("write css");
    fs::write(
        dir.join("index.html"),
        r#"<!doctype html>
<html>
  <head><link rel="stylesheet" href="styles.css"></head>
  <body>
    <div id="hidden-box" class="hidden-box">
      <span id="inherited-hidden">Hidden text</span>
      <span id="shown-child" class="shown-child">Shown text</span>
    </div>
    <button id="interactive-btn" class="interactive-btn">Press</button>
    <div id="filtered-card" class="filtered-card">Blurred</div>
  </body>
</html>
"#,
    )
    .expect("write html");

    let fake_home = dir.join("home");
    fs::create_dir_all(&fake_home).expect("fake home");
    let map_out = Command::new(env!("CARGO_BIN_EXE_dui"))
        .env("HOME", &fake_home)
        .arg("map")
        .arg(dir)
        .output()
        .expect("dui map runs");
    assert!(
        map_out.status.success(),
        "dui map failed: stdout={} stderr={}",
        String::from_utf8_lossy(&map_out.stdout),
        String::from_utf8_lossy(&map_out.stderr)
    );
    let map_report: Value = serde_json::from_slice(&map_out.stdout).expect("map json");
    let run_dir = Path::new(map_report["output"].as_str().expect("map output dir"));

    let out = dir.join("expanded.json");
    let expand_out = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg("expand")
        .arg(run_dir.join("source-model.json"))
        .arg("--component")
        .arg("index.html#document")
        .arg("--width")
        .arg("1280")
        .arg("--height")
        .arg("800")
        .arg("--out")
        .arg(&out)
        .output()
        .expect("dui expand runs");
    assert!(
        expand_out.status.success(),
        "dui expand failed: {}",
        String::from_utf8_lossy(&expand_out.stderr)
    );
    let expanded: Value =
        serde_json::from_str(&fs::read_to_string(&out).expect("read expanded")).expect("json");

    fn find_by_html_id<'a>(node: &'a Value, id: &str) -> Option<&'a Value> {
        if node.get("kind").and_then(Value::as_str) == Some("element")
            && node
                .get("props")
                .and_then(|p| p.get("id"))
                .and_then(|v| v.get("value"))
                .and_then(Value::as_str)
                == Some(id)
        {
            return Some(node);
        }
        for child in node
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(found) = find_by_html_id(child, id) {
                return Some(found);
            }
        }
        None
    }

    let root = &expanded["components"][0]["root"];
    let hidden_box = find_by_html_id(root, "hidden-box").expect("hidden-box");
    let inherited_hidden = find_by_html_id(root, "inherited-hidden").expect("inherited-hidden");
    let shown_child = find_by_html_id(root, "shown-child").expect("shown-child");
    let interactive_btn = find_by_html_id(root, "interactive-btn").expect("interactive-btn");
    let filtered_card = find_by_html_id(root, "filtered-card").expect("filtered-card");

    fn vis(el: &Value) -> Option<&str> {
        el["style"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|d| d["property"] == "visibility")
            .and_then(|d| d["value"]["value"].as_str())
    }
    assert_eq!(vis(hidden_box), Some("hidden"));
    assert_eq!(vis(inherited_hidden), Some("hidden"));
    assert_eq!(vis(shown_child), Some("visible"));

    let btn_unmodeled = interactive_btn["unmodeledStyle"]
        .as_array()
        .expect("interactive-btn unmodeledStyle");
    assert!(
        btn_unmodeled
            .iter()
            .any(|u| u["cssProperty"] == "cursor" && u["affectsPaint"] == false)
    );
    assert!(
        interactive_btn
            .get("unresolvedStyle")
            .and_then(Value::as_array)
            .is_none_or(|a| a.is_empty()),
        "interaction-only properties must not degrade: {interactive_btn}"
    );

    let card_unmodeled = filtered_card["unmodeledStyle"]
        .as_array()
        .expect("filtered-card unmodeledStyle");
    assert!(
        card_unmodeled
            .iter()
            .any(|u| u["cssProperty"] == "filter" && u["affectsPaint"] == true)
    );
    let card_unresolved = filtered_card["unresolvedStyle"]
        .as_array()
        .expect("filtered-card unresolvedStyle");
    assert!(
        card_unresolved
            .iter()
            .any(|u| u["reason"] == "unmodeled property filter"),
        "filter must degrade unresolvedStyle: {filtered_card}"
    );
}

fn seed_remote_cache(cache: &Path, url: &str, content_type: &str, body: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let sha256 = format!("{:x}", Sha256::digest(body));
    // A font fetch is CORS-mode, so a font URL seeds the response to a request carrying
    // the document origin; offline replay finds it under the CORS cache key.
    let font_url = [".ttf", ".otf", ".woff", ".woff2"]
        .iter()
        .any(|ext| url.ends_with(ext));
    dui_built_css::remote::store(
        cache,
        &dui_built_css::remote::RemoteResource {
            url: url.to_owned(),
            final_url: url.to_owned(),
            status: 200,
            content_type: Some(content_type.to_owned()),
            access_control_allow_origin: Some("*".to_owned()),
            request_origin: font_url.then(|| dui_built_css::remote::DOCUMENT_ORIGIN.to_owned()),
            sha256: sha256.clone(),
            bytes: body.to_vec(),
            fetched_at: "2026-12-08T00:00:00Z".to_owned(),
            replayed: false,
        },
    )
    .expect("seed remote cache");
    sha256
}

fn generated_sfnt(advance: u16) -> Vec<u8> {
    let mut cmap = vec![0, 0, 0, 1, 0, 3, 0, 1, 0, 0, 0, 12, 0, 0, 1, 6, 0, 0];
    cmap.extend((0..256).map(|v| u8::from((32..127).contains(&v))));
    let [high, low] = advance.to_be_bytes();
    let mut head = vec![0; 54];
    head[18..20].copy_from_slice(&1000u16.to_be_bytes());
    let mut hhea = vec![0; 36];
    hhea[35] = 2;
    let tables = [
        (b"cmap", cmap),
        (b"head", head),
        (b"hhea", hhea),
        (b"hmtx", vec![0, 0, 0, 0, high, low, 0, 0]),
        (b"maxp", vec![0, 0, 80, 0, 0, 2]),
    ];
    let mut data = vec![0; 12 + 16 * tables.len()];
    data[1] = 1;
    data[5] = tables.len() as u8;
    for (i, (tag, table)) in tables.into_iter().enumerate() {
        let start = 12 + 16 * i;
        let offset = data.len() as u32;
        data[start..start + 4].copy_from_slice(tag);
        data[start + 8..start + 12].copy_from_slice(&offset.to_be_bytes());
        data[start + 12..start + 16].copy_from_slice(&(table.len() as u32).to_be_bytes());
        data.extend(table);
    }
    data
}

/// `dui expand --execute --offline` with `DUI_REMOTE_CACHE` pointing at `cache`: remote
/// stylesheets and fonts come only from the seeded cache, never from the network.
fn run_expand_offline(root: &Path, out: &Path, cache: &Path, extra: &[&str]) -> (Value, String) {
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

const REMOTE_SHEET: &str = "https://styles.example.test/remote.css";
const REMOTE_FONT: &str = "https://styles.example.test/files/remote.woff2";
const LINKED_REMOTE_FONT: &str = "https://cdn.example.test/fonts/linked.ttf";
const INLINE_REMOTE_FONT: &str = "https://cdn.example.test/fonts/inline.ttf";

fn write_remote_stylesheet_fixture(root: &Path) {
    write_fixture(root, &runtime_target_script(""));
    fs::write(
        root.join("project/dist/assets/first.css"),
        ".runtime-order-target { font-size: 11px; }",
    )
    .expect("first css");
    insert_head_fixture_markup(
        root,
        &format!(
            r#"<link rel="stylesheet" href="/assets/first.css"><link rel="stylesheet" href="{REMOTE_SHEET}">"#
        ),
    );
}

fn diagnostics_with_code(model: &Value, code: &str) -> Vec<String> {
    model["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|diagnostic| diagnostic["code"] == code)
        .filter_map(|diagnostic| diagnostic["message"].as_str().map(str::to_owned))
        .collect()
}

fn insert_fixture_font_faces(root: &Path) {
    let model_path = root.join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("source model")).expect("model json");
    let location =
        serde_json::json!({"file":"src/routes/login.tsx","line":1,"column":1,"start":0,"end":1});
    let face = |family: &str, stylesheet: &str, stylesheet_sha256: Option<&str>| {
        serde_json::json!({
            "id": format!("{stylesheet}#font-face-0"),
            "family": family,
            "stylesheet": stylesheet,
            "stylesheetSha256": stylesheet_sha256,
            "sources": [{
                "kind":"external",
                "url": format!("https://fonts.example.test/{}.woff2", family.replace(' ', "-")),
                "format":"woff2"
            }],
            "origin":"syntax",
            "location": location,
        })
    };
    model["documentStyle"] = serde_json::json!({
        "fontFaces": [
            face("Screen Evidence", "dist/assets/print-load.css", None),
            face("Print Only Evidence", "dist/assets/print-plain.css", None),
            face(
                "Unknown Sheet Evidence",
                "https://styles.example.invalid/unknown.css",
                Some("1".repeat(64).as_str()),
            ),
        ]
    });
    fs::write(model_path, serde_json::to_vec(&model).expect("model json"))
        .expect("source model with font faces");
}

#[test]
fn stylesheet_load_outcomes_determine_screen_font_evidence() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_remote_stylesheet_fixture(directory.path());
    insert_fixture_font_faces(directory.path());
    fs::write(
        directory.path().join("project/dist/assets/print-load.css"),
        "@font-face{font-family:Screen Evidence;src:url(https://fonts.example.test/screen.woff2)}",
    )
    .expect("print load sheet");
    fs::write(
        directory.path().join("project/dist/assets/print-plain.css"),
        "@font-face{font-family:Print Only Evidence;src:url(https://fonts.example.test/print.woff2)}",
    )
    .expect("print plain sheet");
    insert_head_fixture_markup(
        directory.path(),
        r#"<link rel="stylesheet" href="/assets/print-load.css" media="print" onload="this.onload=null;this.removeAttribute('media')"><link rel="stylesheet" href="/assets/print-plain.css" media="print"><link rel="stylesheet" href="https://styles.example.invalid/unknown.css">"#,
    );
    let cache = directory.path().join("empty-remote-cache");
    fs::create_dir_all(cache.join("entries")).expect("cache entries");
    fs::create_dir_all(cache.join("blobs")).expect("cache blobs");
    let out = directory.path().join("out/font-evidence.json");
    let (response, stderr) = run_expand_offline(directory.path(), &out, &cache, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let faces = model["documentStyle"]["fontFaces"]
        .as_array()
        .expect("font faces");
    let status = |family: &str| {
        faces
            .iter()
            .find(|face| face["family"] == family)
            .map(|face| {
                face["screenEvidence"]["status"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned()
            })
    };
    assert_eq!(
        status("Screen Evidence"),
        Some("applies".to_owned()),
        "{faces:?}"
    );
    assert_eq!(
        status("Print Only Evidence"),
        Some("does-not-apply".to_owned()),
        "{faces:?}"
    );
    assert_eq!(
        status("Unknown Sheet Evidence"),
        Some("unknown".to_owned()),
        "{faces:?}"
    );
    assert!(
        !diagnostics_with_code(&model, "screen-font-evidence-unknown").is_empty(),
        "unknown evidence is diagnosed: {}",
        model["diagnostics"]
    );
}

#[test]
fn remote_stylesheet_replays_from_the_cache_with_provenance_and_font_copies() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_remote_stylesheet_fixture(directory.path());
    let cache = directory.path().join("remote-cache");
    let sheet = format!(
        ".runtime-order-target {{ font-size: 31px; }}\n@font-face {{ font-family: Remote; src: url(files/remote.woff2) format(\"woff2\"); }}"
    );
    let sheet_sha = seed_remote_cache(
        &cache,
        REMOTE_SHEET,
        "text/css; charset=utf-8",
        sheet.as_bytes(),
    );
    let font = [b"wOF2".as_slice(), &[7u8; 64]].concat();
    let font_sha = seed_remote_cache(&cache, REMOTE_FONT, "font/woff2", &font);
    let out = directory.path().join("out/remote-sheet.json");
    let cascade = directory.path().join("remote-cascade.json");
    let (response, stderr) = run_expand_offline(
        directory.path(),
        &out,
        &cache,
        &[
            "--cascade-report",
            cascade.to_str().expect("utf-8 cascade path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    // The remote sheet is read and wins as the later sheet.
    assert_eq!(runtime_order_font_size(&out), Some(31.0));
    let report: Value =
        serde_json::from_slice(&fs::read(&cascade).expect("cascade report")).expect("cascade json");
    assert!(
        !report["rows"].to_string().contains("unreadable stylesheet"),
        "a read remote sheet is not an unknown sheet"
    );
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let resources = model["executedDocument"]["remoteResources"]
        .as_array()
        .expect("remote resource provenance");
    let summary: Vec<(String, String, String)> = resources
        .iter()
        .map(|resource| {
            (
                resource["url"].as_str().unwrap_or_default().to_owned(),
                resource["kind"].as_str().unwrap_or_default().to_owned(),
                resource["sha256"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (REMOTE_FONT.to_owned(), "font".to_owned(), font_sha.clone()),
            (
                REMOTE_SHEET.to_owned(),
                "stylesheet".to_owned(),
                sheet_sha.clone()
            ),
        ]
    );
    assert_eq!(resources[1]["fetchedAt"], "2026-12-08T00:00:00Z");
    assert_eq!(resources[1]["contentType"], "text/css; charset=utf-8");
    // The renderer's copies sit beside the expanded model, verified by hash.
    for (sha, bytes) in [(&sheet_sha, sheet.as_bytes()), (&font_sha, font.as_slice())] {
        assert_eq!(
            fs::read(directory.path().join("out").join(format!("remote-{sha}")))
                .expect("materialized remote copy"),
            bytes
        );
    }
    assert_eq!(response["unknownSheetCount"], 0, "{response}");
    assert_eq!(response["materializedRemoteResources"], 2, "{response}");
    assert!(diagnostics_with_code(&model, "remote-resource-unavailable").is_empty());
}

#[test]
fn offline_remote_stylesheet_without_a_cache_entry_stays_unknown_with_its_reason() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_remote_stylesheet_fixture(directory.path());
    let cache = directory.path().join("empty-cache");
    let out = directory.path().join("offline-sheet.json");
    let (response, stderr) = run_expand_offline(directory.path(), &out, &cache, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["unknownSheetCount"], 1, "{response}");
    // The unread sheet could override the local winner, so it is not proven.
    assert_eq!(runtime_order_font_size(&out), None);
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let unavailable = diagnostics_with_code(&model, "remote-resource-unavailable");
    assert!(
        unavailable
            .iter()
            .any(|message| message.starts_with(REMOTE_SHEET) && message.contains("offline")),
        "{unavailable:?}"
    );
    assert!(model["executedDocument"]["remoteResources"].is_null());
    assert!(
        model["builtCssCascade"]["unknownSheets"]
            .to_string()
            .contains("offline"),
        "the unknown sheet keeps the offline reason: {}",
        model["builtCssCascade"]["unknownSheets"]
    );
}

#[test]
fn same_origin_and_inline_remote_fonts_replay_bind_and_measure_offline() {
    use sha2::{Digest, Sha256};
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    let linked_css = format!(
        "@font-face{{font-family:\"Linked Remote\";src:url(\"{LINKED_REMOTE_FONT}\") format(\"truetype\")}}\n.linked-remote{{font-family:\"Linked Remote\",sans-serif;font-size:10px}}"
    );
    let inline_css = format!(
        "@font-face{{font-family:\"Inline Remote\";src:url(\"{INLINE_REMOTE_FONT}\") format(\"truetype\")}}\n.inline-remote{{font-family:\"Inline Remote\",sans-serif;font-size:10px}}"
    );
    write_fixture(
        root,
        &runtime_style_script(
            r#"
const target = document.createElement('div');
const linked = document.createElement('span');
linked.setAttribute('class', 'linked-remote');
linked.textContent = 'linked remote text';
const inline = document.createElement('span');
inline.setAttribute('class', 'inline-remote');
inline.textContent = 'inline remote text';
target.appendChild(linked);
target.appendChild(inline);
window.__duiTarget = target;
"#,
        ),
    );
    fs::write(root.join("project/dist/assets/linked.css"), &linked_css).expect("linked css");
    insert_head_fixture_markup(
        root,
        &format!(
            "<link rel=\"stylesheet\" href=\"/assets/linked.css\"><style>{inline_css}</style>"
        ),
    );

    let cache = root.join("remote-cache");
    let linked_font = generated_sfnt(300);
    let inline_font = generated_sfnt(400);
    let linked_sha = seed_remote_cache(&cache, LINKED_REMOTE_FONT, "font/ttf", &linked_font);
    let inline_sha = seed_remote_cache(&cache, INLINE_REMOTE_FONT, "font/ttf", &inline_font);
    let linked_sheet_sha = format!("{:x}", Sha256::digest(linked_css.as_bytes()));
    let inline_sheet_sha = format!("{:x}", Sha256::digest(inline_css.as_bytes()));
    let model_path = root.join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("source model")).expect("model json");
    let location =
        serde_json::json!({"file":"src/routes/login.tsx","line":1,"column":1,"start":0,"end":1});
    let face = |family: &str,
                url: &str,
                stylesheet: &str,
                stylesheet_sha: &str,
                sha256: &str,
                bytes: usize| {
        serde_json::json!({
            "id": format!("{stylesheet}#font-face-0"),
            "family": family,
            "stylesheet": stylesheet,
            "stylesheetSha256": stylesheet_sha,
            "sources": [{
                "kind":"external",
                "url": url,
                "format":"truetype",
                "asset": format!("asset-{sha256}.ttf"),
                "sha256": sha256,
                "bytes": bytes,
                "retrievedUrl": url
            }],
            "origin":"syntax",
            "location": location,
        })
    };
    model["documentStyle"] = serde_json::json!({
        "fontFaces": [
            face(
                "Linked Remote",
                LINKED_REMOTE_FONT,
                "dist/assets/linked.css",
                &linked_sheet_sha,
                &linked_sha,
                linked_font.len(),
            ),
            face(
                "Inline Remote",
                INLINE_REMOTE_FONT,
                "inline",
                &inline_sheet_sha,
                &inline_sha,
                inline_font.len(),
            ),
        ]
    });
    fs::write(&model_path, serde_json::to_vec(&model).expect("model json"))
        .expect("source model with font faces");

    let out = root.join("same-output/expanded.json");
    let (response, stderr) = run_expand_offline(root, &out, &cache, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let expanded = read_expanded(&out);
    let resources = expanded["executedDocument"]["remoteResources"]
        .as_array()
        .expect("remote resources");
    for (url, sha) in [
        (LINKED_REMOTE_FONT, &linked_sha),
        (INLINE_REMOTE_FONT, &inline_sha),
    ] {
        assert!(
            resources.iter().any(|resource| {
                resource["kind"] == "font"
                    && resource["url"] == url
                    && resource["sha256"] == sha.as_str()
                    && resource["finalUrl"] == url
            }),
            "missing provenance for {url}: {resources:?}"
        );
    }
    assert!(
        diagnostics_with_code(&expanded, "remote-resource-unavailable").is_empty(),
        "{}",
        expanded["diagnostics"]
    );
    for (family, sha, bytes) in [
        ("Linked Remote", &linked_sha, linked_font.len()),
        ("Inline Remote", &inline_sha, inline_font.len()),
    ] {
        let face = expanded["documentStyle"]["fontFaces"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|face| face["family"] == family)
            .expect("font face");
        assert_eq!(face["screenEvidence"]["status"], "applies", "{face}");
        assert_eq!(face["sources"][0]["sha256"], sha.as_str(), "{face}");
        assert_eq!(face["sources"][0]["bytes"], bytes as u64, "{face}");
        assert_eq!(
            face["sources"][0]["retrievedUrl"],
            face["sources"][0]["url"]
        );
        let asset = face["sources"][0]["asset"].as_str().expect("asset");
        let expected: &[u8] = if family == "Linked Remote" {
            &linked_font
        } else {
            &inline_font
        };
        assert_eq!(
            fs::read(out.parent().expect("output directory").join(asset))
                .expect("materialized font")
                .as_slice(),
            expected
        );
    }

    let tree = root.join("same-output/tree.json");
    let layout = Command::new(env!("CARGO_BIN_EXE_dui"))
        .env("DUI_REMOTE_CACHE", &cache)
        .arg("layout-boxes")
        .arg(&out)
        .arg("--component")
        .arg("src/routes/login.tsx#LoginCard")
        .arg("--tree-out")
        .arg(&tree)
        .output()
        .expect("layout boxes runs");
    assert!(
        layout.status.success(),
        "layout failed: {}",
        String::from_utf8_lossy(&layout.stderr)
    );
    let layout: Value = serde_json::from_slice(&layout.stdout).expect("layout json");
    assert!(
        layout["fontAdvances"]["archivedRuns"]
            .as_u64()
            .is_some_and(|count| count > 0),
        "{layout}"
    );
    assert!(
        layout["fontAdvances"]["estimatedByReason"]
            .get("unavailable-asset")
            .is_none(),
        "{layout}"
    );
}

#[test]
fn remote_non_css_response_is_refused_as_a_stylesheet() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_remote_stylesheet_fixture(directory.path());
    let cache = directory.path().join("remote-cache");
    seed_remote_cache(
        &cache,
        REMOTE_SHEET,
        "text/plain",
        b".runtime-order-target { font-size: 31px; }",
    );
    let out = directory.path().join("refused-remote.json");
    let (response, stderr) = run_expand_offline(directory.path(), &out, &cache, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    // A cross-origin text/plain response is never a stylesheet, in any document mode.
    assert_eq!(runtime_order_font_size(&out), Some(11.0));
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let failed = diagnostics_with_code(&model, "stylesheet-load-failed");
    assert!(
        failed
            .iter()
            .any(|message| message.contains(REMOTE_SHEET) && message.contains("not text/css")),
        "{failed:?}"
    );
}

#[test]
fn executed_image_bytes_come_from_the_served_build_output_through_the_document_base() {
    let directory = tempfile::tempdir().expect("tempdir");
    let image = "const picture = document.createElement('img');\npicture.setAttribute('src', 'pic.gif');\npicture.setAttribute('alt', 'served');\nmount.appendChild(picture);";
    write_html_entry_execution_fixture(directory.path(), &html_entry_target_script(image));
    let dist = directory.path().join("html-entry-project/dist");
    fs::write(
        dist.join("index.html"),
        r#"<!doctype html><html lang="en"><head><title>Built document</title><base href="/assets/"><link rel="stylesheet" href="/assets/app.css"><script type="module" src="/assets/app.js"></script></head><body><div id="root"></div></body></html>"#,
    )
    .expect("built document with a base URL");
    // A 3x2 GIF header. It exists only in the served build output, so the relative `src`
    // resolves to it only through the document's `<base href>`.
    fs::write(
        dist.join("assets/pic.gif"),
        b"GIF89a\x03\x00\x02\x00\x00\x00\x00;",
    )
    .expect("served image");
    let out = directory.path().join("served-image.json");
    let (response, stderr) = run_html_entry_expand(directory.path(), &out);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let root = expanded_root(&out, "index.html#document");
    let image = find_element_by_tag(&root, "img").expect("executed image");
    let props = &image["props"];
    assert_eq!(props["src"]["value"], "pic.gif", "{image}");
    assert_eq!(
        props["data-dui-image-path"]["value"], "/assets/pic.gif",
        "{image}"
    );
    let asset = props["assetSrc"]["value"].as_str().unwrap_or_default();
    assert!(
        asset.starts_with("asset-") && asset.ends_with(".gif"),
        "the served bytes are materialized: {image}"
    );
    assert!(out.with_file_name(asset).is_file(), "{asset}");
    assert_eq!(props["intrinsicWidth"]["value"], 3, "{image}");
    assert_eq!(props["intrinsicHeight"]["value"], 2, "{image}");
}

const REMOTE_RUNTIME_PRIMARY: &str = "https://cdn.example.test/runtime-primary.json";
const REMOTE_RUNTIME_FALLBACK: &str = "https://cdn.example.test/runtime-fallback.json";
const RUNTIME_REMOTE_FONTFACE: &str = "https://cdn.example.test/runtime-fontface.ttf";
const RUNTIME_MISSING_FONTFACE: &str = "https://cdn.example.test/runtime-fontface-missing.ttf";

fn runtime_remote_fallback_script() -> String {
    r#"
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.textContent = 'runtime remote fixture';
document.body.appendChild(main);
let primarySettled = false;
fetch('__PRIMARY__').then((response) => response.json()).then(() => {
  primarySettled = true;
  main.setAttribute('data-primary', 'loaded');
}).catch(() => {});
setTimeout(() => {
  if (!primarySettled) fetch('__FALLBACK__').then((response) => response.json()).catch(() => {});
}, 0);
"#
    .replace("__PRIMARY__", REMOTE_RUNTIME_PRIMARY)
    .replace("__FALLBACK__", REMOTE_RUNTIME_FALLBACK)
}

fn run_expand_offline_with_home(
    root: &Path,
    out: &Path,
    cache: &Path,
    home: &Path,
    extra: &[&str],
) -> (Value, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .env("DUI_REMOTE_CACHE", cache)
        .env("HOME", home)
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

fn read_expanded(out: &Path) -> Value {
    serde_json::from_slice(&fs::read(out).expect("expanded output")).expect("expanded json")
}

fn remote_resource_urls(model: &Value) -> Vec<String> {
    model["executedDocument"]["remoteResources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|resource| resource["url"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn new_resource_inputs_recheck_automatic_hash_routing_from_the_original_request() {
    for (always_hash, explicit_url) in [(false, false), (true, false), (true, true)] {
        let directory = tempfile::tempdir().expect("tempdir");
        let root = directory.path();
        let script = runtime_remote_fallback_script()
            + &format!(
                r#"
window.addEventListener('popstate', () => {{}});
setTimeout(() => {{
  if ({always_hash} || !primarySettled) window.addEventListener('hashchange', () => {{}});
  main.dataset.address = location.pathname + location.hash;
}}, 1);
"#
            );
        write_fixture(root, &script);
        let cache = root.join("remote-cache");
        seed_remote_cache(
            &cache,
            REMOTE_RUNTIME_PRIMARY,
            "application/json",
            br#"{"primary":true}"#,
        );
        let home = root.join("home");
        fs::create_dir_all(&home).expect("home");
        let report = root.join("report.json");
        let mut args = vec!["--execution-report", report.to_str().expect("path")];
        if explicit_url {
            args.extend(["--execute-base-url", "https://dui.local/demo"]);
        }
        let (reply, stderr) =
            run_expand_offline_with_home(root, &root.join("out.json"), &cache, &home, &args);
        assert_eq!(reply["execution"]["status"], "executed", "{reply} {stderr}");
        let raw = report_json(&report);
        let rounds = raw["metrics"]["runtimeResourceRounds"]
            .as_array()
            .expect("rounds");
        assert_eq!(rounds.len(), 2, "{rounds:?}");
        assert_eq!(rounds[0]["automaticHashRoute"], !explicit_url, "{rounds:?}");
        assert_eq!(rounds[0]["observedRoutingMode"], "hash");
        assert_eq!(
            rounds[1]["automaticHashRoute"],
            always_hash && !explicit_url,
            "{rounds:?}"
        );
        assert_eq!(
            rounds[1]["observedRoutingMode"],
            if always_hash { "hash" } else { "path" }
        );
        let expected = if always_hash && !explicit_url {
            "https://dui.local/#/demo"
        } else {
            "https://dui.local/demo"
        };
        assert_eq!(raw["input"]["baseUrl"], expected);
        assert_eq!(raw["location"]["href"], expected);
    }
}

#[test]
fn runtime_remote_provenance_replay_and_execution_cache_are_exact() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &runtime_remote_fallback_script());
    let cache = directory.path().join("remote-cache");
    let primary_sha = seed_remote_cache(
        &cache,
        REMOTE_RUNTIME_PRIMARY,
        "application/json",
        br#"{"primary":true}"#,
    );
    let fallback_sha = seed_remote_cache(
        &cache,
        REMOTE_RUNTIME_FALLBACK,
        "application/json",
        br#"{"fallback":true}"#,
    );
    let home = directory.path().join("home");
    fs::create_dir_all(&home).expect("isolated home");
    let report = directory.path().join("execution-report.json");
    let first = directory.path().join("runtime-remote-1.json");
    let (response, stderr) = run_expand_offline_with_home(
        directory.path(),
        &first,
        &cache,
        &home,
        &[
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");

    let model = read_expanded(&first);
    let urls = remote_resource_urls(&model);
    assert_eq!(urls, vec![REMOTE_RUNTIME_PRIMARY.to_owned()], "{urls:?}");
    assert!(
        !urls.iter().any(|url| url == REMOTE_RUNTIME_FALLBACK),
        "the fallback response stays in the cache but out of final-round provenance"
    );
    assert!(
        directory
            .path()
            .join(format!("remote-{primary_sha}"))
            .exists(),
        "the consumed response body is materialized"
    );
    assert!(
        !directory
            .path()
            .join(format!("remote-{fallback_sha}"))
            .exists(),
        "an unconsumed fallback body is not copied beside the model"
    );
    let report_json: Value =
        serde_json::from_slice(&fs::read(&report).expect("execution report")).expect("report json");
    let rounds = report_json["metrics"]["runtimeResourceRounds"]
        .as_array()
        .expect("runtime round evidence");
    assert_eq!(rounds.len(), 2, "{rounds:?}");
    assert!(
        rounds.iter().all(|round| round["cpuMs"].as_u64().is_some()),
        "every runtime round reports its own executor CPU time: {rounds:?}"
    );

    let first_bytes = fs::read(&first).expect("first expanded bytes");
    let second = directory.path().join("runtime-remote-2.json");
    let (response, stderr) =
        run_expand_offline_with_home(directory.path(), &second, &cache, &home, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        first_bytes,
        fs::read(&second).expect("second expanded bytes"),
        "offline cache replay is byte-identical for the same executor input"
    );

    let empty_cache = directory.path().join("empty-cache");
    fs::create_dir_all(&empty_cache).expect("empty cache");
    let missing = directory.path().join("runtime-remote-missing.json");
    let (response, stderr) =
        run_expand_offline_with_home(directory.path(), &missing, &empty_cache, &home, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let missing_model = read_expanded(&missing);
    assert!(
        !remote_resource_urls(&missing_model)
            .iter()
            .any(|url| url == REMOTE_RUNTIME_PRIMARY),
        "an executed-expansion cache hit must not skip the remote input read"
    );
}

#[test]
fn execution_without_eligible_remote_requests_runs_exactly_one_runtime_round() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), successful_script());
    let home = directory.path().join("home");
    fs::create_dir_all(&home).expect("isolated home");
    let cache = directory.path().join("empty-cache");
    fs::create_dir_all(&cache).expect("empty cache");
    let report = directory.path().join("one-round-report.json");
    let out = directory.path().join("one-round.json");
    let (response, stderr) = run_expand_offline_with_home(
        directory.path(),
        &out,
        &cache,
        &home,
        &[
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report_json: Value =
        serde_json::from_slice(&fs::read(&report).expect("execution report")).expect("report json");
    let rounds = report_json["metrics"]["runtimeResourceRounds"]
        .as_array()
        .expect("runtime round evidence");
    assert_eq!(rounds.len(), 1, "{rounds:?}");
}

fn runtime_fontface_script(binary: &[u8]) -> String {
    let byte_list = binary
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(",");
    r#"
const remote = new FontFace('Runtime Remote', 'url("__REMOTE__") format("truetype")', {
  display: 'swap', style: 'normal', weight: '400',
});
const binary = new FontFace('Runtime Binary', new Uint8Array([__BINARY_BYTES__]).buffer, {
  display: 'swap', style: 'normal', weight: '400',
});
const missing = new FontFace('Runtime Missing', 'url("__MISSING__") format("truetype")', {
  display: 'swap', style: 'normal', weight: '400',
});
for (const face of [remote, binary, missing]) document.fonts.add(face);
const fontCheck = (font, text) => {
  try { return String(document.fonts.check(font, text)); } catch { return 'syntax-error'; }
};
const before = [
  fontCheck('400 10px "Runtime Remote"', 'r'),
  fontCheck('400 10px "Runtime Binary"', 'b'),
  fontCheck('400 10px "Runtime Missing"', 'm'),
  fontCheck('10px "No Such Family"', 'x'),
].join(',');
const target = document.createElement('div');
for (const [id, family, text] of [
  ['runtime-remote-text', 'Runtime Remote', 'remote text'],
  ['runtime-binary-text', 'Runtime Binary', 'binary text'],
  ['runtime-missing-text', 'Runtime Missing', 'missing text'],
]) {
  const span = document.createElement('span');
  span.id = id;
  span.style.fontFamily = `"${family}", sans-serif`;
  span.style.fontSize = '10px';
  span.style.fontWeight = '400';
  span.textContent = text;
  target.appendChild(span);
}
const summary = document.createElement('p');
summary.id = 'runtime-font-summary';
target.appendChild(summary);
window.__duiTarget = target;
Promise.all([remote, binary, missing].map((face) => face.load().then(() => true, () => false)))
  .then(([remoteLoaded, binaryLoaded, missingLoaded]) => {
    const after = [
      fontCheck('400 10px "Runtime Remote"', 'r'),
      fontCheck('400 10px "Runtime Binary"', 'b'),
      fontCheck('400 10px "Runtime Missing"', 'm'),
      fontCheck('10px "No Such Family"', 'x'),
    ].join(',');
    summary.textContent = `before=${before} remote=${remoteLoaded}/${remote.status} binary=${binaryLoaded}/${binary.status} missing=${missingLoaded}/${missing.status} after=${after}`;
  });
"#
    .replace("__BINARY_BYTES__", &byte_list)
    .replace("__REMOTE__", RUNTIME_REMOTE_FONTFACE)
    .replace("__MISSING__", RUNTIME_MISSING_FONTFACE)
}

fn document_font_face<'a>(model: &'a Value, family: &str) -> &'a Value {
    model["documentStyle"]["fontFaces"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|face| face["family"] == family)
        .expect("runtime font face")
}

#[test]
fn runtime_fontface_url_binary_and_cache_miss_become_model_evidence() {
    use sha2::{Digest, Sha256};
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    let remote_font = generated_sfnt(500);
    let binary_font = generated_sfnt(300);
    write_fixture(
        root,
        &runtime_style_script(&runtime_fontface_script(&binary_font)),
    );
    let cache = root.join("remote-cache");
    let remote_sha = seed_remote_cache(&cache, RUNTIME_REMOTE_FONTFACE, "font/ttf", &remote_font);
    let binary_sha = format!("{:x}", Sha256::digest(&binary_font));
    let home = root.join("home");
    fs::create_dir_all(&home).expect("isolated home");
    let report = root.join("runtime-fontface-report.json");
    let out = root.join("runtime-fontface.json");
    let (response, stderr) = run_expand_offline_with_home(
        root,
        &out,
        &cache,
        &home,
        &[
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let raw = report_json(&report);
    let rounds = raw["metrics"]["runtimeResourceRounds"]
        .as_array()
        .expect("runtime resource rounds");
    assert_eq!(rounds.len(), 2, "{rounds:?}");
    let evidence_faces = raw["fontFaces"].as_array().expect("worker font evidence");
    assert_eq!(evidence_faces.len(), 3, "{evidence_faces:?}");
    assert!(
        evidence_faces.iter().all(|face| face["inFontSet"] == true),
        "{evidence_faces:?}"
    );
    let missing_evidence = evidence_faces
        .iter()
        .find(|face| face["family"] == "Runtime Missing")
        .expect("missing face evidence");
    assert_eq!(missing_evidence["status"], "error", "{missing_evidence}");
    assert_eq!(
        missing_evidence["load"]["errorName"], "NetworkError",
        "{missing_evidence}"
    );

    let expanded_text = fs::read_to_string(&out).expect("expanded text");
    assert!(
        expanded_text.contains(
            "before=false,false,false,true remote=true/loaded binary=true/loaded missing=false/error after=true,true,false,true"
        ),
        "{expanded_text}"
    );
    let expanded = read_expanded(&out);
    let remote_face = document_font_face(&expanded, "Runtime Remote");
    assert_eq!(
        remote_face["screenEvidence"]["status"], "applies",
        "{remote_face}"
    );
    assert_eq!(
        remote_face["sources"][0]["kind"], "external",
        "{remote_face}"
    );
    assert_eq!(
        remote_face["sources"][0]["sha256"], remote_sha,
        "{remote_face}"
    );
    assert_eq!(
        remote_face["sources"][0]["bytes"],
        remote_font.len() as u64,
        "{remote_face}"
    );
    let remote_asset = remote_face["sources"][0]["asset"]
        .as_str()
        .expect("remote asset");
    assert_eq!(
        fs::read(out.parent().expect("output directory").join(remote_asset))
            .expect("materialized remote runtime font"),
        remote_font
    );

    let binary_face = document_font_face(&expanded, "Runtime Binary");
    assert_eq!(
        binary_face["screenEvidence"]["status"], "applies",
        "{binary_face}"
    );
    assert_eq!(binary_face["sources"][0]["kind"], "asset", "{binary_face}");
    assert_eq!(
        binary_face["sources"][0]["sha256"], binary_sha,
        "{binary_face}"
    );
    let binary_asset = binary_face["sources"][0]["asset"]
        .as_str()
        .expect("binary asset");
    assert_eq!(
        fs::read(out.parent().expect("output directory").join(binary_asset))
            .expect("materialized binary runtime font"),
        binary_font
    );

    let missing_face = document_font_face(&expanded, "Runtime Missing");
    assert_eq!(
        missing_face["screenEvidence"]["status"], "unknown",
        "{missing_face}"
    );
    assert_eq!(
        missing_face["sources"][0]["kind"], "external",
        "{missing_face}"
    );
    assert!(
        missing_face["sources"][0]["asset"].is_null(),
        "{missing_face}"
    );
    assert!(
        missing_face["screenEvidence"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("NetworkError") && reason.contains("offline")),
        "{missing_face}"
    );
    assert!(
        remote_resource_urls(&expanded)
            .iter()
            .any(|url| url == RUNTIME_REMOTE_FONTFACE),
        "{}",
        expanded["executedDocument"]["remoteResources"]
    );

    let tree = root.join("runtime-fontface-tree.json");
    let layout = Command::new(env!("CARGO_BIN_EXE_dui"))
        .env("DUI_REMOTE_CACHE", &cache)
        .arg("layout-boxes")
        .arg(&out)
        .arg("--component")
        .arg("src/routes/login.tsx#LoginCard")
        .arg("--tree-out")
        .arg(&tree)
        .output()
        .expect("layout boxes runs");
    assert!(
        layout.status.success(),
        "layout failed: {}",
        String::from_utf8_lossy(&layout.stderr)
    );
    let layout: Value = serde_json::from_slice(&layout.stdout).expect("layout json");
    assert!(
        layout["fontAdvances"]["archivedRuns"]
            .as_u64()
            .is_some_and(|count| count >= 2),
        "{layout}"
    );
    assert!(
        layout["fontAdvances"]["verifiedAssets"]
            .as_u64()
            .is_some_and(|count| count >= 2),
        "{layout}"
    );
}

/// Runtime FontFace unicode-range descriptors parse per the CSS Syntax Level 3 <urange>
/// production and the CSS Fonts validation rules, covering every token form real input
/// produces (including the u <number-token> <number-token> form of U+2013-2014, which a
/// CSS parser library without unicode-range tokenization rejects) and rejecting invalid
/// input through the spec's SyntaxError path. Coverage is proven through document.fonts
/// check(): a covering but unloaded face answers false, a non-covering one true.
#[test]
fn runtime_fontface_unicode_range_forms_follow_the_spec() {
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    let script = r#"
const target = document.createElement('div');
const summary = document.createElement('p');
summary.id = 'urange-summary';
target.appendChild(summary);
window.__duiTarget = target;
const results = [];
const source = 'url("https://cdn.example.test/urange-probe.ttf")';
const probe = (label, unicodeRange, inside, outside) => {
  const face = new FontFace(`Probe ${label}`, source, { unicodeRange });
  face.loaded.catch(() => {});
  document.fonts.add(face);
  const font = `10px "Probe ${label}"`;
  const inCheck = document.fonts.check(font, String.fromCharCode(inside));
  const outCheck = outside === null ? '-' : String(document.fonts.check(font, String.fromCharCode(outside)));
  results.push(`${label}:${face.status}/${inCheck}/${outCheck}`);
};
probe('number-number', 'U+2013-2014', 0x2013, 0x2015);
probe('number-dimension', 'U+20-7e', 0x41, 0x7f);
probe('lowercase', 'u+1e00-1eff', 0x1e40, 0x1f00);
probe('wildcard', 'U+4??', 0x4ff, 0x500);
probe('wildcard-open', 'U+???', 0xabc, 0x1000);
probe('full', 'U+0-10FFFF', 0xfffd, null);
probe('single', 'U+A5', 0xa5, 0xa6);
probe('comma-list', 'U+20-7e,U+a1-a6,U+a8,U+2013-2014,U+2018-201a,U+2026,U+20ac,U+2122', 0x2014, 0x2015);
for (const [label, unicodeRange] of [
  ['over-max', 'U+110000'],
  ['reversed', 'U+30-20'],
  ['seven-digits', 'U+1234567'],
  ['wildcard-beyond', 'U+??????'],
  ['empty', ''],
  ['trailing-comma', 'U+20,'],
]) {
  const face = new FontFace(`Bad ${label}`, source, { unicodeRange });
  face.loaded.catch(() => {});
  results.push(`${label}:${face.status}`);
}
const setterFace = new FontFace('Probe Setter', source);
setterFace.loaded.catch(() => {});
let setterResult;
try {
  setterFace.unicodeRange = 'U+110000';
  setterResult = 'no-throw';
} catch (error) {
  setterResult = error.name;
}
setterFace.unicodeRange = 'U+20-7e';
results.push(`setter:${setterResult}/${setterFace.unicodeRange}`);
const realWorld = new FontFace(
  'Probe Realworld',
  'url("https://cdn.example.test/rw.woff2") format("woff2") tech(variations), local("Probe Local")',
  {
    weight: '100 900',
    style: 'oblique 10deg 20deg',
    width: '75% 100%',
    featureSettings: '"liga" 0, "smcp"',
    variationSettings: '"wght" 700, "wdth" 75',
    display: 'swap',
    ascentOverride: '90%',
    descentOverride: 'normal 25%',
    lineGapOverride: 'normal 100%',
    sizeAdjust: '75.5%',
  },
);
realWorld.loaded.catch(() => {});
results.push(`realworld:${realWorld.status}`);
summary.textContent = results.join(' ');
"#;
    write_fixture(root, &runtime_style_script(script));
    let cache = root.join("remote-cache");
    fs::create_dir_all(&cache).expect("cache");
    let home = root.join("home");
    fs::create_dir_all(&home).expect("isolated home");
    let report = root.join("urange-report.json");
    let out = root.join("urange.json");
    let (response, stderr) = run_expand_offline_with_home(
        root,
        &out,
        &cache,
        &home,
        &[
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded_text = fs::read_to_string(&out).expect("expanded text");
    for expected in [
        "number-number:unloaded/false/true",
        "number-dimension:unloaded/false/true",
        "lowercase:unloaded/false/true",
        "wildcard:unloaded/false/true",
        "wildcard-open:unloaded/false/true",
        "full:unloaded/false/-",
        "single:unloaded/false/true",
        "comma-list:unloaded/false/true",
        "over-max:error",
        "reversed:error",
        "seven-digits:error",
        "wildcard-beyond:error",
        "empty:error",
        "trailing-comma:error",
        "setter:SyntaxError/U+20-7e",
        "realworld:unloaded",
    ] {
        assert!(
            expanded_text.contains(expected),
            "{expected} in {expanded_text}"
        );
    }
    let raw = report_json(&report);
    let evidence_faces = raw["fontFaces"].as_array().expect("worker font evidence");
    let comma_face = evidence_faces
        .iter()
        .find(|face| face["family"] == "Probe comma-list")
        .expect("comma list face evidence");
    assert_eq!(comma_face["status"], "unloaded", "{comma_face}");
    assert_eq!(
        comma_face["unicodeRange"],
        "U+20-7e, U+a1-a6, U+a8, U+2013-2014, U+2018-201a, U+2026, U+20ac, U+2122",
        "{comma_face}"
    );
}

/// #915: a route the router configuration declares as a redirect is an edge, not a screen.
/// A request for the redirect source that settles at the declared target proves the target
/// screen; an undeclared navigation (a gate) and a declared redirect that settles elsewhere
/// stay rejected; a cyclic chain stays unknown with a reason.
#[test]
fn declared_redirect_executes_as_its_target_and_undeclared_redirect_stays_rejected() {
    let angular_json = r#"{
  "version": 1,
  "projects": {
    "app": {
      "projectType": "application",
      "root": "",
      "architect": {"build": {"options": {"outputPath": {"base": "dist/app", "browser": "client"}, "index": "src/index.html"}}}
    }
  }
}"#;
    // The app's own navigation: declared redirects and an undeclared gate look the same at
    // run time. Only the model's declared edges decide which one proves a screen.
    let module_js = r#"
const navigations = {'/': '/dashboard', '/start': '/dashboard', '/gate': '/login', '/old': '/login'};
const next = navigations[window.location.pathname];
if (next) history.replaceState(null, '', next);
const host = document.querySelector('app-root');
host.replaceChildren();
const outlet = document.createElement('router-outlet');
const view = document.createElement('section');
view.id = 'routed-view';
view.textContent = `rendered:${window.location.pathname}`;
host.appendChild(outlet);
host.appendChild(view);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    write_route_inventory_shell_fixture(
        directory.path(),
        angular_json,
        Some("dist/app/client/index.html"),
        module_js,
        &[
            (
                "/dashboard",
                "src/app/dashboard.component.ts",
                "DashboardComponent",
            ),
            ("/gate", "src/app/gate.component.ts", "GateComponent"),
        ],
        "./",
    );
    let model_path = directory.path().join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("model")).expect("model json");
    let location = serde_json::json!({"file": "src/app/dashboard.component.ts", "line": 1, "column": 1, "start": 0, "end": 0});
    let edge = |from: &str, to: &str| {
        serde_json::json!({
            "id": format!("redirect:{from}"),
            "from": from,
            "to": {"kind": "route", "route": to},
            "origin": "syntax",
            "evidence": "fixture route record redirect field",
            "location": location,
        })
    };
    model["redirectEdges"] = serde_json::json!([
        edge("/", "/dashboard"),
        edge("/loop-a", "/loop-b"),
        edge("/loop-b", "/loop-a"),
        edge("/old", "/dashboard"),
        edge("/start", "/"),
    ]);
    fs::write(
        &model_path,
        serde_json::to_vec_pretty(&model).expect("model"),
    )
    .expect("write");
    let dashboard = "src/app/dashboard.component.ts#DashboardComponent";

    // A declared redirect, requested by its edge id, executes as its target screen.
    let out = directory.path().join("redirect-root.json");
    let (response, stderr) = run_expand_screen(&model_path, "redirect:/", &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded = fs::read_to_string(&out).expect("expanded");
    assert_eq!(
        expanded_text_by_id(&expanded, dashboard, "routed-view").as_deref(),
        Some("rendered:/dashboard"),
        "{expanded}"
    );
    assert!(
        expanded.contains("declared redirect / → /dashboard proven"),
        "redirect provenance is recorded: {expanded}"
    );

    // A chain of two declared redirects resolves to the final screen.
    let out = directory.path().join("redirect-chain.json");
    let (response, stderr) = run_expand_component(
        &model_path,
        dashboard,
        &out,
        &["--execute", "--execute-route", "/start"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    assert!(
        fs::read_to_string(&out)
            .expect("expanded")
            .contains("declared redirect /start → / → /dashboard proven"),
    );

    // An undeclared navigation (a gate to another route) still fails closed.
    let out = directory.path().join("gate.json");
    let (response, stderr) = run_expand_component(
        &model_path,
        "src/app/gate.component.ts#GateComponent",
        &out,
        &["--execute", "--execute-route", "/gate"],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(
                |reason| reason.contains("execution-route-mismatch") && reason.contains("/login")
            ),
        "{response}"
    );

    // A declared redirect whose request settles somewhere other than its target is rejected.
    let out = directory.path().join("old.json");
    let (response, stderr) = run_expand_screen(&model_path, "redirect:/old", &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );

    // A cycle stays unknown with a reason; nothing is executed.
    let out = directory.path().join("loop.json");
    let (response, stderr) =
        run_expand_screen(&model_path, "redirect:/loop-a", &out, &["--execute"]);
    assert_ne!(response["status"], "ok", "{stderr} {response}");
    assert!(
        format!("{stderr} {response}").contains("declared redirects form a cycle"),
        "{stderr} {response}"
    );
}

/// #1015 fixture: a neutral two-route shell whose client module navigates at run time.
/// `routes` are `(route, export name)` pairs in one synthetic source file; `states` is the
/// `states` object of a sibling `source-inputs.json` archive. No framework or router names:
/// the navigation is only the executed settled URL.
fn write_observed_redirect_fixture(
    root: &Path,
    module_js: &str,
    routes: &[(&str, &str)],
    states: Value,
) -> PathBuf {
    let project = root.join("project");
    let dist = project.join("dist");
    fs::create_dir_all(&dist).expect("dist");
    fs::write(dist.join("main.js"), module_js).expect("main.js");
    fs::write(
        dist.join("index.html"),
        r#"<!doctype html><html><head><meta charset="utf-8"><script type="module" src="./main.js"></script></head><body><div id="app">loading</div></body></html>"#,
    )
    .expect("index.html");
    fs::create_dir_all(project.join("src")).expect("src");
    fs::write(
        project.join("src/routes.ts"),
        "export const fixture = true;\n",
    )
    .expect("source");
    let loc =
        serde_json::json!({"file": "src/routes.ts", "line": 1, "column": 1, "start": 0, "end": 1});
    let mut screens = Vec::new();
    let mut components = Vec::new();
    for (route, export_name) in routes {
        let comp_id = format!("src/routes.ts#{export_name}");
        screens.push(serde_json::json!({
            "id": format!("route:{route}"),
            "name": export_name,
            "route": route,
            "component": comp_id,
            "origin": "syntax",
            "location": loc,
        }));
        components.push(serde_json::json!({
            "id": comp_id,
            "name": export_name,
            "location": loc,
            "slots": [],
            "root": {
                "kind": "placeholder",
                "id": format!("{comp_id}@0"),
                "reason": "route evidence",
                "location": loc
            }
        }));
    }
    components.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let model_dir = root.join("model");
    fs::create_dir_all(&model_dir).expect("model dir");
    let model = serde_json::json!({
        "schemaVersion": 1,
        "extractor": {"name": "fixture", "version": "1"},
        "files": [{"path": "src/routes.ts", "language": "typescript", "sha256": "0".repeat(64)}],
        "screens": screens,
        "components": components,
        "diagnostics": []
    });
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec_pretty(&model).expect("model json"),
    )
    .expect("source-model.json");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("snapshot.json");
    let inputs = serde_json::json!({
        "defaultState": "default",
        "states": states,
    });
    fs::write(
        model_dir.join("source-inputs.json"),
        serde_json::to_vec_pretty(&inputs).expect("inputs json"),
    )
    .expect("source-inputs.json");
    model_dir.join("source-model.json")
}

fn run_observed_redirect_expand(
    model_path: &Path,
    screen: &str,
    root: &Path,
    out_name: &str,
) -> (Value, Value, Value, String) {
    let project = model_path
        .parent()
        .and_then(|model| model.parent())
        .expect("fixture root")
        .join("project");
    let out = root.join(format!("{out_name}.json"));
    let report = root.join(format!("{out_name}.report.json"));
    let (response, stderr) = run_expand_screen(
        model_path,
        screen,
        &out,
        &[
            "--execute",
            "--execute-root",
            project.join("dist").to_str().expect("dist path"),
            "--execute-html",
            project.join("dist/index.html").to_str().expect("html path"),
            "--execution-report",
            report.to_str().expect("report path"),
        ],
    );
    let expanded: Value = serde_json::from_slice(&fs::read(&out).expect("expanded output"))
        .expect("expanded output json");
    let report: Value = serde_json::from_slice(&fs::read(&report).expect("execution report"))
        .expect("execution report json");
    (response, expanded, report, stderr)
}

fn observed_states_fixture() -> Value {
    serde_json::json!({
        "default": {"environment": {}},
        "mock:session": {"environment": {}, "execution": {"storage": {"session": "present"}}},
    })
}

fn observed_redirect_states(report: &Value) -> &Value {
    &report["observedRedirect"]["states"]
}

/// #1015: unconditional run-time navigation. The default state and the applicable mock
/// state both settle at the same concrete target, so the source becomes a redirect edge
/// with `evidence: "observed-all-states"` and stops being a screen.
#[test]
fn observed_redirect_unconditional_navigation_becomes_edge() {
    let module_js = r#"
if (window.location.pathname === '/') history.replaceState(null, '', '/home');
document.body.replaceChildren();
const main = document.createElement('main');
main.id = 'view';
main.textContent = 'rendered:' + window.location.pathname;
document.body.appendChild(main);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    let model_path = write_observed_redirect_fixture(
        directory.path(),
        module_js,
        &[("/", "Start"), ("/home", "Home")],
        observed_states_fixture(),
    );
    let (response, expanded, report, stderr) =
        run_observed_redirect_expand(&model_path, "route:/", directory.path(), "unconditional");
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let observed = &report["observedRedirect"];
    assert_eq!(observed["status"], "proven", "{observed}");
    assert_eq!(observed["evidence"], "observed-all-states", "{observed}");
    assert_eq!(observed["targetRoute"], "/home", "{observed}");
    let states = observed_redirect_states(&report)
        .as_array()
        .expect("per-state runs");
    assert_eq!(states.len(), 2, "{states:?}");
    assert_eq!(states[0]["state"], "default", "{states:?}");
    assert_eq!(states[1]["state"], "mock:session", "{states:?}");
    for state in states {
        assert_eq!(state["outcome"], "navigated", "{state}");
        assert_eq!(state["settledRoute"], "/home", "{state}");
    }

    let screens = expanded["screens"].as_array().expect("screens");
    assert!(
        !screens.iter().any(|screen| screen["id"] == "route:/"),
        "the source stops being a screen: {screens:?}"
    );
    assert!(
        screens.iter().any(|screen| screen["id"] == "route:/home"),
        "the target screen remains: {screens:?}"
    );
    let edges = expanded["redirectEdges"]
        .as_array()
        .expect("redirect edges");
    assert_eq!(edges.len(), 1, "{edges:?}");
    assert_eq!(edges[0]["id"], "redirect:/", "{edges:?}");
    assert_eq!(edges[0]["from"], "/", "{edges:?}");
    assert_eq!(
        edges[0]["to"],
        serde_json::json!({"kind": "route", "route": "/home"}),
        "{edges:?}"
    );
    assert_eq!(edges[0]["evidence"], "observed-all-states", "{edges:?}");
    assert_eq!(
        edges[0]["location"]["file"], "src/routes.ts",
        "the edge location is the source route component: {edges:?}"
    );

    let expanded_text =
        fs::read_to_string(directory.path().join("unconditional.json")).expect("expanded text");
    assert!(
        expanded_text.contains("observed redirect / → /home proven"),
        "the redirect proof is reported: {expanded_text}"
    );
    assert_eq!(
        report.pointer("/metrics/routeRedirect/kind"),
        Some(&serde_json::json!("observed-redirect")),
        "the execution report distinguishes the observed proof"
    );
}

/// #1015: a state-dependent navigation (a gate). The default state leaves the route but
/// the mock state stays, so no edge is recorded, the route stays a screen, and each
/// state's settled route is reported for that state.
#[test]
fn observed_redirect_state_dependent_gate_stays_screen() {
    let module_js = r#"
if (window.location.pathname === '/gate' && !localStorage.getItem('session')) {
  history.replaceState(null, '', '/login');
}
document.body.replaceChildren();
const main = document.createElement('main');
main.id = 'view';
main.textContent = 'rendered:' + window.location.pathname;
document.body.appendChild(main);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    let model_path = write_observed_redirect_fixture(
        directory.path(),
        module_js,
        &[("/gate", "Gate"), ("/login", "Login")],
        observed_states_fixture(),
    );
    let (response, expanded, report, stderr) =
        run_observed_redirect_expand(&model_path, "route:/gate", directory.path(), "gate");
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    // The gate is proven as a screen under the seeded session state: execution succeeds,
    // and the all-states report explains why no edge exists.
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let observed = &report["observedRedirect"];
    assert_eq!(observed["status"], "rejected", "{observed}");
    assert_eq!(observed["reason"], "states-disagree", "{observed}");
    assert!(
        observed.get("evidence").is_none(),
        "a rejected proof records no evidence: {observed}"
    );
    let states = observed_redirect_states(&report)
        .as_array()
        .expect("per-state runs");
    assert_eq!(states.len(), 3, "{states:?}");
    assert_eq!(states[0]["state"], "default", "{states:?}");
    assert_eq!(states[0]["outcome"], "navigated", "{states:?}");
    assert_eq!(states[0]["settledRoute"], "/login", "{states:?}");
    assert_eq!(
        states[1]["state"], "mock:authenticated-session",
        "{states:?}"
    );
    assert_eq!(states[1]["outcome"], "stayed", "{states:?}");
    assert_eq!(states[1]["settledRoute"], "/gate", "{states:?}");
    assert_eq!(states[2]["state"], "mock:session", "{states:?}");
    assert_eq!(states[2]["outcome"], "stayed", "{states:?}");
    assert_eq!(states[2]["settledRoute"], "/gate", "{states:?}");

    let screens = expanded["screens"].as_array().expect("screens");
    assert!(
        screens.iter().any(|screen| screen["id"] == "route:/gate"),
        "the gate stays a screen: {screens:?}"
    );
    assert!(
        expanded["redirectEdges"].is_null()
            || expanded["redirectEdges"]
                .as_array()
                .is_some_and(|edges| edges.is_empty()),
        "no redirect edge is recorded: {}",
        expanded["redirectEdges"]
    );
}

/// #1015: a route whose deterministic state set has a single runnable state cannot prove
/// an edge. The route stays unproven with that reason.
#[test]
fn observed_redirect_single_state_cannot_prove_edge() {
    let module_js = r#"
if (window.location.pathname === '/') history.replaceState(null, '', '/home');
document.body.replaceChildren();
const main = document.createElement('main');
main.id = 'view';
main.textContent = 'rendered:' + window.location.pathname;
document.body.appendChild(main);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    let model_path = write_observed_redirect_fixture(
        directory.path(),
        module_js,
        &[("/", "Start"), ("/home", "Home")],
        serde_json::json!({"default": {"environment": {}}}),
    );
    let (response, expanded, report, stderr) =
        run_observed_redirect_expand(&model_path, "route:/", directory.path(), "single");
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );

    let observed = &report["observedRedirect"];
    assert_eq!(observed["status"], "rejected", "{observed}");
    assert_eq!(observed["reason"], "single-runnable-state", "{observed}");
    let states = observed_redirect_states(&report)
        .as_array()
        .expect("per-state runs");
    assert_eq!(states.len(), 1, "{states:?}");
    assert_eq!(states[0]["outcome"], "navigated", "{states:?}");

    let screens = expanded["screens"].as_array().expect("screens");
    assert!(
        screens.iter().any(|screen| screen["id"] == "route:/"),
        "the source stays a screen: {screens:?}"
    );
    assert!(
        expanded["redirectEdges"].is_null()
            || expanded["redirectEdges"]
                .as_array()
                .is_some_and(|edges| edges.is_empty()),
        "no redirect edge is recorded: {}",
        expanded["redirectEdges"]
    );
}

/// #1015: a state whose run fails before settling blocks the edge even when every
/// settling state agrees on the target.
#[test]
fn observed_redirect_state_failure_blocks_edge() {
    let module_js = r#"
if (localStorage.getItem('session')) throw new Error('state run failure');
if (window.location.pathname === '/') history.replaceState(null, '', '/home');
document.body.replaceChildren();
const main = document.createElement('main');
main.id = 'view';
main.textContent = 'rendered:' + window.location.pathname;
document.body.appendChild(main);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    let model_path = write_observed_redirect_fixture(
        directory.path(),
        module_js,
        &[("/", "Start"), ("/home", "Home")],
        observed_states_fixture(),
    );
    // The generated session seed carries a compiler writer proof so the failure
    // rejection is about the crashing state, not about unproven seed inputs.
    patch_session_model(
        directory.path(),
        serde_json::json!([compiler_session_read(
            serde_json::json!("session"),
            serde_json::json!({"kind":"string"})
        )]),
        serde_json::json!([]),
    );
    patch_session_writes(
        directory.path(),
        serde_json::json!([compiler_session_write("session", writer_shape_value())]),
    );
    let (response, expanded, report, stderr) =
        run_observed_redirect_expand(&model_path, "route:/", directory.path(), "failing");
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );

    let observed = &report["observedRedirect"];
    assert_eq!(observed["status"], "rejected", "{observed}");
    assert_eq!(
        observed["reason"], "state-failed-before-settling",
        "{observed}"
    );
    let states = observed_redirect_states(&report)
        .as_array()
        .expect("per-state runs");
    assert_eq!(states.len(), 3, "{states:?}");
    assert_eq!(states[0]["outcome"], "navigated", "{states:?}");
    assert_eq!(
        states[1]["outcome"], "failed-before-settle",
        "the failing seeded state is reported for that state: {states:?}"
    );
    assert_eq!(
        states[2]["outcome"], "failed-before-settle",
        "the failing declared state is reported for that state: {states:?}"
    );

    let screens = expanded["screens"].as_array().expect("screens");
    assert!(
        screens.iter().any(|screen| screen["id"] == "route:/"),
        "the source stays a screen: {screens:?}"
    );
    assert!(
        expanded["redirectEdges"].is_null()
            || expanded["redirectEdges"]
                .as_array()
                .is_some_and(|edges| edges.is_empty()),
        "no redirect edge is recorded: {}",
        expanded["redirectEdges"]
    );
}

/// #1015: an auth gate that accepts only a specific JSON object shape, paired with a
/// recovery seed whose shape is unproven (`runtime-observed`). Every state settling at
/// `/login` proves only that the opaque seed failed the gate — never that the redirect
/// is unconditional — so no redirect edge is recorded and the report fails closed with
/// the unproven-input reason while keeping every per-state outcome.
#[test]
fn observed_redirect_unproven_recovery_seed_blocks_edge() {
    let module_js = r#"
let session = null;
try { session = JSON.parse(localStorage.getItem('session') ?? 'null'); } catch (error) { session = null; }
const authed = !!(session && typeof session === 'object' && session.user && typeof session.user.id === 'string');
if (window.location.pathname === '/admin' && !authed) {
  history.replaceState(null, '', '/login');
}
document.body.replaceChildren();
const main = document.createElement('main');
main.id = 'view';
main.textContent = 'rendered:' + window.location.pathname;
document.body.appendChild(main);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    let model_path = write_observed_redirect_fixture(
        directory.path(),
        module_js,
        &[("/admin", "Admin"), ("/login", "Login")],
        serde_json::json!({"default": {"environment": {}}}),
    );
    let (response, expanded, report, stderr) =
        run_observed_redirect_expand(&model_path, "route:/admin", directory.path(), "unproven");
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );
    let reason = response["execution"]["reason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("execution-route-mismatch")
            && reason.contains("authenticated-session-unresolved"),
        "the execution behavior stays as on main: {response}"
    );

    let observed = &report["observedRedirect"];
    assert_eq!(observed["status"], "rejected", "{observed}");
    assert_eq!(
        observed["reason"],
        "state-input-unproven: mock:authenticated-session: storage.session has no proven value shape",
        "{observed}"
    );
    assert!(
        observed.get("evidence").is_none(),
        "a rejected proof records no evidence: {observed}"
    );
    let states = observed_redirect_states(&report)
        .as_array()
        .expect("per-state runs");
    assert_eq!(states.len(), 2, "{states:?}");
    assert_eq!(states[0]["state"], "default", "{states:?}");
    assert_eq!(states[0]["outcome"], "navigated", "{states:?}");
    assert_eq!(states[0]["settledRoute"], "/login", "{states:?}");
    assert_eq!(
        states[1]["state"], "mock:authenticated-session",
        "{states:?}"
    );
    // Both states settle at the same target, yet the agreement proves nothing because
    // the seeded session value is an opaque string no shape proof backs.
    assert_eq!(states[1]["outcome"], "navigated", "{states:?}");
    assert_eq!(states[1]["settledRoute"], "/login", "{states:?}");
    assert_eq!(
        states[1]["unprovenInputs"],
        serde_json::json!(["storage.session"]),
        "{states:?}"
    );

    let screens = expanded["screens"].as_array().expect("screens");
    assert!(
        screens.iter().any(|screen| screen["id"] == "route:/admin"),
        "the source stays a screen: {screens:?}"
    );
    assert!(
        expanded["redirectEdges"].is_null()
            || expanded["redirectEdges"]
                .as_array()
                .is_some_and(|edges| edges.is_empty()),
        "no redirect edge is recorded: {}",
        expanded["redirectEdges"]
    );
}

/// #1015: the same fail-closed rule when the unproven seed arrives through a generated
/// archive state rather than the in-memory recovery candidate: a generated state counts
/// only when every seeded key carries a compiler shape proof.
#[test]
fn observed_redirect_unproven_generated_state_blocks_edge() {
    let module_js = r#"
let session = null;
try { session = JSON.parse(localStorage.getItem('session') ?? 'null'); } catch (error) { session = null; }
const authed = !!(session && typeof session === 'object' && session.user && typeof session.user.id === 'string');
if (window.location.pathname === '/admin' && !authed) {
  history.replaceState(null, '', '/login');
}
document.body.replaceChildren();
const main = document.createElement('main');
main.id = 'view';
main.textContent = 'rendered:' + window.location.pathname;
document.body.appendChild(main);
"#;
    let directory = tempfile::tempdir().expect("tempdir");
    let model_path = write_observed_redirect_fixture(
        directory.path(),
        module_js,
        &[("/admin", "Admin"), ("/login", "Login")],
        serde_json::json!({
            "default": {"environment": {}},
            "mock:authenticated-session": {
                "generated": true,
                "execution": {"storage": {"session": "mock value for session"}},
                "provenance": {"execution": {"storage": {"session": "mock: standard storage string type for key read at src/routes.ts:1"}}}
            }
        }),
    );
    let (response, expanded, report, stderr) = run_observed_redirect_expand(
        &model_path,
        "route:/admin",
        directory.path(),
        "unproven-generated",
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "execution-failed",
        "{response}"
    );

    let observed = &report["observedRedirect"];
    assert_eq!(observed["status"], "rejected", "{observed}");
    assert_eq!(
        observed["reason"],
        "state-input-unproven: mock:authenticated-session: storage.session has no proven value shape",
        "{observed}"
    );
    let states = observed_redirect_states(&report)
        .as_array()
        .expect("per-state runs");
    assert_eq!(states.len(), 2, "{states:?}");
    for state in states {
        assert_eq!(state["outcome"], "navigated", "{state}");
        assert_eq!(state["settledRoute"], "/login", "{state}");
    }
    assert_eq!(
        states[1]["unprovenInputs"],
        serde_json::json!(["storage.session"]),
        "{states:?}"
    );
    assert!(
        expanded["redirectEdges"].is_null()
            || expanded["redirectEdges"]
                .as_array()
                .is_some_and(|edges| edges.is_empty()),
        "no redirect edge is recorded: {}",
        expanded["redirectEdges"]
    );
}

#[test]
fn element_scroll_distinguishes_measured_offsets_from_unresolved_requests() {
    for behavior in ["instant", "smooth"] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(
            directory.path(),
            &r#"
const style = document.createElement('style');
style.textContent = '.port { position:relative; overflow:auto; width:100px; height:40px; } .child { width:120px; height:150px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
const port = document.createElement('div');
port.className = 'port';
port.id = 'scroll-port';
root.appendChild(port);
const child = document.createElement('div');
child.className = 'child';
child.id = 'scroll-child';
for (const node of [port, child]) {
  for (const axis of ['left', 'top', 'max-left', 'max-top']) {
    node.setAttribute('data-dui-scroll-' + axis, '999');
  }
}
port.appendChild(child);
port.scrollTo({top:300,left:30,behavior:'BEHAVIOR'});
"#.replace("BEHAVIOR", behavior),
        );
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let verdict = &response["execution"]["verification"];
        assert_eq!(verdict["reason"], "layout-read-unknown", "{response}");
        let measurements = &report_json(&report)["measurementReads"];
        assert_eq!(measurements["nonFiniteAnswers"]["count"], 0);
        assert!(report_json(&out)["executedDocument"]["url"].is_string());
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let port = element_with_id(&root, "scroll-port").expect("scroll port");
        let child = element_with_id(&root, "scroll-child").expect("scroll child");
        assert_eq!(literal_prop(port, "data-dui-layout-read"), Some("unknown"));
        for (key, value) in [
            ("data-dui-scroll-left", "20"),
            ("data-dui-scroll-top", "110"),
            ("data-dui-scroll-max-left", "20"),
            ("data-dui-scroll-max-top", "110"),
        ] {
            assert_eq!(literal_prop(child, key), None);
            assert_eq!(
                literal_prop(port, key),
                (behavior == "instant").then_some(value)
            );
        }
        if behavior == "instant" {
            assert_eq!(measurements["unresolvedScrolls"], 0, "{measurements}");
            assert_eq!(measurements["elementScrollMoved"], true);
            assert_eq!(
                measurements["reads"][0]["answer"],
                serde_json::json!({"top":110,"left":20})
            );
        } else {
            assert_eq!(measurements["unresolvedScrolls"], 1);
            assert_eq!(measurements["elementScrollMoved"], false);
            assert!(
                verdict["detail"]
                    .as_str()
                    .expect("reason")
                    .contains("scrollTo")
            );
        }
    }
}

#[test]
fn native_select_overflow_replaces_inline_metadata_only_for_adjusted_controls() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        &runtime_style_script(
            r#"
const group = document.createElement('div');
for (const id of ['native', 'important', 'list', 'custom', 'single', 'many', 'present']) {
  const control = document.createElement('select');
  control.id = id;
  if (id === 'list') control.setAttribute('multiple', '');
  if (id === 'present') control.setAttribute('multiple', 'false');
  if (id === 'single') control.setAttribute('size', '1');
  if (id === 'many') control.setAttribute('size', '3');
  control.setAttribute('style', (id === 'custom' ? 'appearance:none;' : '') +
    'overflow: hidden' + (id === 'important' ? ' !important' : '') + ';');
  group.appendChild(control);
}
window.__duiTarget = group;
"#,
        ),
    );
    let out = directory.path().join("select.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    for id in [
        "native",
        "important",
        "list",
        "custom",
        "single",
        "many",
        "present",
    ] {
        let control = element_with_id(&root, id).expect("select");
        for axis in ["overflowX", "overflowY"] {
            let entries = style_entries(control, axis);
            assert_eq!(entries.len(), 1, "{id} {entries:?}");
            let style = entries[0];
            if matches!(id, "native" | "important" | "single") {
                assert_eq!(style["value"]["value"], "clip", "{id} {style}");
                assert_eq!(style["from"]["syntax"], "userAgent", "{id} {style}");
                assert!(style.get("important").is_none());
                assert!(style.get("cascade").is_none());
            } else {
                assert_eq!(style["value"]["value"], "hidden", "{id} {style}");
                assert_eq!(style["from"]["syntax"], "inline");
                assert_eq!(style["important"], false);
            }
        }
    }
}

#[test]
fn read_time_rectangles_break_grid_feedback_without_rewriting_invalid_css() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}main{display:grid;grid-template-columns:var(--track,auto) 1fr;align-items:start}
section{display:flex;justify-self:start}aside{display:contents}div{width:46px;height:22px;flex:0 0 auto}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    for (assignment, expected) in [
        ("'minmax('+r.width+'px,'+r.width+'px)'", "minmax(46px,46px)"),
        ("'minmax(NaNpx,NaNpx)'", "minmax(NaNpx,NaNpx)"),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<section><aside><div></div></aside></section>';
const item = host.firstChild;
const r = item.getBoundingClientRect();
const count = item.getClientRects().length;
host.dataset.result = [r.width,r.height,count].join(',');
host.style.setProperty('--track', ASSIGNMENT);
"#
        .replace("ASSIGNMENT", assignment);
        write_document_app_fixture(root, html, html, &script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let document = report["html"].as_str().expect("document");
        assert!(document.contains(r#"data-result="46,22,1""#), "{document}");
        assert!(document.contains(expected), "{document}");
        assert!(report.get("readTimeSnapshot").is_none());
        assert_eq!(report["layoutBridge"]["converged"], true);
        let reads = &report["measurementReads"]["reads"];
        assert_eq!(reads[0]["readTime"], true);
        assert_eq!(reads[1]["readTime"], true);
        assert_eq!(
            report["layoutBridge"]["rounds"][0]["measurementReads"]["nonFiniteDimensions"]["writes"]
                [0]["precedingNonFiniteRead"],
            2
        );
    }
}

#[test]
fn fit_minimum_is_proven_only_for_an_unconstrained_nowrap_row_label() {
    for (width, extra, text, known) in [
        (40, "", "Several words", true),
        (240, "", "Several words", true),
        (40, "white-space:normal", "Several words", false),
        (40, "width:20px", "Several words", false),
        (40, "max-width:20px", "Several words", false),
        (40, "overflow:hidden", "Several words", false),
        (40, "aspect-ratio:2", "Several words", false),
        (40, "", "Several <span>words</span>", false),
        (40, "position:absolute", "Several words", false),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}main{{display:flex;width:{width}px}}
div{{display:inline-flex;min-width:fit-content;white-space:nowrap;flex:1;font:16px/20px monospace;{extra}}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = format!(
            r#"
const main = document.querySelector('main');
main.innerHTML = '<div>{text}</div>';
main.dataset.width = main.firstChild.offsetWidth;
"#
        );
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, &script, &[]);
        let path = root.join("report.json");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &out,
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let expanded = expanded_root(&out, "index.html#document");
        let label = find_element_by_tag(&expanded, "div").expect("label");
        let style = style_entries(label, "minWidth");
        assert_eq!(
            style.last().expect("minimum")["value"]["value"],
            "fit",
            "{style:?}"
        );
        let read = &report["measurementReads"]["reads"][0];
        assert_eq!(
            read["status"],
            if known { "known" } else { "unknown" },
            "{width} {extra} {text} {read}"
        );
        if known {
            let w = read["answer"].as_f64().expect("finite");
            if width == 40 {
                assert!(w > 40.0, "{w}");
            } else {
                assert_eq!(w, 240.0);
            }
        }
    }
}

#[test]
fn static_offsets_before_unresolved_table_require_an_independent_block_chain() {
    for (body, main, spacing, expected) in [
        ("margin:0", "", 0, "19,13"),
        ("margin:0", "", 32, "19,13"),
        ("margin:8px", "", 32, "NaN,NaN"),
        ("margin:0", "position:relative", 32, "NaN,NaN"),
        ("margin:0", "overflow:auto", 32, "NaN,NaN"),
        ("margin:0", "display:flex", 32, "NaN,NaN"),
        ("margin:0", "display:inline-block", 0, "NaN,NaN"),
        ("margin:0", "display:inline-block", 32, "NaN,NaN"),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{{body}}}main{{display:block;padding:13px 19px;{main}}}
section{{width:100%;height:144px}}
table{{width:320px;table-layout:fixed;border-collapse:separate;border-spacing:{spacing}px;min-width:640px}}
td{{width:320px;height:40px;padding:0}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<section></section><table><tbody><tr><td></td><td></td></tr></tbody></table>';
const first = host.firstChild;
host.dataset.result = [first.offsetLeft,first.offsetTop].join(',');
host.dataset.table = String(host.lastChild.offsetWidth);
"#;
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, script, &[]);
        let path = root.join("report.json");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &out,
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let settled = report["html"].as_str().expect("html");
        assert!(
            settled.contains(&format!("data-result=\"{expected}\"")),
            "{body} {main} {spacing} {settled}"
        );
        assert!(settled.contains("data-table=\"NaN\""), "{settled}");
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

#[test]
fn inline_grid_tracks_preserve_measurable_siblings_and_important_winners() {
    let fixed = "2.25rem repeat(24,minmax(0px, 1fr))";
    let auto = "repeat(auto-fit,minmax(90px,1fr))";
    for (inline, rule, minimum, expected) in [
        (
            "",
            "grid-template-columns:repeat(auto-fit,minmax(90px,1fr))",
            true,
            "138,138,20",
        ),
        (
            auto,
            "grid-template-columns:60px repeat(24,1fr)",
            true,
            "138,138,20",
        ),
        (
            auto,
            "grid-template-columns:60px repeat(24,1fr)!important",
            false,
            "60,9,20",
        ),
        (
            fixed,
            "grid-template-columns:repeat(auto-fit,minmax(90px,1fr))!important",
            true,
            "138,138,20",
        ),
        (fixed, "", false, "36,10,20"),
        (
            fixed,
            "grid-template-columns:repeat(auto-fit,minmax(90px,1fr))",
            false,
            "36,10,20",
        ),
        (
            fixed,
            "grid-template-columns:60px repeat(24,1fr)!important",
            false,
            "60,9,20",
        ),
    ] {
        let html = r#"<!doctype html><html><head><style>
body{margin:0}main{display:grid;width:276px;height:20px;RULE}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#.replace("RULE",rule);
        let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<div></div><div></div>';
host.after(document.createElement('aside'));
if ('INLINE') host.style.gridTemplateColumns = 'INLINE';
host.dataset.result = [host.firstChild.offsetWidth,host.lastChild.offsetWidth,host.nextSibling.offsetTop].join(',');
"#.replace("INLINE",inline);
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, &script, &[]);
        let path = root.join("report.json");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &out,
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let expanded = expanded_root(&out, "index.html#document");
        let main = find_element_by_tag(&expanded, "main").expect("main");
        assert_eq!(
            style_entries(main, "gridTemplateColumns").is_empty(),
            minimum,
            "{inline} {rule}"
        );
        assert_eq!(
            !style_entries(main, "gridColumnMinimum").is_empty(),
            minimum,
            "{rule} {:?}",
            style_entries(main, "gridTemplateColumns")
        );
        assert!(
            report["html"]
                .as_str()
                .expect("html")
                .contains(&format!("data-result=\"{expected}\"")),
            "{rule} {} {}",
            report["html"],
            report["measurementReads"]
        );
        assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 0);
    }
}

#[test]
fn executed_screen_matches_inherited_device_sizes_and_clipped_icon_geometry() {
    let html = r#"<!doctype html><html><head><style>
body { margin: 0 }
main { --size: 16px; overflow: hidden; overflow: none; display: grid; grid-template-columns: calc(var(--size) + 8px) 1fr 3rem }
@media screen and (min-device-width: 1440px) { main { --size: 36px } }
@media screen and (min-device-width: 1921px) { main { --size: 38px } }
svg { width: var(--size); height: var(--size); overflow: hidden; stroke-linecap: round; stroke-linejoin: round }
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<svg viewBox="0 0 30 30"><path d="M0 0 L30 30"/></svg>';
const rect = host.firstChild.getBoundingClientRect();
host.dataset.result = [screen.width, screen.height,
  matchMedia('screen and (min-device-width: 1440px)').matches,
  matchMedia('(max-device-height: 919px)').matches,
  matchMedia('(device-height: 920px)').matches,
  matchMedia('(max-device-width: 399px), (device-width: 1440px)').matches,
  matchMedia('not screen and (max-device-height: 919px)').matches,
  rect.width, rect.height].join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("document");
    assert!(
        document.contains(r#"data-result="1440,920,true,false,true,true,true,36,36""#),
        "{document} {}",
        report["layoutBridge"]
    );
    let expanded = expanded_root(&root.join("expanded.json"), "index.html#document");
    let main = find_element_by_tag(&expanded, "main").expect("main");
    let columns = &style_entries(main, "gridTemplateColumns")[0]["value"];
    assert_eq!(columns["kind"], "tracks");
    assert_eq!(columns["tracks"][0]["value"], 44.0);
    assert!(style_entries(main, "gridColumnMinimum").is_empty());
    assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 0);
}

fn grid_placement_report(extra: &str) -> Value {
    let html = r#"<!doctype html><html><head><style>
body { margin: 0 }
main { display: grid; box-sizing: border-box; width: 300px; min-width: 300px; max-width: 300px;
  grid-auto-flow: column; grid-template-rows: 30px 30px; grid-auto-columns: 40px 70px;
  gap: 5px; justify-content: start; align-content: start }
EXTRA
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#.replace("EXTRA", extra);
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<div></div><div></div><div></div><div></div><div></div>';
host.dataset.result = Array.from(host.children, child => {
  const r = child.getBoundingClientRect();
  return [r.x, r.y, r.width, r.height].join(',');
}).join('|');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, &html, &html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    report_json(&path)
}

#[test]
fn grid_placement_proves_fixed_inline_axis_without_query_dependencies() {
    for css in [
        "",
        "main{contain:inline-size}",
        "main{container:panel/inline-size}",
    ] {
        let report = grid_placement_report(css);
        let html = report["html"].as_str().expect("html");
        assert!(
            html.contains(
                r#"data-result="0,0,40,30|0,35,40,30|45,0,70,30|45,35,70,30|120,0,40,30""#
            ),
            "{css} {html} {}",
            report["layoutBridge"]["rounds"]
                .as_array()
                .expect("rounds")
                .last()
                .expect("round")
        );
        assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 0);
    }
}

#[test]
fn grid_placement_invalid_computed_value_resets_to_auto_not_the_previous_width() {
    let report = grid_placement_report("main{grid-auto-columns:var(--missing)}");
    let html = report["html"].as_str().expect("html");
    assert!(
        html.contains(r#"data-result="0,0,0,30|0,35,0,30|5,0,0,30|5,35,0,30|10,0,0,30""#),
        "{html}"
    );
}

#[test]
fn grid_placement_decides_query_dependent_geometry_from_a_proven_container() {
    let report = grid_placement_report(
        "main{container:panel/inline-size}@container panel (width > 20px){div{width:25px}}",
    );
    let html = report["html"].as_str().expect("html");
    assert!(
        html.contains(r#"data-result="0,0,25,30|0,35,25,30|45,0,25,30|45,35,25,30|120,0,25,30""#),
        "{html} {}",
        report["layoutBridge"]
    );
    assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 0);
}

#[test]
fn grid_placement_keeps_unsupported_and_query_dependent_geometry_unknown() {
    for css in [
        "main{contain:inline-size;max-width:none}",
        "main{contain:size}",
        "main{contain:inline-size layout}",
        "main{container-type:size}",
        "main{grid-auto-flow:column dense}",
        "main{grid-auto-columns:fit-content(20px)}",
        "body{writing-mode:vertical-rl}main{contain:inline-size}",
    ] {
        let report = grid_placement_report(css);
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 5,
            "{css} {}",
            report["html"]
        );
    }
}

#[test]
fn inline_containment_separates_intrinsic_width_and_descendant_geometry() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}main{display:grid;grid-template-columns:auto 1fr;width:300px}
section{display:flex;flex-direction:column}aside{display:grid;grid-auto-flow:column;CONTAIN}
header{width:72px;height:12px}div{width:400px;height:34px}
EXTRA
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<section><header></header><aside><div></div></aside></section><article></article>';
const panel = host.firstChild.lastChild;
const a = panel.getBoundingClientRect();
const b = panel.firstChild.getBoundingClientRect();
const c = host.lastChild.getBoundingClientRect();
host.dataset.result = [a.width,a.height,b.width,b.height,c.x,c.width].join(',');
"#;
    for (rule, extra, expected) in [
        ("contain:inline-size", "", "72,34,400,34,72,228"),
        ("container:panel/inline-size", "", "72,34,400,34,72,228"),
        ("", "", "400,34,400,34,400,0"),
        ("contain:size", "", "NaN,NaN,NaN,NaN,NaN,NaN"),
        (
            "contain:inline-size",
            "aside{contain-intrinsic-width:110px}",
            "NaN,NaN,NaN,NaN,NaN,NaN",
        ),
        (
            "container:panel/inline-size",
            "@container panel (width > 20px){div{width:25px}}",
            "72,34,25,34,72,228",
        ),
        (
            "contain:inline-size",
            "body{writing-mode:vertical-rl}",
            "NaN,NaN,NaN,NaN,NaN,NaN",
        ),
    ] {
        let html = html.replace("CONTAIN", rule).replace("EXTRA", extra);
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let document = report["html"].as_str().expect("document");
        assert!(
            document.contains(&format!("data-result=\"{expected}\"")),
            "{rule} {extra} {document}"
        );
    }
}

fn expanded_width_by_id(model: &Value, id: &str) -> Option<f64> {
    let root = &model["components"][0]["root"];
    let element = expanded_element_by_id(root, id)?;
    style_entries(element, "width")
        .first()
        .and_then(|entry| style_length_px(entry))
}

fn expanded_width_state_by_id<'a>(model: &'a Value, id: &str) -> Option<&'a Value> {
    let root = &model["components"][0]["root"];
    let element = expanded_element_by_id(root, id)?;
    style_entries(element, "width")
        .first()
        .and_then(|entry| entry.get("value"))
}

fn document_container_size_evidence(report: &Value) -> Vec<f64> {
    report["layoutBridge"]["rounds"]
        .as_array()
        .into_iter()
        .flatten()
        .last()
        .into_iter()
        .flat_map(|round| {
            round["containerInlineSizes"]
                .as_object()
                .into_iter()
                .flatten()
        })
        .filter_map(|(_, width)| width.as_f64())
        .collect()
}

#[test]
fn container_query_flex_content_width_decides_at_desktop_and_mobile() {
    for (viewport, expected_card, expected_container) in
        [(1440.0, 100.0, 1340.0), (390.0, 40.0, 290.0)]
    {
        let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.shell{display:flex;width:100%}.side{width:100px;flex:none}
.content{flex:1;min-width:0;container-type:inline-size}
.card{height:20px}
@container (width >= 80rem){.card{width:100px}}
@container (width < 80rem){.card{width:40px}}
</style></head><body><main><div class="shell"><div class="side"></div><div class="content"><div id="card-target" class="card"></div></div></div></main></body></html>"#;
        let built_html = r#"<!doctype html><html><head><style>
body{margin:0}.shell{display:flex;width:100%}.side{width:100px;flex:none}
.content{flex:1;min-width:0;container-type:inline-size}
.card{height:20px}
@container (width >= 80rem){.card{width:100px}}
@container (width < 80rem){.card{width:40px}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
        let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<div class="shell"><div class="side"></div><div class="content"><div id="card-target" class="card"></div></div></div>';
const card = document.querySelector('.card');
host.dataset.width = String(card.getBoundingClientRect().width);
"#;
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, source_html, built_html, script, &[]);
        let static_out = root.join("static-expanded.json");
        let (static_response, static_stderr) = run_document_app_static_expand_viewport(
            root,
            "index.html#document",
            viewport,
            &static_out,
            &[],
        );
        assert_eq!(
            static_response["status"], "ok",
            "{static_stderr} {static_response}"
        );
        let static_model = expanded_model(&static_out);
        assert_eq!(
            expanded_width_by_id(&static_model, "card-target"),
            Some(expected_card),
            "static expansion at {viewport}: {static_model}"
        );

        let report_path = root.join("report.json");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_expand_viewport(
            root,
            "index.html#document",
            viewport,
            &out,
            &["--execution-report", report_path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let model = expanded_model(&out);
        assert_eq!(
            expanded_width_by_id(&model, "card-target"),
            Some(expected_card),
            "executed expansion at {viewport}: {model}"
        );
        let report = report_json(&report_path);
        let read = report["measurementReads"]["reads"]
            .as_array()
            .expect("reads")
            .iter()
            .find(|read| read["api"] == "getBoundingClientRect")
            .expect("rectangle read");
        assert_eq!(
            read["answer"]["width"].as_f64(),
            Some(expected_card),
            "{report}"
        );
        assert!(
            document_container_size_evidence(&report)
                .iter()
                .any(|width| (*width - expected_container).abs() < 0.25),
            "expected a proven {expected_container}px container in {report}"
        );
        assert_eq!(report["layoutBridge"]["converged"], true, "{report}");
    }
}

#[test]
fn container_query_named_container_uses_the_name_filter_with_not() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}.outer{container:content / inline-size;width:800px;display:block}
.inner{container-type:inline-size;width:600px;display:block}.card{height:20px}
@container content not (width < 650px){.card{width:80px}}
</style></head><body><main><div class="outer"><div class="inner"><div id="card-target" class="card"></div></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_viewport(root, "index.html#document", 1440.0, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    assert_eq!(
        expanded_width_by_id(&model, "card-target"),
        Some(80.0),
        "the named 800px outer container, not the unnamed 600px inner container, decides: {model}"
    );
}

#[test]
fn container_query_nested_containers_converge_in_two_size_rounds() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.shell{display:flex;width:800px}.side{width:200px;flex:none}
.outer{container:outer/inline-size;display:grid;flex:1;min-width:0;justify-items:start}
.inner{container:inner/inline-size;display:block;min-width:0}.card{height:20px}
@container outer (width > 500px){.inner{width:400px}}
@container inner (width > 300px){.card{width:70px}}
</style></head><body><main><div class="shell"><div class="side"></div><div class="outer"><div class="inner"><div id="card-target" class="card"></div></div></div></div></main></body></html>"#;
    let built_html = r#"<!doctype html><html><head><style>
body{margin:0}.shell{display:flex;width:800px}.side{width:200px;flex:none}
.outer{container:outer/inline-size;display:grid;flex:1;min-width:0;justify-items:start}
.inner{container:inner/inline-size;display:block;min-width:0}.card{height:20px}
@container outer (width > 500px){.inner{width:400px}}
@container inner (width > 300px){.card{width:70px}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<div class="shell"><div class="side"></div><div class="outer"><div class="inner"><div id="card-target" class="card"></div></div></div></div>';
host.dataset.width = String(document.querySelector('.card').getBoundingClientRect().width);
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, built_html, script, &[]);
    let static_out = root.join("static-expanded.json");
    let (static_response, static_stderr) = run_document_app_static_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &static_out,
        &[],
    );
    assert_eq!(
        static_response["status"], "ok",
        "{static_stderr} {static_response}"
    );
    let static_model = expanded_model(&static_out);
    assert_eq!(
        expanded_width_by_id(&static_model, "card-target"),
        Some(70.0),
        "nested static fixed point: {static_model}"
    );

    let report_path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &out,
        &["--execution-report", report_path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report_path);
    let rounds = report["layoutBridge"]["rounds"].as_array().expect("rounds");
    assert!(
        rounds
            .iter()
            .any(|round| round["containerQueryRounds"].as_u64() >= Some(3)),
        "outer and inner sizes need separate fixed-point rounds: {report}"
    );
}

#[test]
fn container_query_eight_sibling_containers_resolve_in_one_document() {
    let rows: String = (0..8)
        .map(|index| {
            format!(
                r#"<div class="shell"><div class="side"></div><div class="content"><div class="card" id="card-{index}"></div></div></div>"#
            )
        })
        .collect();
    let css = r#"body{margin:0}.shell{display:flex;width:100%}.side{width:100px;flex:none}
.content{flex:1;min-width:0;container-type:inline-size}.card{height:20px}
@container (width >= 80rem){.card{width:100px}}
@container (width < 80rem){.card{width:40px}}"#;
    let source_html = format!(
        "<!doctype html><html><head><style>\n{css}\n</style></head><body><main>{rows}</main></body></html>"
    );
    let built_html = format!(
        "<!doctype html><html><head><style>\n{css}\n</style></head><body><main></main><script type=\"module\" src=\"/assets/index.js\"></script></body></html>"
    );
    let script = format!(
        r#"
const host = document.querySelector('main');
host.innerHTML = '{rows}';
for (const card of document.querySelectorAll('.card')) {{
  card.dataset.width = String(card.getBoundingClientRect().width);
}}
"#
    );
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, &source_html, &built_html, &script, &[]);
    let static_out = root.join("static-expanded.json");
    let (static_response, static_stderr) = run_document_app_static_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &static_out,
        &[],
    );
    assert_eq!(
        static_response["status"], "ok",
        "{static_stderr} {static_response}"
    );
    let static_model = expanded_model(&static_out);
    for index in 0..8 {
        assert_eq!(
            expanded_width_by_id(&static_model, &format!("card-{index}")),
            Some(100.0),
            "sibling container {index} must resolve in one document: {static_model}"
        );
    }

    let report_path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &out,
        &["--execution-report", report_path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report_path);
    let rounds = report["layoutBridge"]["rounds"].as_array().expect("rounds");
    let last = rounds.last().expect("at least one round");
    assert_eq!(
        last["containerQueryFixedPoint"].as_bool(),
        Some(true),
        "{report}"
    );
    assert_eq!(
        last["containerQueryRounds"].as_u64(),
        Some(2),
        "independent sibling containers must converge in two rounds, not one round per container: {report}"
    );
    let sizes = last["containerInlineSizes"].as_object().expect("sizes");
    assert_eq!(sizes.len(), 8, "every sibling container proven: {report}");
    assert!(
        sizes.values().all(|width| width
            .as_f64()
            .is_some_and(|width| (width - 1340.0).abs() < 0.25)),
        "every container measures the shared flex content width: {report}"
    );
}

#[test]
fn container_query_nested_depth_three_resolves_within_depth_plus_one_rounds() {
    let css = r#"body{margin:0}
.c1{width:800px;container-type:inline-size}
.c2{width:50%;container-type:inline-size}
.c3{width:50%;container-type:inline-size}
@container (width >= 700px){.w1{width:600px}}
@container (width < 700px){.w1{width:200px}}
@container (width >= 250px){.w2{width:280px}}
@container (width < 250px){.w2{width:90px}}
@container (width >= 100px){.w3{width:50px}}
@container (width < 100px){.w3{width:20px}}"#;
    let markup = r#"<div class="c1"><div class="w1"><div class="c2"><div class="w2"><div class="c3"><div class="w3" id="target"></div></div></div></div></div></div>"#;
    let source_html = format!(
        "<!doctype html><html><head><style>\n{css}\n</style></head><body><main>{markup}</main></body></html>"
    );
    let built_html = format!(
        "<!doctype html><html><head><style>\n{css}\n</style></head><body><main></main><script type=\"module\" src=\"/assets/index.js\"></script></body></html>"
    );
    let script = format!(
        r#"
const host = document.querySelector('main');
host.innerHTML = '{markup}';
host.dataset.width = String(document.querySelector('.w3').getBoundingClientRect().width);
"#
    );
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, &source_html, &built_html, &script, &[]);
    let static_out = root.join("static-expanded.json");
    let (static_response, static_stderr) = run_document_app_static_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &static_out,
        &[],
    );
    assert_eq!(
        static_response["status"], "ok",
        "{static_stderr} {static_response}"
    );
    let static_model = expanded_model(&static_out);
    assert_eq!(
        expanded_width_by_id(&static_model, "target"),
        Some(50.0),
        "c1=800 decides w1=600, c2=300 decides w2=280, c3=140 decides w3=50: {static_model}"
    );

    let report_path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &out,
        &["--execution-report", report_path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report_path);
    let rounds = report["layoutBridge"]["rounds"].as_array().expect("rounds");
    let last = rounds.last().expect("at least one round");
    assert_eq!(
        last["containerQueryFixedPoint"].as_bool(),
        Some(true),
        "{report}"
    );
    let container_rounds = last["containerQueryRounds"].as_u64().expect("round count");
    assert!(
        container_rounds <= 4,
        "a depth-3 chain must converge within depth+1 rounds, got {container_rounds}: {report}"
    );
    let sizes = last["containerInlineSizes"].as_object().expect("sizes");
    assert_eq!(sizes.len(), 3, "all three nesting levels proven: {report}");
    let mut sorted: Vec<f64> = sizes.values().filter_map(|width| width.as_f64()).collect();
    sorted.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    assert!(
        sorted
            .iter()
            .zip([140.0, 300.0, 800.0])
            .all(|(actual, expected)| (*actual - expected).abs() < 0.25),
        "nested sizes 140/300/800, got {sorted:?}: {report}"
    );
}

#[test]
fn unprovable_container_does_not_taint_unrelated_sibling_containers() {
    let css = r#"body{margin:0}
.shell{display:flex;width:100%}.side{width:100px;flex:none}
.content{flex:1;min-width:0;container-type:inline-size}
@keyframes narrow{from{width:500px}to{width:600px}}
.unstable{flex:1;min-width:0;container-type:inline-size;animation:narrow 1s}
.card{height:20px}
@container (width >= 80rem){.card{width:100px}}
@container (width < 80rem){.card{width:40px}}"#;
    let unstable_row = r#"<div class="shell"><div class="side"></div><div class="unstable"><div class="card" id="card-unstable"></div></div></div>"#;
    let stable_row = r#"<div class="shell"><div class="side"></div><div class="content"><div class="card" id="card-stable"></div></div></div>"#;
    let source_html = format!(
        "<!doctype html><html><head><style>\n{css}\n</style></head><body><main>{unstable_row}{stable_row}</main></body></html>"
    );
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, &source_html, &source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_viewport(root, "index.html#document", 1440.0, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    assert_eq!(
        expanded_width_by_id(&model, "card-stable"),
        Some(100.0),
        "the animation-driven container must not taint the unrelated sibling row: {model}"
    );
    let unstable =
        expanded_width_state_by_id(&model, "card-unstable").expect("unstable card width");
    assert_eq!(
        unstable["kind"], "unresolved",
        "the unprovable container's own descendants stay unresolved: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_when_inline_style_can_override_it() {
    let source_html = r##"<!doctype html><html><head><style>
body{margin:0}.content{container-type:inline-size;width:500px;display:block}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="content" style="width:100px"><div id="card-target" class="card"></div></div></main></body></html>"##;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "the inline width overrides the stylesheet width, so the stylesheet alone is not proof: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_when_an_animation_can_change_it() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}@keyframes narrow{from{width:100px}to{width:100px}}
.content{container-type:inline-size;width:500px;display:block;animation:narrow 1s}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "the cascade winner is not the used width while a keyframe can override it: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_when_an_animation_has_opaque_layout_effects() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}@keyframes shift{from{content-visibility:visible}to{content-visibility:auto}}
.content{container-type:inline-size;width:500px;display:block;animation:shift 1s}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "content-visibility is outside the model and can affect layout, so its keyframe effect invalidates compile-time width proof: {model}"
    );
}

#[test]
fn container_query_compile_width_ignores_an_animation_of_a_paint_only_property() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}@keyframes fade{from{opacity:0}to{opacity:1}}
.content{container-type:inline-size;width:500px;display:block;animation:fade 1s}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    assert_eq!(
        expanded_width_by_id(&model, "card-target"),
        Some(42.0),
        "opacity cannot change the container's inline size, so its animation must not erase width proof: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_when_parent_layout_can_be_overridden() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.parent{display:block;width:100px}.content{container-type:inline-size;width:500px;display:block}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="parent" style="display:flex"><div class="content"><div id="card-target" class="card"></div></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "the raw stylesheet display of the parent is not proof that the child cannot be a flex item: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_when_writing_mode_can_be_overridden() {
    let source_html = r#"<!doctype html><html style="writing-mode:vertical-rl"><head><style>
body{margin:0}.content{container-type:inline-size;width:500px;display:block}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "the raw horizontal writing-mode cascade is not proof when inline evidence can make the inline axis vertical: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_for_a_prefixed_writing_mode() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0;-webkit-writing-mode:vertical-rl}.content{container-type:inline-size;width:500px;display:block}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "a prefixed writing-mode declaration is unresolved axis evidence, not proof of horizontal-tb: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_when_root_font_size_can_be_animated() {
    let source_html = r#"<!doctype html><html><head><style>
@keyframes small{from{font-size:10px}to{font-size:10px}}
html{font-size:20px;animation:small 1s}body{margin:0}.content{container-type:inline-size;width:500px;display:block}.card{width:17px;height:20px}
@container (min-width:30rem){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "an animated root font size makes the rem query threshold unresolved: {model}"
    );
}

#[test]
fn container_query_compile_width_uses_the_unclamped_root_font_size_for_rem() {
    let source_html = r#"<!doctype html><html><head><style>
html{font-size:5px}body{margin:0}.content{container-type:inline-size;width:500px;display:block}.card{width:17px;height:20px}
@container (min-width:90rem){.card{width:42px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    for (hard_px, logical_px) in [(0, 12), (12, 0)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, source_html, source_html, "", &[]);
        let inputs = root.join("inputs.json");
        std::fs::write(
            &inputs,
            format!(
                r#"{{"defaultState":"default","states":{{"default":{{"environment":{{"fontMinimums":{{"hardPx":{hard_px},"logicalPx":{logical_px}}}}}}}}}}}"#
            ),
        )
        .expect("inputs");
        let inputs = inputs.to_str().expect("utf-8 inputs path");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_static_expand_size(
            root,
            "index.html#document",
            None,
            None,
            &out,
            &["--inputs", inputs],
        );
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        let model = expanded_model(&out);
        assert_eq!(
            expanded_width_by_id(&model, "card-target"),
            Some(42.0),
            "Chrome fact check with fontMinimums hard={hard_px}/logical={logical_px}: root font-size:5px computes higher under either minimum, but rem lengths and the container query still use the unclamped 5px, so 90rem is 450px and the 500px query matches: {model}"
        );
    }
}

#[test]
fn container_query_resolution_stays_unknown_when_inline_style_can_create_a_nearer_container() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.outer{container-type:inline-size;width:500px;display:block}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="outer"><div class="inner" style="container-type:inline-size"><div id="card-target" class="card"></div></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "the nearer inline container must block evaluation instead of skipping to the outer container: {model}"
    );
}

#[test]
fn container_query_compile_width_stays_unproven_through_display_contents() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.grand{display:flex;width:100px}.parent{display:contents}.content{container-type:inline-size;width:500px;display:block}.card{height:20px}
@container (min-width:300px){.card{width:42px}}
</style></head><body><main><div class="grand"><div class="parent"><div class="content"><div id="card-target" class="card"></div></div></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_size(root, "index.html#document", None, None, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "display:contents does not generate a protecting parent box; the flex grandparent can still squeeze the item: {model}"
    );
}

#[test]
fn container_query_layout_fixed_point_does_not_invent_a_missing_viewport_dimension() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.content{container-type:inline-size;width:100%;display:block}.card{height:20px}
@container (min-width:500px){.card{width:100px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    for (width, height) in [(None, None), (Some(1440.0), None)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, source_html, source_html, "", &[]);
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_static_expand_size(
            root,
            "index.html#document",
            width,
            height,
            &out,
            &[],
        );
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        let model = expanded_model(&out);
        let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
        assert_eq!(width["kind"], "unresolved", "{model}");
        assert!(
            width["reason"]
                .as_str()
                .expect("reason")
                .contains("content-box inline size"),
            "an absent viewport dimension is unknown, not an arbitrary 1440x920 layout input: {width}"
        );
    }
}

#[test]
fn container_query_layout_width_stays_unproven_when_opaque_layout_evidence_is_undecided() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.content{container-type:inline-size;width:100%;display:block}.card{height:20px}
@media (unknown){.content{content-visibility:auto}}
@container (min-width:500px){.card{width:100px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_viewport(root, "index.html#document", 1440.0, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "an unresolved content-visibility rule is opaque layout evidence and must taint the layout width proof: {model}"
    );
}

#[test]
fn container_query_layout_width_stays_unproven_when_writing_mode_is_undecided() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.content{container-type:inline-size;width:100%;display:block}.card{height:20px}
@media (unknown){.content{writing-mode:vertical-rl}}
@container (min-width:500px){.card{width:100px}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_viewport(root, "index.html#document", 1440.0, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(
        width["kind"], "unresolved",
        "an unresolved writing-mode rule cannot leave the layout proof on the horizontal axis: {model}"
    );
}

#[test]
fn container_query_layout_width_stays_unproven_when_a_classic_scrollbar_can_consume_space() {
    for (overflow, should_apply) in [("scroll", false), ("hidden", true)] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}.content{{container-type:inline-size;width:100%;display:block;overflow-y:{overflow}}}
.card{{height:20px}}
@container (min-width:500px){{.card{{width:100px}}}}
</style></head><body><main><div class="content"><div id="card-target" class="card"></div></div></main></body></html>"#
        );
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, "", &[]);
        let out = root.join("expanded.json");
        let (response, stderr) =
            run_document_app_static_expand_viewport(root, "index.html#document", 1440.0, &out, &[]);
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        let model = expanded_model(&out);
        let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
        if should_apply {
            assert_eq!(
                expanded_width_by_id(&model, "card-target"),
                Some(100.0),
                "overflow-y:hidden has no automatic classic gutter: {model}"
            );
        } else {
            assert_eq!(width["kind"], "unresolved", "{model}");
            assert!(
                width["reason"]
                    .as_str()
                    .expect("reason")
                    .contains("content-box inline size"),
                "overflow-y:scroll can consume inline size with classic scrollbars: {width}"
            );
        }
    }
}

#[test]
fn container_query_size_stays_unproven_when_an_unresolved_sibling_participates() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.shell{display:flex;width:100%;container-type:inline-size}.side{flex:none}
.content{display:grid;flex:1;min-width:0;container-type:inline-size}.card{height:20px}
@container (width > 1em){.side{width:240px}}
@container (min-width:1px){.card{width:100px}}
</style></head><body><main><div class="shell"><div class="side"></div><div class="content"><div id="card-target" class="card"></div></div></div></main></body></html>"#;
    let built_html = r#"<!doctype html><html><head><style>
body{margin:0}.shell{display:flex;width:100%;container-type:inline-size}.side{flex:none}
.content{display:grid;flex:1;min-width:0;container-type:inline-size}.card{height:20px}
@container (width > 1em){.side{width:240px}}
@container (min-width:1px){.card{width:100px}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<div class="shell"><div class="side"></div><div class="content"><div id="card-target" class="card"></div></div></div>';
host.dataset.width = String(document.querySelector('.card').getBoundingClientRect().width);
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, built_html, script, &[]);
    let report_path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &out,
        &["--execution-report", report_path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let model = expanded_model(&out);
    let width = expanded_width_state_by_id(&model, "card-target").expect("card width state");
    assert_eq!(width["kind"], "unresolved", "{model}");
    assert!(
        width["reason"]
            .as_str()
            .expect("reason")
            .contains("content-box inline size"),
        "{width}"
    );
    let report = report_json(&report_path);
    let content =
        find_element_by_class(&model["components"][0]["root"], "content").expect("content element");
    let content_id = content["id"].as_str().expect("content id");
    assert!(
        report["layoutBridge"]["rounds"]
            .as_array()
            .into_iter()
            .flatten()
            .all(|round| round["containerInlineSizes"].get(content_id).is_none()),
        "the unresolved sibling must prevent the content width proof: {report}"
    );
    let read = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads")
        .iter()
        .find(|read| read["api"] == "getBoundingClientRect")
        .expect("rectangle read");
    assert_eq!(read["status"], "unknown", "{report}");
}

#[test]
fn undecided_container_rule_keeps_the_layout_read_guard() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.content{box-sizing:border-box;display:grid;width:800px;min-width:800px;max-width:800px;container-type:inline-size}
.spacer{height:10px}.card{width:40px;height:20px}
@container (width > 500px) and (width > 1em){.spacer{height:50px}}
</style></head><body><main><div class="content"><div class="spacer"></div><div id="card-target" class="card"></div></div></main></body></html>"#;
    let built_html = r#"<!doctype html><html><head><style>
body{margin:0}.content{box-sizing:border-box;display:grid;width:800px;min-width:800px;max-width:800px;container-type:inline-size}
.spacer{height:10px}.card{width:40px;height:20px}
@container (width > 500px) and (width > 1em){.spacer{height:50px}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<div class="content"><div class="spacer"></div><div id="card-target" class="card"></div></div>';
void document.querySelector('.card').getBoundingClientRect();
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, built_html, script, &[]);
    let report_path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &out,
        &["--execution-report", report_path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report_path);
    let read = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads")
        .iter()
        .find(|read| read["api"] == "getBoundingClientRect")
        .expect("rectangle read");
    assert_eq!(read["status"], "unknown", "{report}");
    let last = report["layoutBridge"]["rounds"]
        .as_array()
        .expect("rounds")
        .last()
        .expect("round");
    let evidence = last["unresolvedMeasurementEvidence"]
        .as_array()
        .expect("evidence");
    assert!(
        evidence.iter().any(|entry| entry["reasons"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|reason| reason.contains("container-type"))),
        "an undecided layout-affecting rule must retain the containment guard: {report}"
    );
    assert_eq!(report["layoutBridge"]["converged"], true, "{report}");
}

#[test]
fn read_time_rectangles_prioritize_a_blocked_dimension_after_other_writes() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}main{display:grid;grid-template-columns:var(--track,auto) 1fr}
section{width:46px;height:22px}aside{width:16px;height:20px}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<section></section><aside></aside>';
host.style.setProperty('--unrelated', host.getBoundingClientRect().width + 'px');
const a = host.firstChild.getBoundingClientRect();
MUTATION
const b = host.lastChild.getBoundingClientRect();
host.style.setProperty('--track', (a.width + b.width) + 'px');
host.dataset.result = [a.width,b.width].join(',');
"#;
    for (mutation, expected) in [
        ("", "46,16"),
        ("host.firstChild.style.width='88px';", "NaN,16"),
    ] {
        let script = script.replace("MUTATION", mutation);
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, html, html, &script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let document = report["html"].as_str().expect("document");
        assert!(
            document.contains(&format!("data-result=\"{expected}\"")),
            "{document}"
        );
        assert!(report.get("readTimeSnapshot").is_none());
        let reads = &report["measurementReads"]["reads"];
        assert_eq!(reads[0]["status"], "unknown", "{reads}");
        assert_eq!(reads[2]["readTime"], true, "{reads}");
        if mutation.is_empty() {
            assert!(document.contains("--track: 62px"), "{document}");
            assert_eq!(reads[1]["readTime"], true);
        } else {
            assert!(document.contains("--track: NaNpx"), "{document}");
            assert_eq!(reads[1]["status"], "unknown");
        }
    }
}

#[test]
fn mask_layers_preserve_paint_evidence_without_blocking_scroll_measurements() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.pane{width:60px;height:30px;overflow:scroll;mask-image:linear-gradient(black,transparent);mask-repeat:no-repeat;mask-composite:intersect;-webkit-mask-image:linear-gradient(black,transparent);-webkit-mask-composite:source-in;-webkit-mask-repeat:no-repeat}.inner{width:100px;height:90px}';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const pane = document.createElement('div');
pane.className = 'pane';
const inner = document.createElement('div');
inner.className = 'inner';
pane.appendChild(inner);
root.appendChild(pane);
document.body.appendChild(root);
root.dataset.measured = [pane.clientHeight,pane.scrollHeight,pane.getBoundingClientRect().width].join(',');
"#,
    );
    let out = directory.path().join("model.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-measured"]["value"],
        "30,90,60",
        "{}",
        report_json(&report)["measurementReads"]
    );
    let pane = find_element_by_class(&root, "pane").expect("pane");
    for property in [
        "mask-image",
        "mask-repeat",
        "mask-composite",
        "-webkit-mask-image",
        "-webkit-mask-composite",
        "-webkit-mask-repeat",
    ] {
        assert!(
            pane["unmodeledStyle"]
                .as_array()
                .expect("paint evidence")
                .iter()
                .any(|s| s["cssProperty"] == property
                    && s["affectsPaint"] == true
                    && s["affectsLayout"] == false),
            "{property}: {}",
            pane["unmodeledStyle"]
        );
        assert!(
            pane["unresolvedStyle"]
                .as_array()
                .expect("unsupported paint")
                .iter()
                .any(|s| s["reason"] == format!("unmodeled property {property}")),
            "{property}"
        );
    }
}

#[test]
fn animation_geometry_requires_known_paint_only_keyframes() {
    for inline in [false, true] {
        for (animation, frames, known) in [
            (
                "pulse 2s infinite",
                "@keyframes pulse{0%{box-shadow:0 0 red}to{box-shadow:0 0 5px blue}}",
                true,
            ),
            ("pulse 2s", "@keyframes pulse{to{opacity:.5}}", true),
            (
                "pulse 2s, move 1s",
                "@keyframes pulse{to{color:red}} @keyframes move{to{margin-left:3px}}",
                false,
            ),
            (
                "pulse 2s",
                "@keyframes pulse{to{transform:scale(2)}}",
                false,
            ),
            ("pulse 2s", "@keyframes pulse{to{filter:blur(2px)}}", true),
            (
                "pulse 2s",
                "@keyframes pulse{to{opacity:.5}} @media (min-width:1px){@keyframes pulse{to{height:40px}}}",
                false,
            ),
            ("pulse 2s", "@keyframes pulse{to{--distance:80px}}", false),
            // CSS Animations 1 §4.1: no matching keyframes rule means the animation
            // does not execute, so a complete cascade has nothing to guard.
            ("pulse 2s", "", true),
        ] {
            let declaration = format!("animation:{animation};");
            let (sheet_rule, inline_rule) = if inline {
                ("", declaration.as_str())
            } else {
                (declaration.as_str(), "")
            };
            let directory = tempfile::tempdir().expect("fixture");
            write_fixture(
                directory.path(),
                &format!(
                    r#"
const style=document.createElement('style');
style.textContent='.row{{width:73px;height:10px;{sheet_rule}}} {frames}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row';
if ('{inline_rule}') row.setAttribute('style','{inline_rule}');
root.appendChild(row);
document.body.appendChild(root);
root.dataset.measured=String(row.getBoundingClientRect().width);
"#
                ),
            );
            let out = directory.path().join("out.json");
            let report = directory.path().join("report.json");
            let (result, err) = run_execute_with_report(directory.path(), &out, &report);
            assert_eq!(result["execution"]["status"], "executed", "{err}");
            let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
            let main = find_element_by_tag(&root, "main").expect("main");
            let row = find_element_by_class(&root, "row").expect("row");
            assert_eq!(
                main["props"]["data-measured"]["value"],
                if known { "73" } else { "NaN" },
                "inline={inline} {animation} {frames} {} {} {}",
                report_json(&report)["measurementReads"],
                row["unmodeledStyle"],
                row["unresolvedStyle"]
            );
        }
    }
}

#[test]
fn substituted_animation_name_allows_paint_only_keyframes() {
    for (custom, animation, expected) in [
        ("--rise:fade 200ms ease-out both", "var(--rise)", "73"),
        ("--rise:fade 200ms ease-out both", "var(--missing)", "NaN"),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style=document.createElement('style');
style.textContent='.row{{width:73px;height:10px;{custom};animation:{animation};}} @keyframes fade{{to{{opacity:.5;color:red}}}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row';
root.appendChild(row);
document.body.appendChild(root);
root.dataset.measured=String(row.getBoundingClientRect().width);
"#
            ),
        );
        let out = directory.path().join("out.json");
        let report = directory.path().join("report.json");
        let (result, err) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(result["execution"]["status"], "executed", "{err}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        let row = find_element_by_class(&root, "row").expect("row");
        assert_eq!(
            main["props"]["data-measured"]["value"],
            expected,
            "{custom} {animation}: {} {}",
            report_json(&report)["measurementReads"],
            row["unmodeledStyle"]
        );
        if expected == "73" {
            assert!(
                row["unmodeledStyle"].as_array().is_some_and(|styles| {
                    styles.iter().any(|style| {
                        style["cssProperty"] == "animation"
                            && style["substitutedValue"] == "fade 200ms ease-out both"
                    })
                }),
                "substituted animation winner: {}",
                row["unmodeledStyle"]
            );
        }
    }
}

/// Offset widths of an animated row and its sibling, for animation declarations whose
/// effects the scoping must bound without the broad layout guard. `offsetWidth` is a
/// layout metric: transform keyframes never change it, layout keyframes always can.
#[test]
fn animation_competition_and_missing_keyframes_scope_by_spec_rules() {
    for (css, expected) in [
        // The shorthand resets every lane at its own cascade position and the longhand
        // restates the same name, so either ordering animates transform keyframes only.
        (
            ".row{width:73px;height:10px;animation:spin 1s infinite;animation-name:spin} .after{width:29px;height:10px} @keyframes spin{to{transform:rotate(360deg)}}",
            "73,29",
        ),
        // A timing-only override agrees on the keyframes under every ordering.
        (
            ".row{width:73px;height:10px;animation:spin 1s infinite;animation-duration:2s} .after{width:29px;height:10px} @keyframes spin{to{transform:rotate(360deg)}}",
            "73,29",
        ),
        // The name override disagrees across orderings and one side animates width.
        (
            ".row{width:73px;height:10px;animation:spin 1s infinite;animation-name:grow} .after{width:29px;height:10px} @keyframes spin{to{transform:rotate(360deg)}} @keyframes grow{to{width:150px}}",
            "NaN,NaN",
        ),
        // The timing-function lane never changes which properties keyframes can reach.
        (
            ".row{width:73px;height:10px;animation:spin 1s infinite;animation-timing-function:ease-in} .after{width:29px;height:10px} @keyframes spin{to{transform:rotate(360deg)}}",
            "73,29",
        ),
        // Vendor-prefixed aliases of one declaration are the same animation either way.
        (
            ".row{width:73px;height:10px;-webkit-animation:spin 1s infinite;animation:spin 1s infinite} .after{width:29px;height:10px} @keyframes spin{to{transform:rotate(360deg)}}",
            "73,29",
        ),
        // Distinct prefixed values cannot be ordered locally, and one animates width.
        (
            ".row{width:73px;height:10px;-webkit-animation:spin 1s infinite;animation:grow 1s infinite} .after{width:29px;height:10px} @keyframes spin{to{transform:rotate(360deg)}} @keyframes grow{to{width:150px}}",
            "NaN,NaN",
        ),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style=document.createElement('style');
style.textContent='{}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row';
const after=document.createElement('div');
after.className='after';
root.appendChild(row);
root.appendChild(after);
document.body.appendChild(root);
root.dataset.measured=[row.offsetWidth,after.offsetWidth].join(',');
"#,
                css
            ),
        );
        let out = directory.path().join("out.json");
        let report = directory.path().join("report.json");
        let (result, err) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(result["execution"]["status"], "executed", "{err}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        let row = find_element_by_class(&root, "row").expect("row");
        assert_eq!(
            main["props"]["data-measured"]["value"],
            expected,
            "{css}: {} {}",
            report_json(&report)["measurementReads"],
            row["unmodeledStyle"]
        );
    }
}

fn write_transform_animation_fixture(animation: &str) -> (tempfile::TempDir, Value, Value, String) {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        &format!(
            r#"
const style=document.createElement('style');
style.textContent='.pane{{overflow:auto;width:100px;height:80px;}} .row{{width:73px;height:10px;animation:{animation};}} .after{{width:29px;height:10px;}} @keyframes move{{to{{transform:translateX(12px)}}}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const pane=document.createElement('div');
pane.className='pane';
const row=document.createElement('div');
row.className='row';
const after=document.createElement('div');
after.className='after';
pane.appendChild(row);
pane.appendChild(after);
root.appendChild(pane);
document.body.appendChild(root);
const rect=row.getBoundingClientRect();
root.dataset.measured=[after.getBoundingClientRect().width,rect.width,row.offsetWidth,row.clientWidth,pane.scrollWidth].join(',');
"#
        ),
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    (directory, root, report_json(&report), err)
}

#[test]
fn transform_animation_scopes_rects_scroll_sizes_and_untransformed_metrics() {
    for animation in ["move 2s", "move 200ms forwards", "move 1s infinite"] {
        let (_directory, root, report, _) = write_transform_animation_fixture(animation);
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-measured"]["value"], "29,NaN,73,73,NaN",
            "{animation}: {}",
            report["measurementReads"]
        );
    }
}

#[test]
fn paused_transform_animation_is_not_finished() {
    let (_directory, root, report, _) = write_transform_animation_fixture("move 200ms paused");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-measured"]["value"], "29,NaN,73,73,NaN",
        "{}",
        report["measurementReads"]
    );
}

#[test]
fn finished_fill_none_layout_animation_has_no_effect() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const style=document.createElement('style');
style.textContent='.row{width:73px;height:10px;animation:grow 200ms;} .after{width:29px;height:10px;} @keyframes grow{from{width:1px}to{width:150px}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row';
const after=document.createElement('div');
after.className='after';
root.appendChild(row);
root.appendChild(after);
document.body.appendChild(root);
root.dataset.measured=[row.getBoundingClientRect().width,after.getBoundingClientRect().width].join(',');
"#,
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-measured"]["value"],
        "73,29",
        "reads={} timeStates={} row={}",
        report_json(&report)["measurementReads"],
        report_json(&report)["timeStates"],
        find_element_by_class(&root, "row").expect("row")["unmodeledStyle"]
    );
}

#[test]
fn finished_longhand_layout_animation_has_no_effect() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const style=document.createElement('style');
style.textContent='.row{width:73px;height:10px;animation-name:grow;animation-duration:200ms;} .after{width:29px;height:10px;} @keyframes grow{from{width:1px}to{width:150px}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row';
const after=document.createElement('div');
after.className='after';
root.appendChild(row);
root.appendChild(after);
document.body.appendChild(root);
root.dataset.measured=[row.getBoundingClientRect().width,after.getBoundingClientRect().width].join(',');
"#,
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-measured"]["value"],
        "73,29",
        "{}",
        report_json(&report)["measurementReads"]
    );
}

#[test]
fn competing_longhand_timing_keeps_the_layout_guard() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const style=document.createElement('style');
style.textContent='.row{width:73px;height:10px;animation:grow 200ms;} .slower{animation-duration:1000000s;} @keyframes grow{from{width:1px}to{width:150px}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row slower';
root.appendChild(row);
document.body.appendChild(root);
root.dataset.measured=String(row.getBoundingClientRect().width);
"#,
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-measured"]["value"],
        "NaN",
        "{}",
        report_json(&report)["measurementReads"]
    );
}

#[test]
fn animation_finishedness_is_bounded_by_the_mutation_quiet_window() {
    // The element is inserted by a timer at virtual time 400, so its animation starts at
    // 400 and the screen settles at 900. The 400ms animation ends at 800 (before settle)
    // while the 800ms one ends at 1200 (still running at settle) even though both end
    // before the absolute settle clock in delay+time arithmetic that ignores the start.
    for (duration, expected) in [("400ms", "73"), ("800ms", "NaN")] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style=document.createElement('style');
style.textContent='.row{{width:73px;height:10px;animation:grow {duration};}} @keyframes grow{{from{{width:1px}}to{{width:150px}}}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
setTimeout(()=>{{
  const row=document.createElement('div');
  row.className='row';
  root.appendChild(row);
  root.dataset.measured=String(row.getBoundingClientRect().width);
}},400);
"#
            ),
        );
        let out = directory.path().join("out.json");
        let report = directory.path().join("report.json");
        let (result, err) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(result["execution"]["status"], "executed", "{err}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-measured"]["value"],
            expected,
            "{duration}: reads={} timeStates={}",
            report_json(&report)["measurementReads"],
            report_json(&report)["timeStates"]
        );
    }
}

fn write_animation_clock_fixture(
    root: &Path,
    initial_rule: &str,
    initial_checked: &str,
    write: &str,
) {
    write_fixture(
        root,
        &r#"
const style=document.createElement('style');
style.textContent='input{display:none}.box{width:73px;height:10px;}INITIAL_RULE@keyframes grow{from{width:1px}to{width:150px}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const input=document.createElement('input');
input.type='checkbox';
INITIAL_CHECKED
const box=document.createElement('div');
box.className='box';
root.appendChild(input);
root.appendChild(box);
document.body.appendChild(root);
setTimeout(()=>{
WRITE
  void box.getBoundingClientRect().width;
},200);
"#
        .replace("INITIAL_RULE", initial_rule)
        .replace("INITIAL_CHECKED", initial_checked)
        .replace("WRITE", write),
    );
}

fn run_execute_at_time(root: &Path, out: &Path, report: &Path, time_ms: &str) -> (Value, String) {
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

fn assert_animation_clock_settles_at(out: &Path, report: &Path, time_ms: u64) {
    let model = expanded_model(out);
    let time = &model["executedDocument"]["time"];
    assert_eq!(time["selection"]["id"], "settle", "{model}");
    assert_eq!(time["selection"]["timeMs"], time_ms, "{model}");
    assert_eq!(time["selection"]["quietMs"], 500, "{model}");
    let report = report_json(report);
    let read = &report["measurementReads"]["reads"][0];
    assert_eq!(read["status"], "known", "{report}");
    assert_eq!(read["answer"]["width"], 73, "{report}");
}

#[test]
fn control_write_moves_the_animation_settle_clock() {
    // The property write at t=200 has no mutation record, but it makes `:checked` match
    // and starts the 400ms width animation. The document is therefore quiet only from
    // t=200, so settle is t=700; at t=500 the same animation would still be running.
    let directory = tempfile::tempdir().expect("fixture");
    write_animation_clock_fixture(
        directory.path(),
        "input:checked~.box{animation:grow 400ms;}",
        "",
        "  input.checked=true;\n",
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_at_time(directory.path(), &out, &report, "700");
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    assert_animation_clock_settles_at(&out, &report, 700);
}

#[test]
fn cssom_write_moves_the_animation_settle_clock() {
    // The control is already checked in the initial DOM. Inserting the matching rule at
    // t=200 is the write that starts the same animation, so it owns the quiet clock.
    let directory = tempfile::tempdir().expect("fixture");
    write_animation_clock_fixture(
        directory.path(),
        "",
        "input.checked=true;\n",
        "  style.sheet.insertRule('input:checked~.box{animation:grow 400ms;}', style.sheet.cssRules.length);\n",
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_at_time(directory.path(), &out, &report, "700");
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    assert_animation_clock_settles_at(&out, &report, 700);
}

#[test]
fn unchanged_control_state_does_not_move_the_settle_clock() {
    let directory = tempfile::tempdir().expect("fixture");
    write_animation_clock_fixture(
        directory.path(),
        "input:checked~.box{animation:grow 400ms;}",
        "",
        "",
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_at_time(directory.path(), &out, &report, "500");
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    assert_animation_clock_settles_at(&out, &report, 500);
}

#[test]
fn active_layout_property_animation_keeps_the_broad_layout_guard() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const style=document.createElement('style');
style.textContent='.row{width:73px;height:10px;animation:grow 2s;} .after{width:29px;height:10px;} @keyframes grow{to{width:150px}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.className='row';
const after=document.createElement('div');
after.className='after';
root.appendChild(row);
root.appendChild(after);
document.body.appendChild(root);
root.dataset.measured=[row.getBoundingClientRect().width,after.getBoundingClientRect().width].join(',');
"#,
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (result, err) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(result["execution"]["status"], "executed", "{err}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-measured"]["value"],
        "NaN,NaN",
        "{}",
        report_json(&report)["measurementReads"]
    );
}

#[test]
fn only_an_uncontested_inline_animation_name_reset_allows_geometry() {
    for (inline, rule, expected) in [
        ("transition-duration:0s;animation-name:none;", "", "73"),
        ("animation-name:none;", "animation: none !important;", "73"),
        ("animation-name: grow;", "", "73"),
        (
            "animation-name:none;",
            "animation-name:grow!important;",
            "NaN",
        ),
        (
            "animation-name:none;",
            "animation:grow 1s!important;",
            "NaN",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style=document.createElement('style');
style.textContent='@keyframes grow{{to{{width:150px}}}} .row{{width:73px;height:10px;{rule}}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const row=document.createElement('div');
row.setAttribute('style','{inline}');
row.className='row';
root.appendChild(row);
document.body.appendChild(root);
root.dataset.measured=String(row.getBoundingClientRect().width);
"#
            ),
        );
        let out = directory.path().join("model.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-measured"]["value"],
            expected,
            "{inline} {rule}: {}",
            report_json(&report)["measurementReads"]
        );
    }
}

#[test]
fn in_flow_calculated_heights_require_a_definite_content_box() {
    for (height, expected) in [("32px", "24,24"), ("40px", "32,32"), ("auto", "NaN,NaN")] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style = document.createElement('style');
style.textContent = 'main {{ display:flex; flex-direction:column }} .parent {{ display:inline-flex; height:{height}; box-sizing:border-box; padding:3px; border-bottom:1px solid black }} .child {{ height:calc(100% - 1px); box-sizing:border-box; width:50px }}';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const parent = document.createElement('div');
parent.className = 'parent';
const child = document.createElement('div');
child.className = 'child';
parent.appendChild(child);
root.appendChild(parent);
document.body.appendChild(root);
root.dataset.measured = [child.offsetHeight, child.getBoundingClientRect().height].join(',');
"#
            ),
        );
        let out = directory.path().join("model.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-measured"]["value"],
            expected,
            "{height}: {}",
            report_json(&report)["measurementReads"]
        );
        let child = find_element_by_class(&root, "child").expect("child");
        assert!(
            child["style"]
                .as_array()
                .expect("style")
                .iter()
                .any(|d| d["property"] == "height"
                    && d["from"]["text"]
                        .as_str()
                        .is_some_and(|s| s.contains("calc(100% - 1px)"))),
            "{}",
            child["style"]
        );
    }
}

#[test]
fn contained_scroll_viewport_separates_outer_geometry_from_unknown_contents() {
    for (parent, pane, inner, expected) in [
        ("", "", "height:20px", "80,76,80,80"),
        ("", "", "height:200px", "80,76,80,80"),
        (
            "",
            "",
            "height:max-content;content-visibility:auto;contain-intrinsic-size:auto 10rem",
            "80,76,80,80",
        ),
        (
            "",
            "",
            "position:fixed;top:500px;height:200px",
            "80,76,80,80",
        ),
        (
            "",
            "",
            "position:absolute;top:500px;height:200px",
            "80,76,80,80",
        ),
        (
            "display:flex;flex-direction:column;height:60px",
            "flex-shrink:0",
            "height:200px",
            "80,76,80,80",
        ),
        (
            "display:flex;flex-direction:column;height:60px",
            "",
            "height:200px",
            "NaN,NaN,NaN,NaN",
        ),
        ("", "height:auto", "height:20px", "NaN,NaN,NaN,NaN"),
        ("", "overflow:visible", "height:200px", "NaN,NaN,NaN,NaN"),
        (
            "",
            "width:var(--missing)",
            "height:200px",
            "NaN,NaN,NaN,NaN",
        ),
        (
            "",
            "overflow:scroll;scrollbar-gutter:stable",
            "height:200px",
            "80,76,80,80",
        ),
        ("", "max-height:70px", "height:200px", "NaN,NaN,NaN,NaN"),
        ("", "height:auto", "height:200px", "NaN,NaN,NaN,NaN"),
        ("", "height:max-content", "height:20px", "NaN,NaN,NaN,NaN"),
        ("", "height:100%", "height:200px", "NaN,NaN,NaN,NaN"),
        ("", "contain:strict", "height:200px", "NaN,NaN,NaN,NaN"),
        (
            "",
            "writing-mode:vertical-lr",
            "height:200px",
            "NaN,NaN,NaN,NaN",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style=document.createElement('style');
style.textContent='body{{margin:0}} main{{display:block;{parent}}} .pane{{display:block;box-sizing:border-box;width:160px;height:80px;border:2px solid black;overflow:auto;contain:content;{pane}}} .inner{{{inner}}} .after{{display:block;height:10px;flex-shrink:0}}';
document.head.appendChild(style);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const pane=document.createElement('div'), inner=document.createElement('div'), after=document.createElement('div');
pane.className='pane';inner.className='inner';after.className='after';
inner.textContent='long long long long long long long long long long long long long long';
pane.appendChild(inner);root.appendChild(pane);root.appendChild(after);document.body.appendChild(root);
root.dataset.outer=[pane.offsetHeight,pane.clientHeight,pane.getBoundingClientRect().height,after.getBoundingClientRect().top].join(',');
root.dataset.inner=[pane.scrollHeight,pane.scrollWidth,inner.getBoundingClientRect().height].join(',');
pane.scrollTo(0,100);
"#
            ),
        );
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        let reads = report_json(&report);
        assert_eq!(
            main["props"]["data-outer"]["value"], expected,
            "{parent} {pane} {inner} {}",
            reads["measurementReads"]
        );
        assert_eq!(
            main["props"]["data-inner"]["value"], "NaN,NaN,NaN",
            "{parent} {pane} {inner}"
        );
        assert!(
            reads["measurementReads"]["reads"]
                .as_array()
                .expect("reads")
                .iter()
                .any(|r| r["api"] == "scrollTo" && r["status"] == "unknown")
        );
        let port = find_element_by_class(&root, "pane").expect("pane");
        assert!(
            port["unmodeledStyle"]
                .as_array()
                .expect("styles")
                .iter()
                .any(|s| s["cssProperty"] == "contain" && s["affectsLayout"] == true)
        );
    }
}

/// Regression test: an undecided `scrollbar-width` winner (here inside an unsupported
/// `@supports` at-rule) on elements that are not scroll containers must never enter
/// layout unknowns. Even without a proven scroll-indicator environment, an
/// `overflow: visible` element cannot reserve scrollbar or gutter space, so its layout
/// and `getBoundingClientRect` stay fully proven.
#[test]
fn undecided_scrollbar_width_on_non_scroll_containers_never_blocks_layout() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (scrollbar-width: thin){*{scrollbar-width:thin}} .probe{display:block;overflow:visible;width:40px;height:10px}';
document.head.appendChild(sheet);
const probe = document.createElement('main');
probe.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
probe.className = 'probe';
document.body.appendChild(probe);
const rect = probe.getBoundingClientRect();
probe.setAttribute('data-rect', [rect.x, rect.y, rect.width, rect.height].join(','));
"#,
    );
    clear_fixture_scrollbar_environment(directory.path());
    let out = directory.path().join("undecided-visible.json");
    let report = directory.path().join("undecided-visible-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
    let reads = evidence["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert!(!reads.is_empty(), "{evidence}");
    for read in reads {
        assert_eq!(read["status"], "known", "{read}");
    }
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(probe["props"]["data-rect"]["value"], "8,8,40,10", "{probe}");
    // The undecided winner stays visible as modeled evidence; it just never blocks layout.
    assert!(
        probe["style"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|entry| entry["property"] == "scrollbarWidth"
                && entry["value"]["kind"] == "unresolved"),
        "{probe}"
    );
}

/// Regression test: without a proven scroll-indicator environment, a scroll container's
/// unproven classic-scrollbar space is scoped to the content-box measurements of the
/// uncertain axis. The container's own outer border box and its siblings never depend
/// on that space, so they stay proven; `clientWidth`/`clientHeight` stay honestly
/// unknown exactly on the uncertain axes.
#[test]
fn unproven_scrollbar_environment_scopes_to_content_box_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '.pane{box-sizing:border-box;display:block;width:160px;height:80px;border:2px solid black;margin:4px} .hiddenx{overflow-x:hidden} .auto{overflow:auto} .sibling{display:block;width:50px;height:20px}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
for (const name of ['hiddenx', 'auto']) {
  const pane = document.createElement('div');
  pane.className = 'pane ' + name;
  root.appendChild(pane);
  const sibling = document.createElement('div');
  sibling.className = 'sibling';
  root.appendChild(sibling);
}
const reads = [];
for (const pane of root.querySelectorAll('.pane')) {
  const rect = pane.getBoundingClientRect();
  reads.push([pane.offsetWidth, pane.offsetHeight, rect.width, rect.height, pane.clientWidth, pane.clientHeight].join(','));
}
reads.push([...root.querySelectorAll('.sibling')].map((sibling) => {
  const rect = sibling.getBoundingClientRect();
  return [sibling.offsetWidth, rect.width].join(',');
}).join('|'));
root.dataset.reads = reads.join(';');
"#,
    );
    clear_fixture_scrollbar_environment(directory.path());
    let out = directory.path().join("scoped-scrollbar.json");
    let report = directory.path().join("scoped-scrollbar-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    let reads = evidence["measurementReads"]["reads"]
        .as_array()
        .expect("reads")
        .clone();
    let by_api = |api: &str, index: usize| {
        reads
            .iter()
            .filter(|read| read["api"] == api)
            .nth(index)
            .cloned()
            .unwrap_or_else(|| panic!("missing {api} read {index}: {reads:?}"))
    };
    // Outer border-box measurements of both panes and both siblings are proven.
    for index in 0..2 {
        for api in ["offsetWidth", "offsetHeight", "getBoundingClientRect"] {
            assert_eq!(
                by_api(api, index)["status"],
                "known",
                "{api} read {index}: {}",
                by_api(api, index)
            );
        }
    }
    // overflow-x:hidden converts overflow-y to auto; only the vertical scroll
    // indicator can consume inline content-box space, so clientWidth is unknown while
    // clientHeight is still proven.
    let hidden_client_width = by_api("clientWidth", 0);
    assert_eq!(
        hidden_client_width["status"], "unknown",
        "{hidden_client_width}"
    );
    let hidden_client_height = by_api("clientHeight", 0);
    assert_eq!(
        hidden_client_height["status"], "known",
        "{hidden_client_height}"
    );
    // overflow:auto leaves both axes uncertain.
    let auto_client_width = by_api("clientWidth", 1);
    assert_eq!(
        auto_client_width["status"], "unknown",
        "{auto_client_width}"
    );
    let auto_client_height = by_api("clientHeight", 1);
    assert_eq!(
        auto_client_height["status"], "unknown",
        "{auto_client_height}"
    );

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-reads"]["value"],
        "160,80,160,80,NaN,76;160,80,160,80,NaN,NaN;50,50|50,50",
        "{}",
        evidence["measurementReads"]
    );
}

#[test]
fn proven_classic_scrollbar_environment_drives_layout_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet=document.createElement('style');
sheet.textContent='.pane{box-sizing:border-box;display:block;width:160px;height:80px;border:2px solid black;overflow-x:hidden;overflow-y:scroll;scrollbar-gutter:stable;contain:content}.both{scrollbar-gutter:stable both-edges}.thin{scrollbar-width:thin}.none{scrollbar-width:none}';
document.head.appendChild(sheet);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
for (const name of ['single','both','thin','none']) {
  const pane=document.createElement('div');
  pane.className=name==='single'?'pane':'pane '+name;
  root.appendChild(pane);
}
root.dataset.reads=[...root.children].map(pane=>[pane.clientWidth,pane.clientLeft,pane.clientHeight].join(',')).join('|');
"#,
    );
    set_fixture_scrollbar_environment(
        directory.path(),
        serde_json::json!({"type":"classic","autoThickness":15,"thinThickness":11}),
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-reads"]["value"],
        "141,2,76|126,17,76|145,2,76|156,2,76",
        "{}",
        report_json(&report)["measurementReads"]
    );
}

#[test]
fn classic_scrollbar_width_feeds_container_query_fixed_point() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet=document.createElement('style');
sheet.textContent='.content{container-type:inline-size;display:block;width:160px;overflow-x:hidden;overflow-y:scroll;scrollbar-gutter:stable}.card{display:block;height:20px;width:10px}@container (min-width:150px){.too-small{width:100px}}@container (min-width:140px){.large-enough{width:100px}}';
document.head.appendChild(sheet);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.innerHTML='<div class="content"><div id="too-small" class="card too-small"></div><div id="large-enough" class="card large-enough"></div></div>';
document.body.appendChild(root);
"#,
    );
    set_fixture_scrollbar_environment(
        directory.path(),
        serde_json::json!({"type":"classic","autoThickness":15,"thinThickness":11}),
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let model = expanded_model(&out);
    assert_eq!(
        expanded_width_by_id(&model, "too-small"),
        Some(10.0),
        "the 145px content width must not satisfy min-width:150px: {model}"
    );
    assert_eq!(
        expanded_width_by_id(&model, "large-enough"),
        Some(100.0),
        "the 145px content width must satisfy min-width:140px: {model}"
    );
}

#[test]
fn intrinsic_fallback_needs_visibility_and_size_containment_evidence() {
    for (visibility, extra, expected) in [
        ("visible", "", "72,72"),
        ("auto", "", "NaN,NaN"),
        ("hidden", "", "NaN,NaN"),
        (
            "visible",
            "section{content-visibility:hidden!important}",
            "NaN,NaN",
        ),
        (
            "visible",
            "@media(min-width:200px){section{content-visibility:auto}}",
            "NaN,NaN",
        ),
        ("visible", "section{contain:size}", "NaN,NaN"),
        ("visible", "section{container-type:size}", "NaN,NaN"),
        (
            "visible",
            "section{contain-intrinsic-height:140px;contain:strict}",
            "NaN,NaN",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const sheet=document.createElement('style');
sheet.textContent='section{{width:200px;contain-intrinsic-size:auto 160px;content-visibility:{visibility}}}section div{{height:72px}}{extra}';
document.head.appendChild(sheet);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const box=document.createElement('section'),child=document.createElement('div');
child.textContent='Content';
box.appendChild(child);root.appendChild(box);document.body.appendChild(root);
root.dataset.measured=[box.offsetHeight,child.getBoundingClientRect().height].join(',');
"#
            ),
        );
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-measured"]["value"], expected,
            "{visibility} {extra}"
        );
        let section = find_element_by_tag(&root, "section").expect("section");
        for property in ["content-visibility", "contain-intrinsic-size"] {
            assert!(
                section["unmodeledStyle"]
                    .as_array()
                    .expect("styles")
                    .iter()
                    .any(|s| s["cssProperty"] == property && s["affectsLayout"] == true)
            );
        }
        let report = report_json(&report);
        let evidence = &report["layoutBridge"]["rounds"]
            .as_array()
            .expect("rounds")
            .last()
            .expect("round")["unresolvedMeasurementEvidence"];
        let examples = evidence
            .as_array()
            .expect("evidence")
            .iter()
            .filter_map(|row| row["blockingBoxes"].as_array())
            .flatten()
            .filter_map(|b| b.get("exampleContentVisibility"))
            .collect::<Vec<_>>();
        if visibility == "auto" || extra.contains("content-visibility:auto") {
            assert!(!examples.is_empty(), "{evidence}");
            assert!(examples.iter().all(|x| x["declared"] == "auto"
                && x["skipped"] == "unverified"
                && x["rememberedSize"] == "unverified"));
        } else {
            assert!(examples.is_empty(), "{examples:?}");
        }
    }
}

#[test]
fn zero_width_flex_text_does_not_expand_a_scroll_table() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet=document.createElement('style');
sheet.textContent='body{margin:0} main{display:block;width:240px;overflow:auto} .wrap{display:table;min-width:100%} .row{display:flex} .label{flex:none;width:36px} .item{width:0;flex:1 1 0%;overflow:hidden} .single{white-space:nowrap}';
document.head.appendChild(sheet);
function add(parent, tag, cls) {
  const n=document.createElement(tag);
  n.className=cls;
  parent.appendChild(n);
  return n;
}
const root=add(document.body,'main','root');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const boxes=[];
for (const mode of ['normal','single']) {
  const wrap=add(root,'div','wrap'), row=add(wrap,'div','row');
  add(row,'div','label');
  const item=add(row,'div','item '+mode);
  item.textContent='long word '.repeat(15);
  boxes.push(wrap,row,item);
}
root.dataset.widths=boxes.map(el=>el.getBoundingClientRect().width).join(',');
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-widths"]["value"],
        "240,240,204,240,240,204",
        "{}",
        report_json(&report)["measurementReads"]
    );
}

#[test]
fn table_cell_probes_keep_flex_distribution_and_unknown_reads() {
    for (extra, expected) in [
        ("", "240,240,120,120,240"),
        (
            "content-visibility:auto;contain-intrinsic-size:auto 4rem",
            "NaN,NaN,NaN,NaN,NaN",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const sheet=document.createElement('style');
sheet.textContent='body{{margin:0}}main{{display:block;width:240px}}.table{{display:table;min-width:100%}}.row{{display:table-row}}.cell{{display:table-cell}}.flex{{display:flex}}.item{{width:0;flex:1 1 0%;overflow:hidden}}.first{{min-width:80px}}.extra{{{extra}}}';
document.head.appendChild(sheet);
function add(p,cls,tag='div') {{
  const n=document.createElement(tag);n.className=cls;p.appendChild(n);return n;
}}
const root=add(document.body,'root','main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const table=add(root,'table'),cell=add(add(table,'row'),'cell'),flex=add(cell,'flex');
const first=add(flex,'item first'),second=add(flex,'item');
first.textContent='First';second.textContent='Second';
add(cell,'extra').textContent='Details';
const blank=add(add(add(root,'table'),'row'),'cell');
add(blank,'empty');
root.dataset.widths=[table,cell,first,second,blank].map(el=>el.getBoundingClientRect().width).join(',');
"#
            ),
        );
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-widths"]["value"],
            expected,
            "{}",
            report_json(&report)["measurementReads"]
        );
    }
}

#[test]
fn text_wrap_keeps_overflow_pretty_and_inherited_breaks_unverified() {
    for (css, content, expected) in [
        ("text-wrap:balance", "Short heading", "40"),
        ("text-wrap:pretty", "Short heading", "40"),
        (
            "text-wrap:balance;width:42px",
            "Several words on several lines",
            "40",
        ),
        (
            "text-wrap:pretty;width:42px",
            "Several words on several lines",
            "40",
        ),
        (
            "white-space:nowrap!important;text-wrap:balance;width:42px",
            "Several words on one line",
            "40",
        ),
        (
            "white-space:nowrap;text-wrap:pretty;width:42px",
            "Several words on several lines",
            "40",
        ),
        ("text-wrap:balance", "A <span>nested</span> run", "NaN"),
        (
            "text-wrap:balance;white-space:nowrap",
            "<span style='white-space:normal'>Several words</span>",
            "40",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style = document.createElement('style');
style.textContent='section{{display:block;font:16px/20px monospace;width:300px;{css}}}aside{{width:40px;height:20px}}';
document.head.append(style);
const main = document.body.appendChild(document.createElement('main'));
main.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
main.innerHTML = `<section>{content}</section><aside></aside>`;
main.dataset.width = main.lastChild.getBoundingClientRect().width;
"#
            ),
        );
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let data = report_json(&report);
        assert!(
            data["html"]
                .as_str()
                .expect("html")
                .contains(&format!("data-width=\"{expected}\"")),
            "{css} {content} {} {}",
            data["measurementReads"],
            data["layoutBridge"]["rounds"]
                .as_array()
                .expect("rounds")
                .last()
                .expect("round")["unresolvedMeasurementEvidence"]
        );
    }
}

#[test]
fn query_container_in_a_definite_column_is_local_to_its_panel() {
    let columns = "repeat(2,minmax(0,1fr))";
    for (tracks, panel, figure, query, expected) in [
        (columns, "", "", "visibility:visible", "160,0"),
        (columns, "", "", "visibility:hidden", "160,0"),
        (columns, "", "", "visibility:collapse", "NaN,NaN"),
        (
            columns,
            "visibility:collapse",
            "",
            "visibility:visible",
            "NaN,NaN",
        ),
        (
            columns,
            "flex-wrap:wrap",
            "",
            "visibility:visible",
            "NaN,NaN",
        ),
        (
            columns,
            "",
            "container-type:size",
            "visibility:visible",
            "NaN,NaN",
        ),
        (
            columns,
            "",
            "max-width:42rem",
            "visibility:visible",
            "160,0",
        ),
        (columns, "", "", "visibility:visible;width:240px", "NaN,NaN"),
        (columns, "", "", "visibility:var(--state)", "NaN,NaN"),
        ("1fr 1fr", "", "", "visibility:visible", "NaN,NaN"),
        (
            columns,
            "overflow:visible",
            "",
            "visibility:visible",
            "NaN,NaN",
        ),
        (
            columns,
            "justify-self:start",
            "",
            "visibility:visible",
            "NaN,NaN",
        ),
        (columns, "", "width:auto", "visibility:visible", "NaN,NaN"),
        (
            columns,
            "",
            "writing-mode:vertical-rl",
            "visibility:visible",
            "NaN,NaN",
        ),
        (
            columns,
            "",
            "aspect-ratio:1",
            "visibility:visible",
            "NaN,NaN",
        ),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}main{{display:flex;flex-direction:column;width:320px}}
article{{display:grid;grid-template-columns:{tracks}}}
section,aside{{display:flex;flex-direction:column;overflow:hidden}}
aside{{{panel}}}header{{height:32px}}
figure{{display:block;box-sizing:border-box;margin:0;container-type:inline-size;width:100%;{figure}}}
figcaption{{position:absolute;width:1px;height:1px}}
.label{{display:block;width:600px;height:80px;visibility:hidden}}
@container (width > 100px){{.label{{{query}}}}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = r#"
const host=document.querySelector('main');
host.innerHTML='<article><section><header></header></section><aside><figure><figcaption></figcaption><div class="label"></div></figure></aside></article>';
const target=document.querySelector('header'),rect=target.getBoundingClientRect();
host.dataset.rect=[rect.width,rect.left].join(',');
host.dataset.inside=String(document.querySelector('figure').offsetWidth);
new IntersectionObserver(([entry])=>host.dataset.visible=String(entry.isIntersecting)).observe(target);
"#;
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, script, &[]);
        let path = root.join("report.json");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &out,
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let settled = report["html"].as_str().expect("html");
        assert!(
            settled.contains(&format!("data-rect=\"{expected}\"")),
            "{tracks} {panel} {figure} {query} {settled}"
        );
        assert!(settled.contains("data-inside=\"NaN\""), "{settled}");
        assert_eq!(
            settled.contains("data-visible=\"true\""),
            expected == "160,0",
            "{settled}"
        );
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

#[test]
fn wrapping_lines_keep_independent_visibility_but_not_ambiguous_placement() {
    for (container, item, separator, proven) in [
        ("", "", "\\n  ", true),
        ("flex-wrap:wrap-reverse", "", " ", false),
        ("height:300px;align-content:space-between", "", " ", false),
        ("", "width:50%", " ", false),
        ("", "order:1", " ", false),
        ("", "flex-basis:0", " ", false),
        ("", "", "&nbsp;", false),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}article{{display:flex;flex-wrap:wrap;{container}}}
section,aside{{width:100%;max-width:100%;box-sizing:border-box;padding:12px;{item}}}
header{{height:100px}}p{{text-wrap:pretty;font:15px/22px monospace}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = format!(
            r#"
const main=document.querySelector('main');
main.innerHTML='<article><section><header></header></section>{separator}<aside><p>Plan your <span>next</span><br>trip</p></aside></article>';
const banner=main.querySelector('header');
main.dataset.first=String(banner.offsetHeight);
main.dataset.last=String(main.querySelector('p').offsetHeight);
new IntersectionObserver(([e])=>main.dataset.seen=String(e.isIntersecting)).observe(banner);
"#
        );
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, &script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let actual = report["html"].as_str().expect("document");
        let size = if proven { "100" } else { "NaN" };
        assert!(
            actual.contains(&format!("data-first=\"{size}\"")),
            "{container} {item} {separator} {actual}"
        );
        assert!(actual.contains("data-last=\"NaN\""), "{actual}");
        assert_eq!(actual.contains("data-seen=\"true\""), proven, "{actual}");
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

#[test]
fn later_rows_do_not_taint_independent_observers_or_resolve_their_own_unknowns() {
    let columns = "grid-template-columns:repeat(2,minmax(0,1fr))";
    for (stack, grid, first, later, expected) in [
        ("", "", "", "", "320,320"),
        ("", columns, "grid-column:span 2", "", "320,320"),
        ("", columns, "grid-column:span 2 / span 2", "", "320,320"),
        ("", columns, "grid-column:1 / 3", "", "320,NaN"),
        ("", "row-gap:5%", "", "", "320,NaN"),
        ("", "justify-content:center", "", "", "320,NaN"),
        ("", columns, "", "", "320,NaN"),
        (
            "",
            "grid-template-columns:1fr 1fr",
            "grid-column:span 2",
            "",
            "320,NaN",
        ),
        ("", "", "", "overflow:visible", "320,NaN"),
        ("", "height:180px", "", "", "320,NaN"),
        ("", "grid-auto-flow:dense", "", "", "NaN,NaN"),
        ("", "", "", "order:-1", "320,NaN"),
        ("", "", "grid-row:span 2", "", "320,NaN"),
        ("height:320px", "", "", "", "NaN,NaN"),
        ("max-height:320px", "", "", "", "NaN,NaN"),
        ("justify-content:center", "", "", "", "NaN,NaN"),
        ("overflow:auto", "", "", "", "NaN,NaN"),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}main{{display:flex;flex-direction:column;width:320px;{stack}}}
header{{height:32px}}article{{display:grid;{grid}}}
section{{display:flex;flex-direction:column;overflow:hidden;{first}}}
aside{{overflow:hidden;{later}}}
div{{height:144px;width:100%}}
table{{width:640px;border-collapse:separate;border-spacing:8px;table-layout:fixed}}
figure{{margin:0;container-type:inline-size;width:100%}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = r#"
const host=document.querySelector('main');
host.innerHTML='<header></header><article><section><div></div></section><aside><table><tbody><tr><td></td></tr></tbody></table><figure></figure></aside></article>';
const early=document.querySelector('header'),chart=document.querySelector('section div');
host.dataset.widths=[early.offsetWidth,chart.offsetWidth].join(',');
host.dataset.later=String(document.querySelector('table').offsetWidth);
new ResizeObserver(entries=>{host.dataset.chart=String(entries[0].contentRect.width)}).observe(chart);
"#;
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, script, &[]);
        let path = root.join("report.json");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &out,
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let settled = report["html"].as_str().expect("html");
        assert!(
            settled.contains(&format!("data-widths=\"{expected}\"")),
            "{stack} {grid} {first} {later} {settled}"
        );
        assert!(settled.contains("data-later=\"NaN\""), "{settled}");
        assert_eq!(
            settled.contains("data-chart=\"320\""),
            expected == "320,320",
            "{settled}"
        );
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

#[test]
fn single_row_grid_isolates_only_proven_sibling_rectangles() {
    let unknown = "NaN,NaN,NaN,NaN";
    for (grid, item, expected) in [
        ("", "", "0,0,100,60"),
        ("grid-template-rows:120px", "height:auto", "0,0,100,60"),
        (
            "grid-template-columns:minmax(0,1fr)",
            "grid-column-start:1;grid-row-start:1",
            "0,0,240,60",
        ),
        ("height:auto", "", unknown),
        ("grid-template-columns:1fr 1fr", "", unknown),
        ("grid-template-columns:minmax(0,1fr)", "", unknown),
        ("grid-auto-rows:min-content", "", unknown),
        ("align-items:baseline", "", unknown),
        ("align-content:center", "", unknown),
        ("overflow:auto", "", unknown),
        ("writing-mode:vertical-rl", "", unknown),
        ("", "min-height:auto", unknown),
        ("", "grid-column:span 2", unknown),
        ("", "grid-column-start:4;grid-row-start:1", unknown),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const sheet=document.createElement('style');
sheet.textContent='body{{margin:0}}main{{display:grid;width:240px;height:120px;overflow:hidden;grid-template-columns:100px minmax(0,1fr);{grid}}}.item{{display:flex;flex-direction:column;min-height:0;min-width:0;height:100%;{item}}}.target{{width:100%;height:50%;flex:none}}.unknown{{flex:none;width:720px;height:600px;content-visibility:auto;contain-intrinsic-size:auto 4rem}}';
document.head.appendChild(sheet);
function add(parent,cls,tag='div') {{
  const n=document.createElement(tag);
  n.className=cls;parent.appendChild(n);return n;
}}
const root=add(document.body,'root','main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const target=add(add(root,'item'),'target'),sibling=add(root,'item');
const child=add(sibling,'unknown');
child.textContent='Details';
const rect=target.getBoundingClientRect();
root.dataset.rect=[rect.x,rect.y,rect.width,rect.height].join(',');
root.dataset.unknown=[root,sibling,child].map(n=>n.getBoundingClientRect().width).join(',');
"#
            ),
        );
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-rect"]["value"],
            expected,
            "{grid} {item} {}",
            report_json(&report)["measurementReads"]
        );
        assert_eq!(
            main["props"]["data-unknown"]["value"], "NaN,NaN,NaN",
            "{grid} {item}"
        );
    }
}

#[test]
fn content_sized_field_and_percentage_scrollport_share_column_space() {
    let unknown = "NaN,NaN,NaN,NaN,NaN,NaN";
    let known = "56,280,164,164,NaN,NaN";
    for (field, change, sizing, extra, expected) in [
        ("", "", "", "", known),
        ("max-height:56px", "field.value='a\\nb\\nc'", "", "", known),
        (
            "max-height:80px",
            "field.value='a\\nb\\nc'",
            "",
            "",
            unknown,
        ),
        ("", "field.value='Hi'", "", "", unknown),
        ("", "field.textContent='a\\nb\\nc'", "", "", unknown),
        (
            "",
            "field.setAttribute('placeholder','more text '.repeat(12))",
            "",
            "",
            unknown,
        ),
        ("padding:20px 0", "", "", "", unknown),
        ("width:50px", "", "", "", unknown),
        ("width:auto", "", "", "", unknown),
        ("font-size:36px;line-height:40px", "", "", "", unknown),
        ("line-height:normal", "", "", "", unknown),
        ("resize:both", "", "", "", unknown),
        ("", "", "", "textarea::placeholder{font-size:40px}", unknown),
        ("", "", "flex-basis:auto", "", unknown),
        ("", "", "", ".view{min-height:auto}", unknown),
        ("", "", "", ".view{width:var(--missing)}", unknown),
        ("", "", "", "main{height:auto}", unknown),
        ("", "", "", "main{grid-template-columns:40px 1fr}", unknown),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const sheet=document.createElement('style');
sheet.textContent=`
body{{margin:0}} *{{box-sizing:border-box}}
main{{display:grid;width:320px;height:220px;overflow:hidden;grid-template-columns:40px minmax(0,1fr)}}
.column{{display:flex;flex-direction:column;min-height:0;min-width:0;height:100%}}
.middle{{display:flex;flex-direction:column;overflow:hidden;flex:1 1 0%;width:100%;height:100%;min-height:0;{sizing}}}
.view{{contain:content;overflow-y:auto;width:100%;height:100%;min-width:0;min-height:0}}
.child{{height:500px;content-visibility:auto;contain-intrinsic-size:auto 20px}}
.foot{{width:100%;flex:none}}
textarea{{display:block;field-sizing:content;resize:none;width:100%;padding:10px 12px;min-height:56px;line-height:20px;font-size:14px;border:0;white-space:pre-wrap;{field}}}
{extra}`;
document.head.appendChild(sheet);
function add(parent,cls,tag='div'){{
  const n=document.createElement(tag);n.className=cls;parent.appendChild(n);return n;
}}
const root=add(document.body,'root','main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
add(root,'column');
const outer=add(root,'column'),middle=add(outer,'middle'),view=add(middle,'view');
add(middle,'overlay').style.position='absolute';
const child=add(view,'child'),field=add(add(outer,'foot'),'field','textarea');
field.setAttribute('placeholder','Write a message');
{change};
const rect=view.getBoundingClientRect();
root.dataset.measured=[field.getBoundingClientRect().height,rect.width,rect.height,view.clientHeight,view.scrollHeight,child.getBoundingClientRect().height].join(',');
"#
            ),
        );
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-measured"]["value"],
            expected,
            "{field} {change} {sizing} {extra} {}",
            report_json(&report)["measurementReads"]
        );
    }
}

#[test]
fn contained_scroll_extents_require_the_whole_flow_at_the_time_of_the_read() {
    let unknown = "100,NaN,NaN,NaN,NaN,0,0,NaN";
    let tall = "100,164,240,164,86,64,0,22";
    for (css, before, after, expected) in [
        ("", "", "", tall),
        (".list{height:auto}", "", "", tall),
        (".row{height:20px}", "", "", "100,100,240,100,38,0,0,38"),
        (
            ".row{height:20px}.list{min-height:0}",
            "",
            "",
            "100,100,240,68,38,0,0,38",
        ),
        (".row{width:280px}", "", "", "100,164,280,164,86,64,40,22"),
        (
            ".root{width:240px;height:100px}.view{width:100%;height:100%;min-height:0;min-width:0}",
            "",
            "",
            tall,
        ),
        (
            ".list{display:block;height:210px;padding:0}.row{height:105px;overflow:hidden}",
            "first.textContent='Event';",
            "",
            "100,210,240,210,105,110,0,-5",
        ),
        (
            "",
            "",
            ".row{height:20px}",
            "100,164,240,164,86,64,0,22,100",
        ),
        (
            ".row{height:20px}",
            "",
            ".row{height:68px}",
            "100,100,240,100,38,0,0,38,164",
        ),
        (
            ".row{height:var(--missing)}",
            "",
            ".row{height:68px}",
            "NaN,NaN,NaN,NaN,NaN,0,0,NaN,164",
        ),
        (
            ".row{content-visibility:auto;contain-intrinsic-size:auto 10rem}",
            "",
            "",
            unknown,
        ),
        (".row{flex:1 1 0}", "", "", unknown),
        (".row{position:sticky;top:0}", "", "", unknown),
        (".row{transform:translateY(20px)}", "", "", unknown),
        (".list{gap:10%}", "", "", unknown),
        ("", "first.textContent='word'.repeat(60);", "", unknown),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(directory.path(), &r#"
const style=document.createElement('style');
style.textContent='body{margin:0}*{box-sizing:border-box}.view{display:block;overflow:auto;contain:content;width:240px;height:100px}.list{display:flex;flex-direction:column;gap:8px;padding:10px 0;min-height:100%;height:max-content}.row{display:block;flex:none;height:68px;width:100%}EXTRA';
document.head.appendChild(style);
function add(parent,cls,tag='div'){const n=document.createElement(tag);n.className=cls;parent.appendChild(n);return n}
const root=add(document.body,'root','main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const view=add(root,'view'),list=add(view,'list'),first=add(list,'row'),last=add(list,'row');
BEFORE
const vals=[view.clientHeight,view.scrollHeight,view.scrollWidth,list.getBoundingClientRect().height,last.getBoundingClientRect().top];
view.scrollTo({top:500,left:500,behavior:'instant'});
vals.push(view.scrollTop,view.scrollLeft,last.getBoundingClientRect().top);
if ('AFTER') {style.textContent+='AFTER';vals.push(view.scrollHeight)}
root.dataset.measured=vals.join(',');
"#.replace("EXTRA",css).replace("BEFORE",before).replace("AFTER",after));
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        let report = report_json(&report);
        let measurements = &report["measurementReads"];
        assert_eq!(
            main["props"]["data-measured"]["value"], expected,
            "{css} {before} {after} {measurements}"
        );
        assert_eq!(
            measurements["unresolvedScrolls"],
            u32::from(expected.contains("NaN"))
        );
        if css.contains("content-visibility") {
            let rounds = report["layoutBridge"]["rounds"].as_array().expect("rounds");
            assert!(
                rounds.last().expect("last round")["unresolvedMeasurementEvidence"]
                    .as_array()
                    .expect("evidence")
                    .iter()
                    .any(|r| r["contentVisibility"]["skipped"] == "unverified"
                        && r["contentVisibility"]["rememberedSize"] == "unverified")
            );
        }
    }
}

#[test]
fn contained_scroll_offset_requires_unchanged_measured_bounds() {
    for mutation in ["", "child.style.height='130px'; view.scrollBy(0,-5)"] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(directory.path(), &r#"
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
const view=document.createElement('div'),child=document.createElement('div');
view.id='port';
view.style.cssText='display:block;box-sizing:border-box;contain:content;overflow:auto;width:100px;height:40px';
child.style.cssText='display:block;width:120px;height:150px';
root.appendChild(view);view.appendChild(child);
view.scrollTo(200,200);
MUTATION
"#.replace("MUTATION",mutation));
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let port = element_with_id(&root, "port").expect("port");
        let measurements = &report_json(&report)["measurementReads"];
        assert_eq!(
            measurements["unresolvedScrolls"],
            u32::from(!mutation.is_empty())
        );
        assert_eq!(
            measurements["reads"][0]["answer"],
            serde_json::json!({"top":110,"left":20}),
            "{measurements}"
        );
        assert_eq!(
            literal_prop(port, "data-dui-scroll-top"),
            mutation.is_empty().then_some("110")
        );
        assert_eq!(
            literal_prop(port, "data-dui-scroll-max-left"),
            mutation.is_empty().then_some("20")
        );
    }
}

#[test]
fn contained_column_resize_uses_delivery_state_and_keeps_unknown_history_pending() {
    for (change, expected) in [
        ("", Some("144")),
        (".row{height:20px}", Some("80")),
        (
            ".row{content-visibility:auto;contain-intrinsic-size:auto 10rem}",
            None,
        ),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(directory.path(), &r#"
const style=document.createElement('style');
style.textContent='*{box-sizing:border-box}.view{display:block;overflow:auto;contain:content;width:240px;height:100px}.list{display:flex;flex-direction:column;gap:8px;padding:10px 0;min-height:100%;height:max-content}.row{display:block;flex:none;height:68px;width:100%}';
document.head.appendChild(style);
function add(parent,cls,tag='div'){const n=document.createElement(tag);n.className=cls;parent.appendChild(n);return n}
const root=add(document.body,'root','main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const list=add(add(root,'view'),'list');
add(list,'row');add(list,'row');
new ResizeObserver(([entry])=>{root.dataset.size=String(entry.contentRect.height)}).observe(list);
style.textContent+='CHANGE';
"#.replace("CHANGE",change));
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(literal_prop(main, "data-size"), expected);
        let report = report_json(&report);
        let measurements = &report["measurementReads"];
        assert_eq!(
            measurements["pendingResizes"],
            u32::from(expected.is_none())
        );
        if expected.is_some() {
            assert_eq!(measurements["reads"][0]["deliveryTime"], true);
        }
    }
}

#[test]
fn canvas_frame_snapshots_gradient_and_bitmap_inputs_at_paint_time() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.getElementById('root').appendChild(main);
function surface(id) {
  const canvas = document.createElement('canvas');
  canvas.id = id;
  main.appendChild(canvas);
  return canvas.getContext('2d');
}
const chart = surface('chart');
const g = chart.createLinearGradient(0, 0, 0, 20);
chart.fillStyle = g;
chart.save();
chart.fillStyle = 'blue';
chart.clearRect(0,0,300,150);
chart.restore();
g.addColorStop(0,'red');
chart.fillRect(0,0,10,20);
g.addColorStop(1,'green');
chart.translate(10,0);
const path = new Path2D();
path.rect(0,0,10,20);
chart.fill(path);
const src = new OffscreenCanvas(50,40);
const sprite = src.getContext('2d');
sprite.fillRect(1,1,1,1);
src.width = 40;
sprite.strokeStyle = g;
sprite.strokeRect(0,0,40,40);
Object.defineProperty(src,'width',{get(){throw Error('unexpected dimension read')},configurable:true});
chart.drawImage(src,1,2);
delete src.width;
sprite.reset();
sprite.fillRect(3,4,5,6);
chart.drawImage(src,1,2,3,4);
const another = document.createElement('canvas');
another.getContext('2d').fillRect(1,1,2,2);
chart.drawImage(another,0,0,2,2,4,4,2,2);
another.setAttribute('width','300');
surface('resized').drawImage(another,0,0);
surface('nested').drawImage(chart.canvas,0,0);
const repeated = surface('repeated');
for (let i = 0; i < 9; i++) repeated.drawImage(src,0,0);
src.transferToImageBitmap();
surface('transferred').drawImage(src,0,0);
const invalid = surface('invalid');
for (let i = 0; i < 31; i++) g.addColorStop(0,'green');
invalid.fillStyle = g;
invalid.fillRect(1,2,3,4);
"#,
    );
    let out = directory.path().join("paint.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let model: Value = serde_json::from_slice(&fs::read(&out).expect("read")).expect("model");
    let root = &model["components"]
        .as_array()
        .expect("components")
        .iter()
        .find(|item| item["id"] == "src/routes/login.tsx#LoginCard")
        .expect("component")["root"];
    let props = |id: &str| &find_expanded_element(root, id).expect("canvas")["props"];
    let chart = &props("chart")["data-dui-canvas-frame"]["value"];
    assert_eq!(chart["version"], 2.0);
    let commands = chart["commands"].as_array().expect("commands");
    assert_eq!(
        commands[3],
        serde_json::json!([
            "gradient",
            "fillStyle",
            "linear",
            [0.0, 0.0, 0.0, 20.0],
            [[0.0, "red"]]
        ])
    );
    assert_eq!(
        commands[6][4],
        serde_json::json!([[0.0, "red"], [1.0, "green"]])
    );
    let images: Vec<_> = commands.iter().filter(|c| c[0] == "drawImage").collect();
    assert_eq!(images.len(), 3);
    assert_eq!(images[0][1]["width"], 40.0);
    assert_eq!(images[0][1]["commands"][0][1], "strokeStyle");
    assert_eq!(images[0][1]["commands"][0][4], commands[6][4]);
    assert_eq!(
        images[1][1]["commands"],
        serde_json::json!([["fillRect", 3.0, 4.0, 5.0, 6.0]])
    );
    assert_eq!(images[2][1]["commands"][0][0], "fillRect");
    for id in ["resized", "nested", "repeated", "transferred", "invalid"] {
        assert_eq!(
            props(id)["data-dui-canvas-status"]["value"],
            "unrenderable",
            "{id}"
        );
        assert!(props(id).get("data-dui-canvas-frame").is_none());
    }
}

#[test]
fn transient_text_after_diagnostic_truncation_keeps_both_live_advances() {
    let report = transient_text_report(
        r#"
const svg = document.createElementNS('http://www.w3.org/2000/svg','text');
svg.textContent = 'x';
document.body.appendChild(svg);
for (let i=0; i<1100; i++) svg.getComputedTextLength();
const small = read('a');
const large = read('abcd');
document.querySelector('main').textContent = String(large > small);
"#,
    );
    let evidence = &report["measurementReads"];
    assert_eq!(evidence["count"], 1102);
    assert_eq!(evidence["truncated"], 78);
    assert_eq!(evidence["reads"].as_array().expect("sample").len(), 1024);
    let lookups = evidence["lookups"].as_array().expect("lookups");
    assert_eq!(lookups.len(), 2);
    assert_eq!(lookups[0]["textRun"][3], 5.2, "{lookups:?}");
    assert_eq!(lookups[1]["textRun"][3], 20.8);
    assert_eq!(evidence["nonFiniteAnswers"]["count"], 0);
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn transient_text_canvas_measurement_sample_counts_once_and_reports_overflow() {
    for count in [0, 1024] {
        let report = transient_text_report(&format!(
            r#"
const svg = document.createElementNS('http://www.w3.org/2000/svg','text');
svg.textContent = 'x';
document.body.appendChild(svg);
for (let i=0; i<{count}; i++) svg.getComputedTextLength();
const ctx = document.body.appendChild(document.createElement('canvas')).getContext('2d');
ctx.measureText('a');ctx.measureText('abcd');
"#
        ));
        let evidence = &report["measurementReads"];
        assert_eq!(evidence["count"], count + 1);
        assert_eq!(evidence["truncated"], if count == 0 { 0 } else { 1 });
        assert_eq!(report["canvases"][0]["textMetrics"]["deterministic"], 2);
        if count == 0 {
            assert_eq!(
                evidence["reads"][0]["api"],
                "CanvasRenderingContext2D.measureText"
            );
        }
    }
}

#[test]
fn transient_text_outside_the_lookup_budget_cannot_borrow_the_last_width() {
    let report = transient_text_report(
        r#"
const detached = document.createElement('div');
for (let i=0; i<4096; i++) detached.getBoundingClientRect();
read('a');
read('abcd');
"#,
    );
    let evidence = &report["measurementReads"];
    assert_eq!(evidence["lookupCount"], 4098);
    assert_eq!(evidence["lookups"].as_array().expect("lookups").len(), 4096);
    assert_eq!(evidence["nonFiniteAnswers"]["count"], 2);
}

#[test]
fn flattened_block_order_uses_the_actual_container_for_measurements() {
    // The article needs a permanently unproven blocker so the header
    // measurement exercises the flattened-order fallback. An atomic inline
    // box is outside the measured pretty/balance subset, so its element keeps
    // an unresolved line-break strategy instead of silently greedy geometry.
    let blocker = "<span style='display:inline-block;width:4px;height:4px'></span>";
    let article = |tail: &str| format!("Many words need{blocker}several lines{tail}");
    for (layout, content, known) in [
        (
            "",
            format!(
                "<div><div><header></header></div></div><article>{}</article>",
                article("")
            ),
            true,
        ),
        (
            "",
            format!(
                "<div><header></header><div><article>{}</article></div></div>",
                article("")
            ),
            true,
        ),
        (
            "",
            format!(
                "<div><article>{}</article></div><header></header>",
                article("")
            ),
            false,
        ),
        (
            "display:flex",
            format!(
                "<div><header></header><article>{}</article></div>",
                article("")
            ),
            false,
        ),
        (
            "display:grid",
            format!(
                "<div><header></header><article>{}</article></div>",
                article("")
            ),
            false,
        ),
        (
            "",
            format!(
                "<div><header style='float:left'></header></div><article>{}</article>",
                article("")
            ),
            false,
        ),
        (
            "",
            format!(
                "<div><header style='position:absolute'></header></div><article>{}</article>",
                article("")
            ),
            false,
        ),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        let html = format!(
            r#"<!doctype html><html><head><style>
main{{width:300px;{layout}}}div{{display:contents}}header{{width:88px;height:20px}}
article{{width:44px;text-wrap:pretty;font:16px/20px monospace}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = r#"
const host=document.querySelector("main");
host.innerHTML=MARKUP;
const probe=document.querySelector("header");
host.dataset.probe=String(probe.getBoundingClientRect().width);
host.dataset.later=String(document.querySelector("article").getBoundingClientRect().width);
new IntersectionObserver(entries=>{host.dataset.observed=String(entries[0].boundingClientRect.width)}).observe(probe);
"#;
        write_document_app_fixture(
            root,
            &html,
            &html,
            &script.replace("MARKUP", &serde_json::json!(content).to_string()),
            &[],
        );
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let actual = report["html"].as_str().expect("html");
        let expected = if known { "88" } else { "NaN" };
        assert!(
            actual.contains(&format!("data-probe=\"{expected}\"")),
            "{layout} {actual}"
        );
        assert_eq!(
            actual.contains("data-observed=\"88\""),
            known,
            "{layout} {actual}"
        );
        assert!(actual.contains("data-later=\"NaN\""), "{actual}");
    }
}

#[test]
fn fixed_table_preserves_registered_spacing_provenance_and_unresolved_cases() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><style>
@property --horizontal {syntax:"<length>";inherits:false;initial-value:0px}
@property --vertical {syntax:"<length>";inherits:false;initial-value:0px}
:root{--unit:0.25rem}
table{width:300px;table-layout:fixed;border-collapse:separate;--horizontal:calc(var(--unit) * .5);--vertical:4px;border-spacing:var(--horizontal) var(--vertical)}
.bad{--horizontal:orange}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    write_document_app_fixture(
        root,
        html,
        html,
        r#"
const row = '<tr><td>Alpha</td><td>Beta</td></tr>';
document.querySelector('main').innerHTML='<table>'+row+'</table><table class="bad">'+row+'</table>';
"#,
        &[],
    );
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand(root, "index.html#document", &out, &[]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let model = report_json(&out);
    fn collect<'a>(node: &'a Value, entries: &mut Vec<&'a Value>) {
        if let Some(styles) = node["unmodeledStyle"].as_array() {
            entries.extend(
                styles
                    .iter()
                    .filter(|e| e["cssProperty"] == "border-spacing"),
            );
        }
        for child in node["children"].as_array().into_iter().flatten() {
            collect(child, entries);
        }
    }
    let mut entries = Vec::new();
    collect(&model["components"][0]["root"], &mut entries);
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert_eq!(
        entries[0]["substitutedValue"], "calc(0.25rem * .5) 4px",
        "{entries:?}"
    );
    assert!(entries[1].get("substitutedValue").is_none(), "{entries:?}");
    for entry in entries {
        assert!(
            entry["text"]
                .as_str()
                .is_some_and(|s| s.contains("var(--horizontal)"))
        );
        assert_eq!(entry["affectsLayout"], true);
    }
}

#[test]
fn short_balanced_blocks_keep_uniform_line_extents_without_proving_fragments() {
    for (style, words, expected) in [
        ("balance", 2, "40"),
        ("balance;width:140px", 4, "40"),
        ("balance", 3, "60"),
        ("balance", 4, "80"),
        ("balance", 5, "100"),
        ("balance", 6, "120"),
        ("pretty", 2, "40"),
        ("pretty;column-count:2", 3, "NaN"),
        ("balance;column-count:2", 3, "NaN"),
        // Clipping does not move boxes: the clipped height is the explicit 20px
        // and the following block stays directly below it.
        ("balance;height:20px;overflow:hidden", 3, "20"),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}section{{width:54px;font:16px/20px monospace;text-wrap:{style}}}
aside{{height:10px}}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = format!(
            r#"
const host=document.querySelector("main");
host.innerHTML="<section>{}</section><aside></aside>";
host.dataset.extent=String(host.firstChild.getBoundingClientRect().height);
host.dataset.top=String(host.lastChild.getBoundingClientRect().top);
"#,
            vec!["word"; words].join(" ")
        );
        write_document_app_fixture(root, &html, &html, &script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let actual = report["html"].as_str().expect("html");
        for attr in ["extent", "top"] {
            assert!(
                actual.contains(&format!("data-{attr}=\"{expected}\"")),
                "{style} {words} {actual}"
            );
        }
    }
}

#[test]
fn intersection_evidence_outlives_the_sample_and_stops_at_the_selected_time() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const svg = document.createElementNS('http://www.w3.org/2000/svg','text');
svg.textContent='x';
host.appendChild(svg);
for(let i=0;i<1030;i++) svg.getComputedTextLength();
const target=host.appendChild(document.createElement('div'));
target.style.cssText='width:64px;height:32px';
const late=host.appendChild(document.createElement('div'));
late.style.cssText='width:64px;height:32px';
const cancel = new IntersectionObserver(()=>{});
cancel.observe(late);cancel.disconnect();
setTimeout(()=>{
  new IntersectionObserver(()=>{host.dataset.seen='yes'}).observe(target);
  new IntersectionObserver(()=>{}, {rootMargin:'1em'}).observe(target);
},1000);
setTimeout(()=>{new IntersectionObserver(()=>{}, {rootMargin:'1em'}).observe(late)},2000);
"#,
    );
    for (time, targets) in [("500", 0), ("1000", 1), ("2000", 2)] {
        let path = root.join("report.json");
        let (response, stderr) = run_expand(
            root,
            &root.join("expanded.json"),
            &[
                "--execute",
                "--execute-time-ms",
                time,
                "--execution-report",
                path.to_str().expect("report"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let reads = &report["measurementReads"];
        assert_eq!(reads["reads"].as_array().expect("rows").len(), 1024);
        if targets == 0 {
            assert!(reads.get("intersections").is_none());
            continue;
        }
        let stats = &reads["intersections"];
        assert_eq!(stats["targets"], targets, "{stats}");
        assert_eq!(stats["unknownTargets"], targets, "{stats}");
        assert_eq!(stats["mixedTargets"], 1, "{stats}");
        assert_eq!(
            stats["unknownByReason"]["margin"], stats["unknownChecks"],
            "{stats}"
        );
        assert!(stats["unknownChecks"].as_i64().expect("count") >= targets);
        assert!(
            report["html"]
                .as_str()
                .expect("html")
                .contains("data-seen=\"yes\"")
        );
    }
}

#[test]
fn intersection_evidence_groups_unproven_targets_and_roots_separately() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const uncertain = host.appendChild(document.createElement('div'));
uncertain.style.cssText='width:20px;height:20px;content-visibility:auto';
const known = host.appendChild(document.createElement('div'));
known.style.display = 'none';
const mark = () => host.dataset.wrong='yes';
new IntersectionObserver(mark).observe(uncertain);
new IntersectionObserver(mark, {root:uncertain}).observe(known);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let stats = &report["measurementReads"]["intersections"];
    assert_eq!(stats["unknownTargets"], 2, "{stats}");
    assert_eq!(stats["mixedTargets"], 0);
    assert_eq!(stats["checks"], stats["unknownChecks"]);
    let reasons = &stats["unknownByReason"];
    assert_eq!(reasons["margin"], 0);
    assert!(reasons["root"].as_u64().is_some_and(|n| n > 0), "{stats}");
    assert_eq!(reasons["root"], reasons["target"]);
    assert!(
        !report["html"]
            .as_str()
            .expect("html")
            .contains("data-wrong")
    );
}

#[test]
fn pretty_wrap_moves_the_inline_word_and_preserves_the_next_block() {
    for (style, text, line, expected_top) in [
        (
            "text-wrap:pretty",
            "Plan your <span>next</span> trip",
            "1",
            "40",
        ),
        (
            "text-wrap:wrap",
            "Plan your <span>next</span> trip",
            "0",
            "40",
        ),
        (
            "text-wrap:pretty",
            "Plan your <span>next</span> trip today",
            "0",
            "40",
        ),
        // The nowrap mode wins over the shorthand's omitted mode reset, so no
        // line ever wraps and the strategy is inert: one proven line.
        (
            "text-wrap:pretty;white-space:nowrap",
            "Plan your <span>next</span> trip",
            "0",
            "20",
        ),
        (
            "text-wrap:pretty",
            "Plan your <span style='display:inline-block'>next</span> trip",
            "unknown",
            "NaN",
        ),
        (
            "text-wrap:pretty",
            "Plan your <span>next</span><br>trip",
            "unknown",
            "NaN",
        ),
        // Clipping does not move boxes: the span keeps its second-line position
        // and the following block stays directly below the clipped height.
        (
            "text-wrap:pretty;height:20px;overflow:hidden",
            "Plan your <span>next</span> trip",
            "1",
            "20",
        ),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}p{{display:block;margin:0;width:146px;font:16px/20px monospace;{style}}}
aside{{height:10px}}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = format!(
            r#"
const main=document.querySelector('main');
main.innerHTML="<p>{text}</p><aside></aside>";
const word=main.querySelector('span').getBoundingClientRect(),p=main.firstChild.getBoundingClientRect();
main.dataset.line=Number.isFinite(word.top-p.top)?String(Math.round((word.top-p.top)/20)):'unknown';
main.dataset.top=String(main.lastChild.getBoundingClientRect().top);
new IntersectionObserver(([e])=>main.dataset.visible=String(e.isIntersecting)).observe(main.lastChild);
"#
        );
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, &script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let actual = report["html"].as_str().expect("document");
        assert!(
            actual.contains(&format!("data-line=\"{line}\"")),
            "{style} {text} {actual}"
        );
        assert!(
            actual.contains(&format!("data-top=\"{expected_top}\"")),
            "{actual}"
        );
        assert_eq!(
            actual.contains("data-visible=\"true\""),
            line != "unknown",
            "{actual}"
        );
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

#[test]
fn split_inline_only_proves_the_union_of_a_single_full_width_block() {
    for (wrapper, css, content, known) in [
        ("a", "text-decoration:inherit", "<img>", true),
        ("span", "", "<section></section>", true),
        ("div", "display:inline", "<section></section>", true),
        ("a", "padding:4px", "<img>", false),
        ("a", "position:relative;left:1px", "<img>", false),
        ("a", "", "<img style=\"width:160px\">", false),
        ("a", "", "<img style=\"margin-left:5px\">", false),
        ("a", "", "<img style=\"transform:translateX(4px)\">", false),
        ("a", "", "before<img>", false),
        ("a", "", "<section></section><img>", false),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}main{{width:300px;margin-left:30px}}
{wrapper}{{{css}}}img,section{{display:block;width:100%;height:100px}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = format!(
            r#"
const main=document.querySelector('main');
main.innerHTML='<{wrapper}>{content}</{wrapper}>';
const target=main.firstChild;
const r=target.getBoundingClientRect();
main.dataset.rect=[r.x,r.y,r.width,r.height].join(',');
main.dataset.other=[target.getClientRects()[0]?.width,target.offsetWidth,target.scrollHeight].join(',');
new IntersectionObserver(([e])=>main.dataset.seen=String(e.isIntersecting)).observe(target);
"#
        );
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, &script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let actual = report["html"].as_str().expect("document");
        let expected = if known {
            "30,0,300,100"
        } else {
            "NaN,NaN,NaN,NaN"
        };
        assert!(
            actual.contains(&format!("data-rect=\"{expected}\"")),
            "{css} {actual}"
        );
        assert!(
            actual.contains("data-other=\"NaN,NaN,NaN\""),
            "{css} {actual}"
        );
        assert_eq!(actual.contains("data-seen="), known, "{css} {actual}");
        if known {
            assert!(actual.contains("data-seen=\"true\""));
        }
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

#[test]
fn responsive_breaks_preserve_the_measured_following_block() {
    for (display, width, expected) in [
        ("block", 360, "64,40,104"),
        ("inline", 360, "64,40,104"),
        ("none", 360, "32,20,52"),
        ("none", 105, "32,20,52"),
        ("inline", 45, "64,40,104"),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body,h2,p{{margin:0}}h2{{width:{width}px;font:22px/32px monospace;text-wrap:balance}}
br{{display:{display}}}p{{width:360px;font:16px/20px monospace;text-wrap:pretty}}
aside{{height:20px}}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = r#"
const main=document.querySelector('main');
main.innerHTML='<h2>North&nbsp;+&nbsp;<br><span>South</span></h2><p>First <br>Second</p><aside></aside>';
const [h,p,a]=Array.from(main.children,e=>e.getBoundingClientRect());
main.dataset.rect=[h.height,p.height,a.top].join(',');
new IntersectionObserver(([e])=>main.dataset.seen=String(e.isIntersecting)).observe(main.lastChild);
"#;
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let actual = report["html"].as_str().expect("document");
        assert!(
            actual.contains(&format!("data-rect=\"{expected}\"")),
            "{display} {width} {actual}"
        );
        assert_eq!(
            actual.contains("data-seen=\"true\""),
            !expected.contains("NaN")
        );
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

#[test]
fn observer_sweep_shares_unchanged_layout_without_extending_the_snapshot_budget() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
host.innerHTML='<header style="height:4000px"></header>'+
  '<section style="width:140px;height:4px"></section>'.repeat(32)+
  '<footer style="height:900px"></footer>';
let seen=0;
function collect(entries,observer){
  for(const e of entries){
    if (!e.isIntersecting) continue;
    observer.unobserve(e.target);
    if (e.boundingClientRect.width===140) seen++;
  }
  if (seen===32) setTimeout(()=>{
    host.dataset.seen=String(seen);
    for(const el of host.querySelectorAll('section')) el.style.width='200px';
  },900);
}
// Each observer owns two targets. Unchanged sweeps need to share the
// same snapshot across observers until a callback actually runs.
const sections=host.querySelectorAll('section');
for(let i=0;i<sections.length;i+=2){
  const observer=new IntersectionObserver(collect);
  observer.observe(sections[i]);
  observer.observe(sections[i+1]);
}
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&path);
    let html = report["html"].as_str().expect("document");
    assert!(html.contains("data-seen=\"32\""), "{html}");
    let checks = &report["measurementReads"]["intersections"];
    assert_eq!(checks["unknownChecks"], 0, "{checks}");
    let live = &checks["liveLayout"];
    assert!(live["shared"].as_u64().is_some_and(|n| n > 128), "{checks}");
    assert!(
        live["snapshots"].as_u64().is_some_and(|n| n <= 128),
        "{checks}"
    );
    assert_eq!(live["attemptLimit"], 0);
    assert_eq!(live["layoutLimit"], 0);
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn observer_limit_rejects_new_attributes_and_rechecks_restored_documents() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
host.innerHTML='<section style="height:100px;width:130px"></section><footer style="height:4000px"></footer>';
const target=host.firstChild;
const widths=[];
const observer=new IntersectionObserver(([e])=>widths.push(e.boundingClientRect.width));
observer.observe(target);
for(let i=0;i<10;i++){
  target.style.width=(140+i)+'px';
  if(i===8) target.setAttribute('data-extra','');
  window.scrollTo(0,i%2===0?1:300);
}
target.removeAttribute('data-extra');
target.style.width='140px';
window.scrollTo(0,300);
window.scrollTo(0,1);
observer.disconnect();
if(widths.length) target.remove();
host.dataset.widths=widths.join(',');
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&path);
    let checks = &report["measurementReads"]["intersections"];
    let live = &checks["liveLayout"];
    assert_eq!(live["skippedSerialization"], 2, "{checks}");
    assert!(
        live["layoutLimit"].as_u64().is_some_and(|n| n > 2),
        "{checks}"
    );
    let html = report["html"].as_str().expect("document");
    assert!(
        html.contains("data-widths=\"140,141,142,143,144,145,140\""),
        "{html}"
    );
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn intersection_initial_batch_keeps_order_and_isolates_new_registrations() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
host.innerHTML='<div id="a" hidden></div><div id="b" hidden></div><div id="c" hidden></div><div id="u" style="content-visibility:auto;width:20px;height:20px"></div>';
const [a,b,c,u]=host.children;
const calls=[];
const observer=new IntersectionObserver((entries,self)=>{
  calls.push(entries.map(e=>e.target.id).join(''));
  host.dataset.calls=calls.join(',');
  self.disconnect();
  if(calls.length===1) self.observe(c);
});
observer.observe(a);
observer.disconnect();
observer.observe(a);
observer.observe(b);
observer.observe(b);
observer.observe(u);
observer.unobserve(a);
observer.observe(a);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&path);
    let html = report["html"].as_str().expect("document");
    assert!(html.contains(r#"data-calls="ba,c""#), "{html}");
    let stats = &report["measurementReads"]["intersections"];
    assert_eq!(stats["checks"], 4, "{stats}");
    assert_eq!(stats["unknownTargets"], 1, "{stats}");
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn observer_sweep_rechecks_after_callback_changes_the_next_target() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
host.innerHTML='<header style="height:900px"></header><section style="width:140px;height:8px"></section><section style="width:140px;height:8px"></section><footer style="height:900px"></footer>';
const [first,second]=host.querySelectorAll('section');
const observer=new IntersectionObserver(entries=>{
  if (!entries[0].isIntersecting) return;
  observer.disconnect();
  second.style.width='185px';
  host.dataset.batch=entries.map(e=>e.boundingClientRect.width).join(',');
  setTimeout(()=>{first.style.width=second.style.width='200px'},900);
});
observer.observe(first);
observer.observe(second);
new IntersectionObserver(([e],self)=>{
  if (!e.isIntersecting) return;
  self.disconnect();
  host.dataset.second=String(e.boundingClientRect.width);
}).observe(second);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&path);
    let html = report["html"].as_str().expect("document");
    assert!(html.contains(r#"data-batch="140,140""#), "{html}");
    assert!(html.contains("data-second=\"185\""), "{html}");
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn same_path_observer_measures_before_its_own_late_update() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
host.innerHTML='<header style="height:900px"></header><section style="width:140px;height:35px">Start</section><footer style="height:900px"></footer>';
const target=host.querySelector('section');
const observer=new IntersectionObserver(([entry])=>{
  if (!entry.isIntersecting) return;
  host.dataset.initial=String(entry.boundingClientRect.width);
  observer.unobserve(target);
  setTimeout(()=>{target.style.width='200px';target.textContent='Finished'},900);
});
observer.observe(target);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let html = report["html"].as_str().expect("document");
    assert!(
        html.contains("data-initial=\"140\"") && html.contains("Finished"),
        "{html}"
    );
    assert_eq!(
        report["layoutBridge"]["converged"], true,
        "{}",
        report["layoutBridge"]["limitEvidence"]
    );
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert!(!reads.is_empty());
    assert!(
        reads
            .iter()
            .all(|r| r["readTime"] == true && r["answer"]["width"] == 140),
        "{reads:?}"
    );
}
#[test]
fn asset_prefix_preserves_route_and_loads_one_graph_stylesheet_and_image() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><title>App</title><link rel="stylesheet" href="/site/v1/assets/page.css"><script type="module" src="/site/v1/assets/index.js"></script></head><body><div id="app"></div></body></html>"#;
    write_document_app_fixture(
        root,
        html,
        html,
        r#"
import { label } from './chunk.js';
import { suffix } from '/site/v1/assets/absolute.js';
const { marker } = await import(new URL('./lazy.js', import.meta.url));
const view = document.createElement('main');
view.id = 'mounted';
view.textContent = label + suffix + marker + location.pathname + ' ' + new URL(import.meta.url).pathname;
const picture = document.createElement('img');
picture.src = new URL('./pic.gif', import.meta.url).href;
document.getElementById('app').append(view, picture);
"#,
        &[],
    );
    let assets = root.join("doc-app/dist/assets");
    for (name, contents) in [
        ("chunk.js", "export const label = 'hello';"),
        ("absolute.js", "export const suffix = ' world';"),
        ("lazy.js", "export const marker = '!';"),
        ("page.css", "#mounted { margin-top: 23px; }"),
    ] {
        fs::write(assets.join(name), contents).expect("asset");
    }
    fs::write(
        assets.join("pic.gif"),
        b"GIF89a\x03\x00\x02\x00\x00\x00\x00;",
    )
    .expect("image");
    let out = root.join("output.json");
    let component = "index.html#document";
    let flags = ["--execute-asset-prefix", "/site/v1/"];
    let (response, stderr) = run_document_app_expand(root, component, &out, &flags);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let body = fs::read_to_string(&out).expect("output");
    assert_eq!(
        expanded_text_by_id(&body, component, "mounted").as_deref(),
        Some("hello world!/ /site/v1/assets/index.js")
    );
    let tree = expanded_root(&out, component);
    let target = find_element_by_tag(&tree, "main").expect("main");
    assert_eq!(
        style_entries(target, "marginTop")
            .into_iter()
            .find_map(style_length_px),
        Some(23.0)
    );
    let image = find_element_by_tag(&tree, "img").expect("img");
    assert_eq!(
        image["props"]["data-dui-image-path"]["value"],
        "/assets/pic.gif"
    );
    assert!(
        image["props"]["assetSrc"]["value"]
            .as_str()
            .is_some_and(|name| name.ends_with(".gif"))
    );
    // A successful cache entry cannot authorize the same page without its binding.
    for args in [&[][..], &["--execute-asset-prefix", "/site/v10/"]] {
        let (other, _) = run_document_app_expand(root, component, &out, args);
        assert_eq!(other["execution"]["status"], "execution-failed", "{other}");
    }
    fs::create_dir_all(root.join("doc-app/dist/site/v1")).expect("second tree");
    let (conflict, _) = run_document_app_expand(root, component, &out, &flags);
    assert!(
        conflict["execution"]["reason"]
            .as_str()
            .is_some_and(|s| s.contains("ambiguous")),
        "{conflict}"
    );
}

#[test]
fn asset_prefix_rejects_external_and_unbound_entries_and_ambiguous_arguments() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let source = r#"<!doctype html><html><head><title>App</title></head><body><div id="app"></div></body></html>"#;
    write_document_app_fixture(
        root,
        source,
        source,
        "document.getElementById('app').appendChild(document.createElement('main'));",
        &[],
    );
    let out = root.join("output.json");
    for src in [
        "https://other.invalid/site/v1/assets/index.js",
        "//other.invalid/site/v1/assets/index.js",
        "/site/v11/assets/index.js",
        "/assets/index.js",
        "/site/v1/../assets/index.js",
        "/site/v1/assets%2findex.js",
    ] {
        let html = source.replace(
            "</head>",
            &format!(r#"<script type="module" src="{src}"></script></head>"#),
        );
        fs::write(root.join("doc-app/dist/index.html"), html).expect("page");
        let (response, _) = run_document_app_expand(
            root,
            "index.html#document",
            &out,
            &["--execute-asset-prefix", "/site/v1/"],
        );
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{src} {response}"
        );
        assert!(
            response["execution"]["reason"]
                .as_str()
                .is_some_and(|s| s.contains("asset prefix")),
            "{src} {response}"
        );
    }
    for prefix in [
        "", "/", "/./", "/a/../", "//site/", "/%2f/", "/a//b/", "/a/?q", "v1", "/v1",
    ] {
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &out,
            &["--execute-asset-prefix", prefix],
        );
        assert!(
            stderr.contains("--execute-asset-prefix")
                || response.to_string().contains("--execute-asset-prefix"),
            "{prefix} {response} {stderr}"
        );
    }
}

#[test]
fn asset_prefix_classic_scripts_require_the_same_public_directory() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_static_fixture(
        root,
        "document.getElementById('tab').textContent = 'Bound script';",
        r#"<script src="/docs/v2/site.js"></script>"#,
    );
    let out = root.join("static.json");
    let (result, stderr) = run_static_expand(
        root,
        &out,
        &["--execute", "--execute-asset-prefix", "/docs/v2/"],
    );
    assert_eq!(
        result["execution"]["status"], "executed",
        "{stderr} {result}"
    );
    assert!(
        fs::read_to_string(&out)
            .expect("output")
            .contains("Bound script")
    );
    let (other, _) = run_static_expand(
        root,
        &out,
        &["--execute", "--execute-asset-prefix", "/docs/v20/"],
    );
    assert_eq!(other["execution"]["status"], "execution-failed");
    assert!(
        other["execution"]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("outside the declared asset prefix")),
        "{other}"
    );
}

#[test]
fn literal_document_path_requires_unchanged_content_and_listener_only_routing() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let project = root.join("static-project");
    let report = root.join("report.json");
    let out = root.join("out.json");
    let url = "https://dui.local/examples.html";
    let listener = "window.addEventListener('hashchange', () => {});";
    let scripts = r#"<script type="application/json">{"boot":true}</script><script type="module" src="/site.js"></script>"#;
    write_static_fixture(root, listener, scripts);
    let run = |component: &str, address: &str| {
        let (response, stderr) = run_static_expand_component(
            root,
            component,
            &out,
            &[
                "--execute",
                "--execute-root",
                project.to_str().expect("root"),
                "--execute-base-url",
                address,
                "--execution-report",
                report.to_str().expect("report"),
            ],
        );
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        let details: Value =
            serde_json::from_slice(&fs::read(&report).expect("report")).expect("details");
        (response, details)
    };
    let component = "examples.html#document";
    let (ok, details) = run(component, url);
    assert_eq!(ok["execution"]["status"], "executed", "{ok}");
    assert_eq!(details["routing"]["retainedDocumentPath"], true);
    assert_eq!(details["routing"]["observedMode"], "path");
    assert_eq!(details["routing"]["hashchangeListeners"], 1);
    assert_eq!(details["settledUrl"], url);
    for change in [
        "location.hash = '/login';",
        "history.replaceState({}, '', '/login');",
        "document.querySelector('h1').textContent = 'Other';",
        "document.querySelector('main').replaceWith(document.querySelector('main').cloneNode(true));",
        "document.querySelector('button').textContent = 'Other';",
        "document.querySelector('main').hidden = true;",
    ] {
        fs::write(project.join("site.js"), format!("{listener}\n{change}")).expect("script");
        let (result, details) = run(component, url);
        assert_ne!(
            details["routing"]["retainedDocumentPath"], true,
            "{change} {details}"
        );
        assert_eq!(
            result["execution"]["status"], "execution-failed",
            "{change} {result}"
        );
    }
    fs::write(project.join("site.js"), listener).expect("module");
    let page = project.join("examples.html");
    let original = fs::read_to_string(&page).expect("page");
    fs::write(page, format!("{original}<!-- drift -->")).expect("drift");
    let (stale, details) = run(component, url);
    assert_eq!(stale["execution"]["status"], "execution-failed");
    assert_eq!(details["routing"]["observedMode"], "hash");
    let (_, index) = run("index.html#document", "https://dui.local/");
    assert_ne!(index["routing"]["retainedDocumentPath"], true);
}

#[test]
fn static_directory_mount_binds_relative_and_absolute_scripts_before_classification() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let project = root.join("static-project");
    let report = root.join("route.json");
    let out = root.join("out.json");
    write_static_fixture(
        root,
        "window.first = true;",
        r#"<script src="./site.js"></script><script src="/site/v2/next.js"></script>"#,
    );
    let second = project.join("next.js");
    fs::write(&second, "if (!window.first) throw Error('order'); document.querySelector('button').setAttribute('aria-selected', 'true');").expect("script");
    let run = |flag: &str| {
        run_static_expand_component(
            root,
            "index.html#document",
            &out,
            &[
                "--execute",
                "--execute-root",
                project.to_str().expect("root"),
                flag,
                "/site/v2/",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        )
        .0
    };
    let ok = run("--execute-site-prefix");
    assert_eq!(ok["execution"]["status"], "executed", "{ok}");
    let details: Value = serde_json::from_slice(&fs::read(&report).expect("report")).expect("json");
    assert_eq!(details["routing"]["retainedMappedRoute"], "/");
    assert_eq!(details["routing"]["documentBinding"]["retainedBody"], true);
    assert_eq!(details["settledUrl"], "https://dui.local/site/v2/");
    assert_eq!(
        run("--execute-asset-prefix")["execution"]["status"],
        "execution-failed"
    );
    for change in [
        "document.querySelector('button').textContent='Changed';",
        "document.body.replaceWith(document.body.cloneNode(true));",
        "document.querySelector('button').hidden=true;",
        "document.querySelector('main').setAttribute('aria-hidden','true');",
        "document.querySelector('main').prepend(document.querySelector('button'));",
        "history.replaceState({}, '', '/site/v2/other');",
        "location.hash='/other';",
    ] {
        fs::write(&second, change).expect("changed script");
        let result = run("--execute-site-prefix");
        assert_eq!(
            result["execution"]["status"], "execution-failed",
            "{change} {result}"
        );
    }
    fs::write(&second, "window.ready=true;").expect("script");
    let page = project.join("index.html");
    let markup = fs::read_to_string(&page).expect("html");
    fs::write(&page, format!("{markup}<!-- drift -->")).expect("drift");
    assert_eq!(
        run("--execute-site-prefix")["execution"]["status"],
        "execution-failed"
    );
}

#[test]
fn selected_document_cannot_borrow_a_later_mount() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    write_fixture(
        root,
        r#"
setTimeout(() => {
  const host = document.body.appendChild(document.createElement('main'));
  host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
  host.textContent = 'Later';
}, 900);"#,
    );
    let out = root.join("expanded.json");
    let (early, stderr) = run_expand(root, &out, &["--execute", "--execute-time-ms", "500"]);
    assert!(
        early.to_string().contains("execution-mount-unproven"),
        "{early} {stderr}"
    );
    let (late, stderr) = run_expand(root, &out, &["--execute", "--execute-time-ms", "900"]);
    assert_eq!(late["execution"]["status"], "executed", "{late} {stderr}");
}

#[test]
fn selected_document_binds_hydration_and_requests_before_later_navigation() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    let project = root.join("static-project");
    write_static_fixture(
        root,
        r#"
window.addEventListener('hashchange', () => {});
localStorage.getItem('theme');
fetch('/site/v2/first.json');
setTimeout(() => {
  document.querySelector('main').replaceWith(document.querySelector('main').cloneNode(true));
  history.replaceState({}, '', '/site/v2/other.html');
  window.onpopstate = () => {};
  localStorage.getItem('theme');
  fetch('/site/v2/late.json');
  fetch('/unavailable');
}, 900);
"#,
        r#"<script type="application/json">{"boot":true}</script><script type="module" src="/site/v2/site.js"></script>"#,
    );
    for name in ["first.json", "late.json"] {
        fs::write(project.join(name), "{}").expect("data");
    }
    let report = root.join("route.json");
    let run = |time: &str| {
        run_static_expand_component(
            root,
            "examples.html#document",
            &root.join("out.json"),
            &[
                "--execute",
                "--execute-root",
                project.to_str().expect("root"),
                "--execute-site-prefix",
                "/site/v2/",
                "--execute-time-ms",
                time,
                "--execution-report",
                report.to_str().expect("report"),
            ],
        )
        .0
    };
    let early = run("500");
    assert_eq!(early["execution"]["status"], "executed", "{early}");
    let d = report_json(&report);
    assert_eq!(d["routing"]["retainedMappedRoute"], "/examples.html");
    assert_eq!(d["routing"]["pathHistoryCalls"], 0);
    assert_eq!(d["routing"]["popstateListeners"], 0);
    assert_eq!(d["routing"]["documentBinding"]["retainedMain"], true);
    assert_eq!(d["storageReads"][0]["count"], 1);
    assert!(d["network"]["answered"].to_string().contains("first.json"));
    assert!(!d["network"].to_string().contains("late.json"));
    assert_eq!(d["network"]["pending"], serde_json::json!([]));
    let late = run("900");
    assert_eq!(late["execution"]["status"], "execution-failed", "{late}");
    let d = report_json(&report);
    assert_eq!(d["routing"]["pathHistoryCalls"], 1);
    assert_eq!(d["routing"]["documentBinding"]["retainedMain"], false);
    assert!(d["network"]["answered"].to_string().contains("late.json"));
    assert_eq!(d["storageReads"][0]["count"], 2);
    // Keep the URL and text identical. Restoring the original element
    // after settle cannot retroactively prove a clone at the earlier time.
    fs::write(
        project.join("site.js"),
        r#"
window.addEventListener('hashchange', () => {});
const original = document.querySelector('main');
const copy = original.cloneNode(true);
original.replaceWith(copy);
setTimeout(() => copy.replaceWith(original), 900);
"#,
    )
    .expect("module");
    let cloned = run("500");
    assert_eq!(
        cloned["execution"]["status"], "execution-failed",
        "{cloned}"
    );
    assert_eq!(
        report_json(&report)["routing"]["documentBinding"]["retainedMain"],
        false
    );
    let restored = run("900");
    assert_eq!(restored["execution"]["status"], "executed", "{restored}");
    assert_eq!(
        report_json(&report)["routing"]["documentBinding"]["retainedMain"],
        true
    );
}

#[test]
fn selected_document_keeps_article_headings_bound_to_their_original_owners() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    let project = root.join("static-project");
    let markup = r#"<script type="application/json">{"boot":true}</script><script type="module" src="/site/v2/site.js"></script>"#;
    let cards = "<h1>Directory</h1><article><h1>Person</h1><p>Role</p></article><article><h1>Person</h1><p>Role</p></article>";
    let report = root.join("route.json");
    let run = |html: &str, script: &str| {
        write_static_heading_fixture(
            root,
            &format!(
                "window.addEventListener('hashchange', () => {{}}); const main=document.querySelector('main'); const cards=main.querySelectorAll('article'); {script}"
            ),
            markup,
            html,
        );
        run_static_expand_component(
            root,
            "examples.html#document",
            &root.join("out.json"),
            &[
                "--execute",
                "--execute-root",
                project.to_str().expect("root"),
                "--execute-site-prefix",
                "/site/v2/",
                "--execute-time-ms",
                "500",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        )
        .0
    };
    let ok = run(cards, "");
    assert_eq!(ok["execution"]["status"], "executed", "{ok}");
    assert_eq!(
        report_json(&report)["routing"]["documentBinding"]["retainedHeading"],
        true
    );
    for script in [
        "cards[0].querySelector('h1').replaceWith(cards[0].querySelector('h1').cloneNode(true));",
        "cards[1].before(cards[0].cloneNode(true)); cards[0].remove();",
        "cards[0].before(cards[1]);",
        "const other=document.createElement('article'); cards[0].replaceWith(other); other.append(...cards[0].childNodes);",
        "cards[1].setAttribute('aria-hidden','TRUE');",
        "main.append(cards[0].querySelector('h1'));",
    ] {
        let rejected = run(cards, script);
        assert_eq!(
            rejected["execution"]["status"], "execution-failed",
            "{script} {rejected}"
        );
    }
    for ambiguous in [
        "<h1>Heading</h1><h1>Peer</h1>",
        "<article><h1>Card</h1></article><article><h1>Card</h1></article>",
    ] {
        let rejected = run(ambiguous, "");
        assert_eq!(
            rejected["execution"]["status"], "execution-failed",
            "{ambiguous} {rejected}"
        );
    }
}

#[test]
fn public_document_prefix_binds_only_the_mapped_page_and_keeps_failed_hydration_blocked() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let project = root.join("static-project");
    let report = root.join("route.json");
    let out = root.join("out.json");
    let listener = "window.addEventListener('hashchange', () => {});";
    write_static_fixture(
        root,
        listener,
        r#"<script type="application/json">{"boot":true}</script><script type="module" src="/site/v2/site.js"></script>"#,
    );
    let run = |component: &str, flag: &str| {
        run_static_expand_component(
            root,
            component,
            &out,
            &[
                "--execute",
                "--execute-root",
                project.to_str().expect("root"),
                flag,
                "/site/v2/",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        )
        .0
    };
    let page = "examples.html#document";
    let ok = run(page, "--execute-site-prefix");
    assert_eq!(ok["execution"]["status"], "executed", "{ok}");
    let details: Value =
        serde_json::from_slice(&fs::read(&report).expect("report")).expect("details");
    assert_eq!(details["input"]["sitePrefix"], "/site/v2/");
    assert_eq!(details["routing"]["retainedMappedRoute"], "/examples.html");
    assert_eq!(
        details["settledUrl"],
        "https://dui.local/site/v2/examples.html"
    );
    assert_eq!(
        run("index.html#document", "--execute-site-prefix")["execution"]["status"],
        "execution-failed"
    );
    for js in [
        "document.querySelector('main').innerHTML='<h1>Not found</h1>';",
        "location.hash='/other';",
        "history.replaceState({}, '', '/site/v2/other.html');",
    ] {
        fs::write(project.join("site.js"), format!("{listener}\n{js}")).expect("module");
        let denied = run(page, "--execute-site-prefix");
        assert_eq!(
            denied["execution"]["status"], "execution-failed",
            "{denied}"
        );
    }
    fs::write(project.join("site.js"), listener).expect("module");
    fs::write(project.join("examples.html"),"<!doctype html><html><body><main><h1>Other</h1><p>Changed</p></main><script>void 0</script><script type=module src='/site/v2/site.js'></script></body></html>").expect("replacement");
    assert_eq!(
        run(page, "--execute-site-prefix")["execution"]["status"],
        "execution-failed"
    );
}
fn dependency_fixture(root: &Path) {
    write_fixture(
        root,
        r#"
        const {label}=await import('./late.js');
        const extra=await (await fetch('/data.txt')).text();
        const main=document.createElement('main');
        main.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
        main.textContent=label+' '+extra;
        document.body.appendChild(main);
    "#,
    );
    fs::write(
        root.join("project/dist/assets/late.js"),
        "export const label='Alpha';",
    )
    .expect("chunk");
    fs::write(root.join("project/dist/data.txt"), "First").expect("response");
    fs::create_dir_all(root.join("home")).expect("home");
}

fn dependency_run(root: &Path) -> Value {
    let report = root.join("report.json");
    let (response, stderr) = run_expand_offline_with_home(
        root,
        &root.join("out.json"),
        &root.join("cache"),
        &root.join("home"),
        &["--execution-report", report.to_str().expect("path")],
    );
    assert_eq!(response["status"], "ok", "{response} {stderr}");
    if report.is_file() {
        assert!(read_expanded(&report).get("artifactReads").is_none());
    }
    response["execution"].clone()
}

#[test]
fn build_evidence_invalidates_late_modules_and_local_responses_without_mtime_changes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    dependency_fixture(root);
    let chunk = root.join("project/dist/assets/late.js");
    let data = root.join("project/dist/data.txt");
    for (file, text, expected) in [
        (&chunk, "export const label='Alpha';", "Alpha First"),
        (&chunk, "export const label='Bravo';", "Bravo First"),
        (&data, "Other", "Bravo Other"),
    ] {
        let mtime = file
            .metadata()
            .expect("metadata")
            .modified()
            .expect("modified");
        fs::write(file, text).expect("replacement");
        fs::File::options()
            .write(true)
            .open(file)
            .expect("open")
            .set_modified(mtime)
            .expect("time");
        let execution = dependency_run(root);
        assert_eq!(execution["status"], "executed", "{execution}");
        assert_eq!(
            execution["evidence"]["buildEvidence"],
            serde_json::json!({"producerBound":false,"runtimeFiles":4})
        );
        assert!(
            read_expanded(&root.join("out.json"))
                .to_string()
                .contains(expected),
            "{expected}"
        );
        let report = read_expanded(&root.join("report.json"));
        assert_eq!(dependency_run(root)["status"], "executed");
        assert_eq!(
            report,
            read_expanded(&root.join("report.json")),
            "identical cache replay"
        );
    }
}

#[test]
fn build_evidence_requires_the_modeled_sources_consumed_outputs_and_selected_inputs() {
    use sha2::{Digest, Sha256};
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    dependency_fixture(root);
    let digest = |bytes: &[u8]| format!("{:x}", Sha256::digest(bytes));
    let project = root.join("project");
    let source = project.join("src/routes/login.tsx");
    fs::create_dir_all(source.parent().expect("src")).expect("source folder");
    fs::write(&source, "Alpha").expect("source");
    let model_path = root.join("model/source-model.json");
    let mut model = read_expanded(&model_path);
    model["files"][0]["sha256"] = Value::String(digest(b"Alpha"));
    fs::write(&model_path, model.to_string()).expect("model");
    let snapshot = root.join("model/snapshot.json");
    let meta = read_expanded(&snapshot);
    let inputs_path = root.join("inputs.json");
    let inputs = read_expanded(&inputs_path);
    let mut outputs = Vec::new();
    for path in [
        "index.html",
        "assets/index.js",
        "assets/late.js",
        "data.txt",
    ] {
        outputs.push(serde_json::json!({"path":path,"sha256":digest(&fs::read(project.join("dist").join(path)).expect("asset"))}));
    }
    let proof = serde_json::json!({"version":1, "sources":[{"path":"src/routes/login.tsx","sha256":digest(b"Alpha")}],
        "artifacts":outputs,"inputsSha256":digest(&serde_json::to_vec(&inputs).expect("inputs"))});
    let run = |bound: &Value| {
        let mut snapshot_value = meta.clone();
        snapshot_value["buildProof"] = bound.clone();
        fs::write(&snapshot, snapshot_value.to_string()).expect("snapshot");
        dependency_run(root)
    };
    let check = |result: Value| {
        assert_eq!(result["status"], "execution-failed", "{result}");
        assert_eq!(result["fallback"], "static-labelled");
        assert!(!result.to_string().contains("login.tsx"));
    };
    let first = run(&proof);
    assert_eq!(first["status"], "executed", "{first}");
    assert_eq!(first["evidence"]["buildEvidence"]["producerBound"], true);
    assert_eq!(run(&proof)["status"], "executed");
    for missing in [2, 3] {
        let mut partial = proof.clone();
        partial["artifacts"]
            .as_array_mut()
            .expect("entries")
            .remove(missing);
        check(run(&partial));
    }
    for invalid in [
        "../src/routes/login.tsx",
        "/etc/invalid",
        "assets/../index.html",
        "assets//index.js",
    ] {
        let mut bad = proof.clone();
        bad["artifacts"][0]["path"] = invalid.into();
        check(run(&bad));
    }
    fs::write(&source, "Bravo").expect("changed source");
    check(run(&proof));
    fs::write(&source, "Alpha").expect("restored");
    let mut other = inputs.clone();
    other["states"]["default"]["execution"]["resources"] =
        serde_json::json!({"/other":{"body":"changed"}});
    fs::write(&inputs_path, other.to_string()).expect("inputs");
    check(run(&proof));
    fs::write(&inputs_path, inputs.to_string()).expect("restore");
    fs::write(
        project.join("dist/assets/late.js"),
        "export const label='Bravo';",
    )
    .expect("rebuild");
    check(run(&proof));
}

#[test]
fn remote_font_binding_tracks_font_only_changes_across_executions() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    write_remote_stylesheet_fixture(root);
    let home = root.join("home");
    let cache = root.join("remote-cache");
    let sheet_sha = seed_remote_cache(
        &cache,
        REMOTE_SHEET,
        "text/css",
        b"@font-face{font-family:Probe;src:url(files/remote.woff2) format('woff2')}",
    );
    for (index, tag) in [1u8, 1, 2, 0].into_iter().enumerate() {
        // Same route, archive, CSS and URL throughout. Only the recorded font changes.
        let mut bytes = [tag; 68];
        if tag != 0 {
            bytes[..4].copy_from_slice(b"wOF2");
        }
        let digest = seed_remote_cache(&cache, REMOTE_FONT, "font/woff2", &bytes);
        let out = root.join(format!("attempt-{index}/output.json"));
        let (result, stderr) = run_expand_offline_with_home(root, &out, &cache, &home, &[]);
        assert_eq!(
            result["execution"]["status"], "executed",
            "{stderr} {result}"
        );
        let model = read_expanded(&out);
        let face = model["documentStyle"]["fontFaces"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|f| f["family"] == "Probe");
        let asset = format!("asset-{digest}.woff2");
        let file = out.with_file_name(&asset);
        if tag == 0 {
            assert!(face.is_none());
            assert!(!file.exists());
        } else {
            let face = face.expect("screen-bound face");
            assert_eq!(face["screenEvidence"]["status"], "applies");
            assert_eq!(face["stylesheetSha256"], sheet_sha);
            assert_eq!(face["sources"][0]["asset"], asset);
            assert_eq!(fs::read(file).expect("output asset"), bytes);
            assert!(!root.join("model").join(asset).exists());
        }
    }
}

/// Runs a generated document whose module script reads `#probe`'s height and returns the
/// recorded answer together with the execution report.
fn percentage_calc_probe(body: &str) -> (String, Value) {
    let html = r#"<!doctype html><html><head><style>body{margin:0}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = format!(
        r#"
document.querySelector('main').innerHTML = {body:?};
const probe = document.getElementById('probe');
const height = probe.getBoundingClientRect().height;
document.body.dataset.answer = Number.isFinite(height) ? String(height) : 'unknown';
"#
    );
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, &script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    let answer = document
        .split("data-answer=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("answer attribute")
        .to_owned();
    (answer, report)
}

#[test]
fn percentage_calc_height_resolves_for_a_flex_item_in_a_definite_container() {
    // CSS Flexbox 1 §9.8 item 1 and CSS2 §10.5: the inline-flex container's height is a
    // definite 36px border box, so the button's `calc(100% - 1px)` resolves against the
    // 30px content box. Chrome answers 29px.
    let (answer, report) = percentage_calc_probe(
        r#"<div style="display:inline-flex;height:36px;padding:3px;box-sizing:border-box"><button id="probe" style="display:inline-flex;flex:1;height:calc(100% - 1px);box-sizing:border-box">A</button></div>"#,
    );
    assert_eq!(answer, "29", "{report}");
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{report}"
    );
}

#[test]
fn percentage_calc_height_resolves_in_a_block_level_definite_flex_container() {
    // CSS Flexbox 1 §9.8: a block-level flex container with a definite 40px height gives its
    // row items a definite percentage basis. Chrome answers 39px.
    let (answer, report) = percentage_calc_probe(
        r#"<div style="display:flex;height:40px"><div id="probe" style="flex:1;height:calc(100% - 1px)">A</div></div>"#,
    );
    assert_eq!(answer, "39", "{report}");
}

#[test]
fn percentage_calc_height_stays_unknown_without_a_definite_container() {
    for (label, body) in [
        (
            "content-sized container",
            r#"<div style="display:inline-flex;padding:3px"><button id="probe" style="display:inline-flex;flex:1;height:calc(100% - 1px)">A</button></div>"#,
        ),
        (
            "basis depends on an unresolved sibling",
            r#"<div style="display:flex;flex-direction:column;height:80px"><div style="height:calc(10% + var(--missing))">B</div><div style="display:flex;flex:1"><div id="probe" style="height:calc(100% - 1px)">A</div></div></div>"#,
        ),
    ] {
        let (answer, report) = percentage_calc_probe(body);
        assert_eq!(answer, "unknown", "{label}: {report}");
        assert!(
            report["measurementReads"]["nonFiniteAnswers"]["count"]
                .as_u64()
                .is_some_and(|count| count > 0),
            "{label}: {report}"
        );
    }
}

fn assert_json_matches_zoom_reference(actual: &Value, expected: &Value, path: &str) {
    match (actual, expected) {
        (Value::Number(actual), Value::Number(expected)) => {
            let actual = actual.as_f64().expect("actual finite number");
            let expected = expected.as_f64().expect("expected finite number");
            assert!(
                (actual - expected).abs() <= 0.001,
                "{path}: expected {expected}, got {actual}"
            );
        }
        (Value::Array(actual), Value::Array(expected)) => {
            assert_eq!(actual.len(), expected.len(), "{path}: array length");
            for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
                assert_json_matches_zoom_reference(actual, expected, &format!("{path}[{index}]"));
            }
        }
        (Value::Object(actual), Value::Object(expected)) => {
            assert_eq!(
                actual.keys().collect::<Vec<_>>(),
                expected.keys().collect::<Vec<_>>(),
                "{path}: object keys"
            );
            for (key, expected) in expected {
                assert_json_matches_zoom_reference(
                    actual.get(key).expect("object key"),
                    expected,
                    &format!("{path}.{key}"),
                );
            }
        }
        _ => assert_eq!(actual, expected, "{path}"),
    }
}

#[test]
fn zoom_fact_fixture_matches_committed_chrome_reference() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = include_str!("fixtures/chrome-facts/1575.html");
    let font =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chrome-facts/1537-lh-hhea.ttf");
    fs::create_dir_all(root.join("doc-app/dist")).expect("zoom fixture dist");
    for target in [
        root.join("doc-app/1537-lh-hhea.ttf"),
        root.join("doc-app/dist/1537-lh-hhea.ttf"),
    ] {
        fs::copy(&font, target).expect("copy zoom fixture font");
    }
    write_document_app_fixture(root, html, html, "", &[]);
    let source_model: Value = serde_json::from_slice(
        &fs::read(root.join("doc-model/source-model.json")).expect("zoom fixture source model"),
    )
    .expect("zoom fixture source model json");
    let font_asset = source_model["documentStyle"]["fontFaces"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|face| face["family"] == "DuiZoomLineHeight")
        .and_then(|face| face["sources"].as_array())
        .into_iter()
        .flatten()
        .find_map(|source| source["asset"].as_str())
        .expect("zoom fixture font asset");
    fs::copy(&font, root.join("doc-model").join(font_asset))
        .expect("copy zoom fixture archive font");
    let out = root.join("expanded.json");
    let report_path = root.join("report.json");
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .arg("expand")
        .arg(root.join("doc-model/source-model.json"))
        .arg("--component")
        .arg("index.html#document")
        .arg("--width")
        .arg("800")
        .arg("--height")
        .arg("600")
        .arg("--out")
        .arg(&out)
        .arg("--execute")
        .arg("--execute-root")
        .arg(root.join("doc-app/dist"))
        .arg("--execution-report")
        .arg(&report_path)
        .output()
        .expect("dui expand runs");
    let response: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        serde_json::json!({
            "status":"not-json",
            "stderr":String::from_utf8_lossy(&output.stderr)
        })
    });
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report_path);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("measurement reads");
    assert!(
        !reads.is_empty() && reads.iter().all(|read| read["status"] == "known"),
        "{reads:?}"
    );
    let document = report["html"].as_str().expect("executed html");
    let encoded = document
        .split("data-answer=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("answer attribute");
    let answer_text = encoded.replace("&quot;", "\"");
    let actual: Value = serde_json::from_str(&answer_text)
        .unwrap_or_else(|error| panic!("answer json {error}: {answer_text}"));
    let expected: Value =
        serde_json::from_str(include_str!("fixtures/chrome-facts/1575.chrome.json"))
            .expect("chrome reference json");
    assert_json_matches_zoom_reference(&actual, &expected, "$");
}

#[test]
fn initial_virtualized_range_uses_scrollport_clipping_at_read_time() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}
main{position:absolute;inset:0}
.frame{position:absolute;left:20px;right:20px;top:80px;height:420px}
.host{position:absolute;left:0;top:0;width:100%;height:100%;display:flex;flex-direction:column;overflow:hidden}
.view{position:relative;height:100%;display:flex;flex-direction:column;font-size:14px;line-height:20px}
.scroller{display:flex;align-items:flex-start;position:relative;height:100%;overflow-x:auto}
.gutter{flex-shrink:0;display:flex;height:100%;box-sizing:border-box;width:28px;inset-inline-start:0}
.gutterColumn{display:flex;flex-direction:column;flex-shrink:0;box-sizing:border-box;min-height:100%;overflow:hidden}
.gutterElement{box-sizing:border-box;padding:0 3px 0 5px;min-width:20px;text-align:right;white-space:nowrap}
.content{margin:0;flex-grow:2;flex-shrink:0;display:block;white-space:pre;box-sizing:border-box;min-height:100%;padding:4px 0}
.row{display:block;padding:0 2px 0 6px}
.gap{display:block}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const total = 79;
const estimate = 14;
const initialCount = 36;
const overscan = 500;
const host = document.querySelector('main');
const frame = host.appendChild(document.createElement('div'));
frame.className = 'frame';
const box = frame.appendChild(document.createElement('div'));
box.className = 'host';
const view = box.appendChild(document.createElement('div'));
view.className = 'view';
const scroller = view.appendChild(document.createElement('div'));
scroller.className = 'scroller';
const gutter = scroller.appendChild(document.createElement('aside'));
gutter.className = 'gutter';
gutter.style.minHeight = (total * estimate) + 'px';
gutter.style.position = 'sticky';
const gutterColumn = gutter.appendChild(document.createElement('div'));
gutterColumn.className = 'gutterColumn';
const content = scroller.appendChild(document.createElement('article'));
content.className = 'content';
function render(count) {
  content.textContent = '';
  gutterColumn.textContent = '';
  for (let i = 0; i < count; i++) {
    const row = content.appendChild(document.createElement('div'));
    row.className = 'row';
    if (i % 9 === 3) {
      row.appendChild(document.createElement('br'));
    } else {
      const first = row.appendChild(document.createElement('span'));
      first.textContent = 'row';
      const second = row.appendChild(document.createElement('span'));
      second.textContent = ' ' + (i + 1);
    }
    const number = gutterColumn.appendChild(document.createElement('div'));
    number.className = 'gutterElement';
    number.style.height = estimate + 'px';
    number.textContent = String(i + 1);
  }
  if (count < total) {
    const gap = content.appendChild(document.createElement('div'));
    gap.className = 'gap';
    gap.style.height = ((total - count) * estimate) + 'px';
  }
}
function visibleContentBottom() {
  const rect = content.getBoundingClientRect();
  const win = content.ownerDocument.defaultView;
  let top = Math.max(0, rect.top);
  let bottom = Math.min(win.innerHeight, rect.bottom);
  for (let parent = content.parentElement; parent && parent !== document.body; parent = parent.parentElement) {
    const style = win.getComputedStyle(parent);
    if ((parent.scrollHeight > parent.clientHeight || parent.scrollWidth > parent.clientWidth) && style.overflow !== 'visible') {
      const parentRect = parent.getBoundingClientRect();
      top = Math.max(top, parentRect.top);
      bottom = Math.min(parent === content.parentElement ? win.innerHeight : bottom, parentRect.bottom);
    }
  }
  return Math.max(top, bottom) - (rect.top + 4);
}
render(initialCount);
const visibleBottom = visibleContentBottom();
let count = initialCount;
if (overscan < visibleBottom + 10) {
  count = Math.min(total, Math.ceil((visibleBottom + overscan) / estimate));
  render(count);
}
host.dataset.visibleBottom = String(visibleBottom);
host.dataset.count = String(count);
host.dataset.metrics = [scroller.scrollHeight, scroller.clientHeight, content.getBoundingClientRect().height].join('/');
host.dataset.scrollPosition = [scroller.scrollLeft, scroller.scrollTop].join('/');
host.dataset.overscan = String(overscan);
"#;
    for (width, height) in [(1440.0, 920.0), (768.0, 1024.0), (390.0, 844.0)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, html, html, script, &[]);
        let path = root.join("report.json");
        let inputs = write_document_inputs_with_overlay_scrollbars(root);
        let (response, stderr) = run_document_app_expand_size(
            root,
            "index.html#document",
            width,
            height,
            &root.join("expanded.json"),
            &[
                "--execution-report",
                path.to_str().expect("report"),
                "--inputs",
                inputs.to_str().expect("inputs"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{width}x{height}: {stderr} {response}"
        );
        let report = report_json(&path);
        let document = report["html"].as_str().expect("document");
        assert!(
            document.contains(r#"data-scroll-position="0/0""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-overscan="500""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-visible-bottom="416""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-count="36""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-metrics="1330/420/1330""#),
            "{width}x{height}: {document}"
        );
        assert!(
            response["execution"]["verification"].is_null(),
            "{width}x{height}: {response}"
        );
        let reads = report["measurementReads"]["reads"]
            .as_array()
            .expect("measurement reads");
        let first_scroll_height = reads
            .iter()
            .find(|read| read["api"] == "scrollHeight")
            .expect("scrollHeight read");
        assert_eq!(
            first_scroll_height["status"], "known",
            "{width}x{height}: {reads:?}"
        );
        assert_eq!(first_scroll_height["answer"], 1330, "{reads:?}");
        let first_client_height = reads
            .iter()
            .find(|read| read["api"] == "clientHeight")
            .expect("clientHeight read");
        assert_eq!(first_client_height["status"], "known", "{reads:?}");
        assert_eq!(first_client_height["answer"], 420, "{reads:?}");
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
            "{width}x{height}: {reads:?}"
        );
    }
}

#[test]
fn nested_scrollports_keep_variable_height_virtualized_range_unexpanded() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}
main{position:absolute;inset:0}
.outer{position:absolute;left:12px;right:12px;top:0;height:600px;overflow:auto}
.before{height:120px}
.inner{height:260px;overflow:auto;font-size:14px;line-height:20px}
.sticky{position:sticky;top:0;height:28px;overflow:hidden}
.item{display:block;overflow:hidden;white-space:nowrap}
.gap{display:block}
.after{height:500px}
.control{position:absolute;left:12px;top:620px;height:150px;width:240px;overflow:auto}
.controlRow{height:20px;overflow:hidden;white-space:nowrap}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const total = 60;
const initialCount = 12;
const overscan = 500;
const host = document.querySelector('main');
const outer = host.appendChild(document.createElement('div'));
outer.className = 'outer';
const before = outer.appendChild(document.createElement('div'));
before.className = 'before';
const inner = outer.appendChild(document.createElement('div'));
inner.className = 'inner';
const sticky = inner.appendChild(document.createElement('div'));
sticky.className = 'sticky';
sticky.textContent = 'fixed header';
const content = inner.appendChild(document.createElement('article'));
const after = outer.appendChild(document.createElement('div'));
after.className = 'after';
function itemHeight(index) {
  return 18 + (index % 3) * 8;
}
function render(count) {
  content.textContent = '';
  for (let i = 0; i < count; i++) {
    if (i % 10 === 4) {
      const media = content.appendChild(document.createElement('canvas'));
      media.className = 'item replacement';
      media.style.display = 'block';
      media.style.width = '32px';
      media.style.height = itemHeight(i) + 'px';
      continue;
    }
    const row = content.appendChild(document.createElement('div'));
    row.className = 'item';
    row.style.height = itemHeight(i) + 'px';
    row.textContent = 'variable row ' + (i + 1);
  }
  if (count < total) {
    let remaining = 0;
    for (let i = count; i < total; i++) remaining += itemHeight(i);
    const gap = content.appendChild(document.createElement('div'));
    gap.className = 'gap';
    gap.style.height = remaining + 'px';
  }
}
function visibleContentBottom() {
  const rect = content.getBoundingClientRect();
  const win = content.ownerDocument.defaultView;
  let top = Math.max(0, rect.top);
  let bottom = Math.min(win.innerHeight, rect.bottom);
  for (let parent = content.parentElement; parent && parent !== document.body; parent = parent.parentElement) {
    const style = win.getComputedStyle(parent);
    if ((parent.scrollHeight > parent.clientHeight || parent.scrollWidth > parent.clientWidth) && style.overflow !== 'visible') {
      const parentRect = parent.getBoundingClientRect();
      top = Math.max(top, parentRect.top);
      bottom = Math.min(parent === content.parentElement ? win.innerHeight : bottom, parentRect.bottom);
    }
  }
  return Math.max(top, bottom) - rect.top;
}
render(initialCount);
const visibleBottom = visibleContentBottom();
let count = initialCount;
if (overscan < visibleBottom + 10) {
  let budget = visibleBottom + overscan;
  count = 0;
  while (count < total && budget > 0) {
    budget -= itemHeight(count);
    count++;
  }
  render(count);
}
const control = host.appendChild(document.createElement('div'));
control.className = 'control';
for (let i = 0; i < 10; i++) {
  const row = control.appendChild(document.createElement('div'));
  row.className = 'controlRow';
  row.textContent = 'control ' + (i + 1);
}
host.dataset.visibleBottom = String(visibleBottom);
host.dataset.count = String(count);
host.dataset.innerMetrics = [inner.scrollHeight, inner.clientHeight].join('/');
host.dataset.outerMetrics = [outer.scrollHeight, outer.clientHeight].join('/');
host.dataset.controlMetrics = [control.scrollHeight, control.clientHeight, control.childElementCount].join('/');
host.dataset.scrollPositions = [inner.scrollLeft, inner.scrollTop, outer.scrollLeft, outer.scrollTop].join('/');
host.dataset.overscan = String(overscan);
"#;
    for (width, height) in [(1440.0, 920.0), (768.0, 1024.0), (390.0, 844.0)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, html, html, script, &[]);
        let path = root.join("report.json");
        let inputs = write_document_inputs_with_overlay_scrollbars(root);
        let (response, stderr) = run_document_app_expand_size(
            root,
            "index.html#document",
            width,
            height,
            &root.join("expanded.json"),
            &[
                "--execution-report",
                path.to_str().expect("report"),
                "--inputs",
                inputs.to_str().expect("inputs"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{width}x{height}: {stderr} {response}"
        );
        let report = report_json(&path);
        let document = report["html"].as_str().expect("document");
        assert!(
            document.contains(r#"data-scroll-positions="0/0/0/0""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-overscan="500""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-visible-bottom="232""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-count="12""#),
            "{width}x{height}: {document}"
        );
        assert!(document.contains("<canvas"), "{width}x{height}: {document}");
        assert!(
            response["execution"]["verification"].is_null(),
            "{width}x{height}: {response}"
        );
        assert!(
            document.contains(r#"data-inner-metrics="1588/260""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-outer-metrics="880/600""#),
            "{width}x{height}: {document}"
        );
        assert!(
            document.contains(r#"data-control-metrics="200/150/10""#),
            "{width}x{height}: {document}"
        );
        let reads = report["measurementReads"]["reads"]
            .as_array()
            .expect("measurement reads");
        let scroll_reads = reads
            .iter()
            .filter(|read| read["api"] == "scrollHeight")
            .collect::<Vec<_>>();
        assert!(
            scroll_reads.len() >= 3 && scroll_reads.iter().all(|read| read["status"] == "known"),
            "{width}x{height}: {scroll_reads:?}"
        );
        assert_eq!(scroll_reads[0]["answer"], 1588, "{scroll_reads:?}");
        assert!(
            scroll_reads
                .iter()
                .any(|read| read["answer"] == 880 && read["status"] == "known"),
            "{scroll_reads:?}"
        );
        assert!(
            scroll_reads
                .iter()
                .any(|read| read["answer"] == 200 && read["status"] == "known"),
            "{scroll_reads:?}"
        );
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
            "{width}x{height}: {reads:?}"
        );
    }
}

#[test]
fn incomplete_scrollport_size_keeps_virtualized_measurement_explicitly_unproven() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}
main{width:300px}
.port{height:100px;overflow:auto}
.row{white-space:pre-wrap}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
const port = host.appendChild(document.createElement('div'));
port.className = 'port';
const content = port.appendChild(document.createElement('article'));
for (let i = 0; i < 20; i++) {
  const row = content.appendChild(document.createElement('div'));
  row.className = 'row';
  row.textContent = 'wrapping row ' + (i + 1) + ' with enough inline text to make the line count depend on the inline size';
}
host.dataset.metrics = [port.clientHeight, port.scrollHeight].join('/');
"#;
    for (width, height) in [(1440.0, 920.0), (768.0, 1024.0), (390.0, 844.0)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, html, html, script, &[]);
        let path = root.join("report.json");
        let inputs = write_document_inputs_with_overlay_scrollbars(root);
        let (response, stderr) = run_document_app_expand_size(
            root,
            "index.html#document",
            width,
            height,
            &root.join("expanded.json"),
            &[
                "--execution-report",
                path.to_str().expect("report"),
                "--inputs",
                inputs.to_str().expect("inputs"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{width}x{height}: {stderr} {response}"
        );
        let report = report_json(&path);
        assert!(
            report["html"]
                .as_str()
                .is_some_and(|document| document.contains(r#"data-metrics="100/NaN""#)),
            "{width}x{height}: {}",
            report["html"]
        );
        assert_eq!(
            response["execution"]["verification"]["status"], "unverified",
            "{width}x{height}: {response}"
        );
        assert_eq!(
            response["execution"]["verification"]["reason"], "layout-read-unknown",
            "{width}x{height}: {response}"
        );
        let reads = report["measurementReads"]["reads"]
            .as_array()
            .expect("measurement reads");
        let client_height = reads
            .iter()
            .find(|read| read["api"] == "clientHeight")
            .expect("client height read");
        assert_eq!(client_height["status"], "known", "{client_height:?}");
        assert_eq!(client_height["answer"], 100, "{client_height:?}");
        let scroll_height = reads
            .iter()
            .find(|read| read["api"] == "scrollHeight")
            .expect("scroll height read");
        assert_eq!(scroll_height["status"], "unknown", "{scroll_height:?}");
        assert!(scroll_height["answer"].is_null(), "{scroll_height:?}");
        assert!(
            report["measurementReads"]["nonFiniteAnswers"]["count"].as_u64() >= Some(1),
            "{report}"
        );
    }
}
