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
    }
    let output = replay("", false);
    assert_eq!(output["measurementReads"]["pendingResizes"], 2);
}
