use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

fn replay(change: &str, measured: bool) -> Value {
    let dir = tempfile::tempdir().expect("fixture");
    let html = dir.path().join("index.html");
    fs::write(
        &html,
        format!(
            r#"<!doctype html><style>aside {{width:61px}}</style>
<body><div></div><aside></aside><script type="module">
const first = document.querySelector('div');
const second = document.querySelector('aside');
const events = [];
const observer = new ResizeObserver(entries => {{
  events.push(entries[0].contentRect.width);
  if (entries[0].target === first) {{ {change} }}
}});
observer.observe(second);
observer.disconnect();
observer.observe(first);
observer.observe(second);
queueMicrotask(() => {{ document.body.dataset.events = events.join(','); }});
</script></body>"#
        ),
    )
    .expect("html");
    let mut requests = 0;
    let mut measure = |doc: &Value| {
        requests += 1;
        let first = "/html[1]/body[1]/div[1]";
        let second = "/html[1]/body[1]/aside[1]";
        assert_eq!(doc["targets"], json!([first, second]));
        let size = |w: u32| {
            json!({"resize":{"contentWidth":w,"contentHeight":20,
            "paddingLeft":0,"paddingTop":0,"borderWidth":w,"borderHeight":20}})
        };
        measured.then(|| json!({(first):size(72),(second):size(61)}))
    };
    let result = BrowserlessRenderer::new()
        .execute_browserless_with_resize(
            &BrowserlessExecutionJob {
                artifact_root: dir.path().to_owned(),
                html,
                width: 800,
                height: 600,
                document_scripts: true,
                state: json!({"environment": {}}),
                ..BrowserlessExecutionJob::default()
            },
            Some(&mut measure),
        )
        .expect("worker")
        .output;
    assert_eq!(requests, 1);
    result
}

#[test]
fn live_delivery_uses_one_snapshot_and_skips_cancelled_tickets() {
    let output = replay("", true);
    assert!(
        output["html"]
            .as_str()
            .expect("document")
            .contains("data-events=\"72,61\"")
    );
    assert_eq!(output["measurementReads"]["count"], 2);
    assert_eq!(output["measurementReads"]["pendingResizes"], 0);
    let output = replay("observer.unobserve(second);", true);
    assert_eq!(output["measurementReads"]["count"], 1);
    assert_eq!(output["measurementReads"]["pendingResizes"], 0);
}

#[test]
fn later_targets_stay_pending_when_the_document_or_registration_changes() {
    for change in [
        "first.style.width = '90px';",
        "document.styleSheets[0].insertRule('aside { width: 95px }', 0);",
        "second.replaceWith(second.cloneNode(true));",
        "second.remove();",
        "observer.unobserve(second); observer.observe(second);",
    ] {
        let output = replay(change, true);
        let html = output["html"].as_str().expect("document");
        assert!(html.contains("data-events=\"72\""), "{change} {html}");
        assert_eq!(output["measurementReads"]["pendingResizes"], 1, "{change}");
        if change.starts_with("first.style") || change.starts_with("observer.unobserve") {
            assert_eq!(
                output["measurementReads"]["reads"][1]["pendingReason"],
                "delivery-invalidated"
            );
        }
    }
    let output = replay("", false);
    assert!(
        output["measurementReads"]["reads"][1]
            .get("pendingReason")
            .is_none()
    );
    assert_eq!(output["measurementReads"]["pendingResizes"], 2);
}

