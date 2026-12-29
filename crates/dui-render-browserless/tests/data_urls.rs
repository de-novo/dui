//! A large inline image stays in the host while the worker looks for its declared answer.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::json;
use std::fs;

#[test]
fn a_large_data_url_is_not_copied_into_the_document_rules() {
    let root = tempfile::tempdir().expect("page");
    let html = root.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><body><script src="page.js"></script></body>"#,
    )
    .expect("document");
    // A one-pixel PNG followed by padding, which image readers ignore.
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJg";
    let padding = "AAAA".repeat(3_000_000);
    fs::write(
        root.path().join("page.js"),
        format!(
            r#"const image = new Image();
image.onload = () => {{ document.body.dataset.width = image.naturalWidth; }};
image.src = "data:image/png;base64,{png}{padding}";"#
        ),
    )
    .expect("script");
    let report = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.path().to_owned(),
            html,
            document_scripts: true,
            state: json!({}),
            memory_cap_bytes: 256 * 1024 * 1024,
            ..BrowserlessExecutionJob::default()
        })
        .expect("the page stays within the memory limit")
        .output;
    assert!(
        report["html"]
            .as_str()
            .expect("page")
            .contains(r#"data-width="1""#),
        "the image did not load"
    );
}
