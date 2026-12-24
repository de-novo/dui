//! A page whose script never ends and one that keeps every allocation are stopped by the work
//! budget and the memory cap; each fails with the reason of its limit, and the renderer runs the
//! next page normally. With `DUI_JS_ENGINE=v8` (and the `v8` feature) the same cases run in V8.

use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::{BrowserlessRenderer, budget::resource_limit_of};
use serde_json::json;
use std::{path::PathBuf, time::Duration};

fn run(page: &str) -> Result<serde_json::Value, String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/runaway");
    BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: root.clone(),
            html: root.join(page),
            width: 800,
            height: 600,
            state: json!({ "environment": {} }),
            timeout: Duration::from_secs(4),
            memory_cap_bytes: 160 * 1024 * 1024,
            ..BrowserlessExecutionJob::default()
        })
        .map(|output| output.output)
        .map_err(|error| error.to_string())
}

fn assert_calm() {
    let output = run("index.html").expect("the calm page executes");
    assert_eq!(output["completedWithoutFatalError"], true, "{output}");
    let html = output["html"].as_str().unwrap_or_default();
    assert!(html.contains("Its script ran."), "{html}");
}

#[test]
fn a_script_that_never_ends_is_stopped_by_the_work_budget() {
    let reason = run("loop.html").expect_err("an endless loop cannot finish");
    assert_eq!(resource_limit_of(&reason), Some("cpu-time"), "{reason}");
    assert_calm();
}

#[test]
fn a_script_that_keeps_all_its_memory_is_stopped_by_the_memory_cap() {
    let reason = run("memory.html").expect_err("endless allocation cannot finish");
    let heap_limit =
        reason.starts_with("execution-crashed") && reason.contains("JavaScript heap out of memory");
    assert!(
        heap_limit || resource_limit_of(&reason) == Some("memory"),
        "{reason}"
    );
    assert_calm();
}
