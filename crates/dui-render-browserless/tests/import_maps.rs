//! Import maps in the built document use the worker's own JSON and URL objects.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::json;
use std::fs;

#[test]
fn malformed_scripts_are_atomic_and_nested_imports_use_the_referrer() {
    let root = tempfile::tempdir().expect("built modules");
    let html = root.path().join("index.html");
    fs::write(&html, r#"<!doctype html><body>
<script type="importmap">{</script>
<script type="importmap">[]</script>
<script type="importmap">{"imports":[]}</script>
<script type="importmap">{"scopes":1}</script>
<script type="importmap">{"imports":{"a":"/wrong.js"},"scopes":{"/a/":null}}</script>
<script type="importmap">{"imports":{"a":"/a.js","pkg/":"/lib/"}}</script>
<script type="importmap">{"imports":{"a":"/late.js"},"scopes":{"/lib/":{"a":"/scoped.js"}}}</script>
<script type="module">import x from "a"; import y from "pkg/n.js"; document.body.textContent=x+y</script>"#).expect("document");
    fs::create_dir(root.path().join("lib")).expect("module directory");
    for (file, source) in [
        ("a.js", r#"export default "resolved""#),
        ("lib/n.js", r#"export {default} from "a""#),
        ("scoped.js", r#"export default "scoped""#),
    ] {
        fs::write(root.path().join(file), source).expect("module");
    }
    let report = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            base_url: "https://dui.local/".into(),
            document_scripts: true,
            state: json!({}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("document execution")
        .output;
    let errors = report["errors"].as_array().expect("script errors");
    assert_eq!(errors.len(), 5, "{report}");
    assert_eq!(errors[0]["name"], "SyntaxError");
    for (error, name) in errors[1..].iter().zip([
        "the top level",
        "\"imports\"",
        "\"scopes\"",
        "\"scopes//a/\"",
    ]) {
        assert_eq!(error["name"], "TypeError");
        assert_eq!(
            error["message"],
            format!("Import map: {name} must be an object")
        );
    }
    assert!(
        report["html"]
            .as_str()
            .expect("page")
            .contains("<body>resolvedscoped</body>"),
        "{report}"
    );
}

#[test]
fn an_entry_without_a_usable_address_blocks_its_specifier() {
    let root = tempfile::tempdir().expect("built modules");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><body>
<script type="importmap">{"imports":{"none":null,"bare":"other"}}</script>
<script type="module">
for (const load of [() => import("none"), () => import("bare")])
  await load().catch((error) => document.body.append(`[${error.name}: ${error.message}]`));
</script>"#,
    )
    .expect("document");
    let report = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            base_url: "https://dui.local/".into(),
            document_scripts: true,
            state: json!({}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("document execution")
        .output;
    let page = report["html"].as_str().expect("page");
    for name in ["none", "bare"] {
        assert!(
            page.contains(&format!(
                r#"[TypeError: The import map blocks the specifier "{name}"]"#
            )),
            "{report}"
        );
    }
}
