use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

fn replay(before: &str, after: &str) -> Value {
    replay_with_paths(before, after, true)
}

fn replay_with_paths(before: &str, after: &str, displaced: bool) -> Value {
    let dir = tempfile::tempdir().expect("fixture");
    let html = dir.path().join("index.html");
    let measurements = dir.path().join("feedback.json");
    fs::write(
        &html,
        format!(
            r#"<!doctype html><style>div {{ display:block }}</style>
<body><main><div></div><aside></aside></main><script type="module">
const parentNode = document.querySelector('main');
let item = parentNode.firstChild;
const other = parentNode.lastChild;
const width = el => el.getBoundingClientRect().width;
const first = width(item);
{before}
const second = width(item);
{after}
new ResizeObserver(entries => {{
  document.body.dataset.delivery = entries[0].contentRect.width;
}}).observe(other);
queueMicrotask(() => {{
  document.body.dataset.values = [first, second].join(',');
  if ({displaced}) document.body.prepend(document.createElement('main'));
}});
</script></body>"#
        ),
    )
    .expect("html");
    let item = "/html[1]/body[1]/main[1]/div[1]";
    let other = "/html[1]/body[1]/main[1]/aside[1]";
    let moved = |s: &str| s.replace("main[1]", "main[2]");
    let rect = |width: u32| {
        json!({"x":0,"y":0,"width":width,"height":20,
        "resize":{"contentWidth":width,"contentHeight":20,"paddingLeft":0,"paddingTop":0,
                  "borderWidth":width,"borderHeight":20}})
    };
    // For displaced targets a different settled sibling occupies both original paths.
    let settled = |s: &str| if displaced { moved(s) } else { s.to_owned() };
    fs::write(
        &measurements,
        json!({
            "round": 1,
            "lookups":[{"xpath":item,"settledXpath":settled(item)},
                       {"xpath":other,"settledXpath":settled(other)}],
            "boxes":{(item):rect(if displaced { 300 } else { 72 }),(other):rect(if displaced { 400 } else { 61 }),(moved(item)):rect(72),(moved(other)):rect(61)}
        })
        .to_string(),
    )
    .expect("feedback");
    BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: dir.path().to_owned(),
            html,
            width: 800,
            height: 600,
            measurement_feedback: Some(measurements),
            document_scripts: true,
            state: json!({"environment": {}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("worker")
        .output
}

#[test]
fn an_extra_rectangle_preserves_the_following_observer_and_output_order() {
    let report = replay("", "");
    let html = report["html"].as_str().expect("html");
    assert!(html.contains("data-values=\"72,72\""), "{html}");
    assert!(html.contains("data-delivery=\"61\""), "{html}");
    let measurements = &report["measurementReads"];
    assert_eq!(measurements["reads"][1]["repeatOf"], 1);
    assert_eq!(measurements["reads"][2]["api"], "ResizeObserver");
    assert_eq!(measurements["pendingResizes"], 0);
    let lookups = measurements["lookups"].as_array().expect("lookups");
    assert_eq!(lookups.len(), 3);
    assert_eq!(lookups[0], lookups[1]);
    assert_eq!(
        lookups[2]["settledXpath"],
        "/html[1]/body[1]/main[2]/aside[1]"
    );
}

#[test]
fn removal_proves_zero_without_authorizing_a_displaced_observer() {
    let report = replay("item.remove();", "");
    let html = report["html"].as_str().expect("html");
    assert!(html.contains("data-values=\"72,0\""), "{html}");
    assert!(!html.contains("data-delivery"), "{html}");
    let reads = &report["measurementReads"];
    assert_eq!(reads["pendingResizes"], 1);
    assert_eq!(reads["lookups"][1]["disconnected"], true);
    assert!(reads["reads"][1].get("repeatOf").is_none());
}

#[test]
fn a_changed_document_or_identity_cannot_reuse_a_displaced_box() {
    for before in [
        "const copy = item.cloneNode(true); item.replaceWith(copy); item = copy;",
        "item.style.width = '128px';",
        "other.before(document.createElement('span'));",
        "document.styleSheets[0].insertRule('div {width: 130px}', 0);",
    ] {
        let report = replay(before, "");
        let html = report["html"].as_str().expect("html");
        assert!(html.contains("data-values=\"72,NaN\""), "{before} {html}");
        assert!(!html.contains("data-delivery"), "{before} {html}");
        assert_eq!(report["measurementReads"]["pendingResizes"], 1);
        assert!(
            report["measurementReads"]["reads"][1]
                .get("repeatOf")
                .is_none()
        );
    }
}

#[test]
fn mutation_after_a_repeat_prevents_resuming_with_another_nodes_box() {
    let report = replay("", "other.style.width = '150px';");
    let html = report["html"].as_str().expect("html");
    assert!(html.contains("data-values=\"72,72\""), "{html}");
    assert!(!html.contains("data-delivery"), "{html}");
    assert_eq!(report["measurementReads"]["pendingResizes"], 1);
}

#[test]
fn an_invalid_repeat_at_a_stationary_path_cannot_fall_back_to_stale_geometry() {
    let report = replay_with_paths("item.style.width = '99px';", "", false);
    let html = report["html"].as_str().expect("html");
    assert!(html.contains("data-values=\"72,NaN\""), "{html}");
    let report = replay_with_paths("", "other.style.width = '99px';", false);
    assert_eq!(report["measurementReads"]["pendingResizes"], 1);
}