fn delivery_boundary(before: &str, after: &str, plan_sibling: bool) -> Value {
    let dir = tempfile::tempdir().expect("fixture");
    let html = dir.path().join("index.html");
    let measurements = dir.path().join("feedback.json");
    let path = "/html[1]/body[1]/div[1]";
    let sibling = "/html[1]/body[1]/aside[1]";
    let planned = if plan_sibling { sibling } else { path };
    fs::write(
        &html,
        format!(
            r#"<!doctype html><style>div {{ width:72px;height:20px }}</style>
<body><div></div><aside></aside><script type="module">
let item = document.querySelector('div');
let notified = 0;
const observer = new ResizeObserver(entries => {{ notified = entries[0].contentRect.width; }});
observer.observe(item);
const read = () => item.getBoundingClientRect().width;
for (let i = 0; i < 6; ++i) {{
  item.dataset.step = String(i);
  read();
}}
item.dataset.step = 'final';
const last = read();
{before}
queueMicrotask(() => {{
  {after}
  const next = read();
  document.body.dataset.result = [last, notified, next].join(',');
}});
</script></body>"#
        ),
    )
    .expect("html");
    fs::write(
        &measurements,
        json!({ "round":2, "rectanglePaths":[path],
            "lookups":[{"registration":1,"deliveryTime":true,"xpath":path,"settledXpath":null},
                       {"registration":2,"deliveryTime":true,"xpath":planned,"settledXpath":null}]
        })
        .to_string(),
    )
    .expect("feedback");
    let mut requests = 0;
    let mut measure = |doc: &Value| {
        requests += 1;
        if requests <= 6 {
            assert_eq!(doc["rectangle"], true);
        } else {
            assert_eq!(
                doc["targets"],
                if plan_sibling {
                    json!([path, sibling])
                } else {
                    json!([path])
                }
            );
        }
        let rect = |w: u32| {
            json!({"x":0,"y":0,"width":w,"height":20,
            "resize":{"contentWidth":w,"contentHeight":20,"paddingLeft":0,"paddingTop":0,"borderWidth":w,"borderHeight":20}})
        };
        Some(json!({(path):rect(72),(sibling):rect(61)}))
    };
    let result = BrowserlessRenderer::new()
        .execute_browserless_with_resize(
            &BrowserlessExecutionJob {
                artifact_root: dir.path().to_owned(),
                html,
                width: 800,
                height: 600,
                measurement_feedback: Some(measurements),
                document_scripts: true,
                state: json!({"environment":{}}),
                ..BrowserlessExecutionJob::default()
            },
            Some(&mut measure),
        )
        .expect("worker")
        .output;
    assert_eq!(requests, 7, "{before} {after}");
    result
}

#[test]
fn queued_layout_can_prove_rectangles_on_both_sides_of_delivery() {
    let result = delivery_boundary("item.dataset.step = 'final';", "", false);
    let html = result["html"].as_str().expect("document");
    assert!(html.contains("data-result=\"72,72,72\""), "{html}");
    let reads = &result["measurementReads"]["reads"];
    assert_eq!(reads[6]["readTime"], true);
    assert_eq!(reads[7]["deliveryTime"], true);
    assert_eq!(reads[8]["readTime"], true);
}

#[test]
fn delivery_layout_does_not_transfer_to_changed_documents_or_replacements() {
    for change in [
        "item.style.width = '120px';",
        "document.styleSheets[0].insertRule('body { padding: 1px }', 0);",
        "history.pushState(null, '', '/other');",
        "const clone = item.cloneNode(true); item.replaceWith(clone); item = clone;",
    ] {
        let result = delivery_boundary("", change, false);
        let html = result["html"].as_str().expect("document");
        assert!(
            html.contains("data-result=\"72,72,NaN\""),
            "{change} {html}"
        );
    }
    for change in [
        "item.style.width = '120px';",
        "observer.unobserve(item); observer.observe(item);",
    ] {
        let result = delivery_boundary(change, "", false);
        assert_eq!(result["measurementReads"]["pendingResizes"], 1, "{change}");
    }
}

#[test]
fn later_registration_needs_the_original_element_at_the_planned_path() {
    let result = delivery_boundary(
        "observer.observe(document.querySelector('aside'));",
        "",
        true,
    );
    let html = result["html"].as_str().expect("html");
    assert!(html.contains("data-result=\"72,61,72\""), "{html}");
    let replaced = delivery_boundary(
        "const old = document.querySelector('aside'); const fresh = old.cloneNode(true); old.replaceWith(fresh); observer.observe(fresh);",
        "",
        true,
    );
    // Replacing the sibling invalidates the serialized document for both
    // notifications. Neither callback may use the earlier layout.
    let reads = &replaced["measurementReads"];
    assert_eq!(reads["pendingResizes"], 2);
    for index in [7, 8] {
        assert_eq!(reads["reads"][index]["api"], "ResizeObserver");
        assert_eq!(reads["reads"][index]["status"], "unknown");
    }
}
