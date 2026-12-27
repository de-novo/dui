use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

pub(super) fn observe(app: &str) -> Value {
    let root = tempfile::tempdir().expect("built example");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><iframe></iframe><pre id="answer"></pre><script src="app.js"></script>"#,
    )
    .expect("document");
    fs::write(
        root.path().join("app.js"),
        format!(
            "document.getElementById('answer').textContent = JSON.stringify((() => {{ {app} }})());"
        ),
    )
    .expect("built script");
    let result = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            width: 390,
            height: 844,
            document_scripts: true,
            state: json!({"environment": {}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("execute test application")
        .output;
    assert_eq!(result["completedWithoutFatalError"], true, "{result}");
    assert_eq!(result["errors"], json!([]), "{result}");
    let text = result["html"]
        .as_str()
        .and_then(|s| s.split_once("<pre id=\"answer\">"))
        .and_then(|(_, rest)| rest.split_once("</pre>"))
        .expect("observed result")
        .0;
    serde_json::from_str(text).expect("observations are JSON")
}
