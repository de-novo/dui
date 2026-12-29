use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

enum Measurements {
    Both,
    SecondOnly,
    Missing,
}

fn separate(change: &str) -> Value {
    replay_observers(change, Measurements::Both, false, None)
}

fn shared(change: &str) -> Value {
    replay_observers(change, Measurements::Both, true, None)
}

fn replay_observers(
    change: &str,
    measured: Measurements,
    shared: bool,
    feedback: Option<Value>,
) -> Value {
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
const record = entries => {{
  events.push(entries.map(e => e.contentRect.width).join('+'));
  if (entries[0].target === first) {{ {change} }}
}};
const observer = new ResizeObserver(record);
const initial = {shared} ? observer : new ResizeObserver(record);
observer.observe(second);
observer.disconnect();
initial.observe(first);
observer.observe(second);
queueMicrotask(() => {{ document.body.dataset.events = events.join(','); }});
</script></body>"#
        ),
    )
    .expect("html");
    let measurement_feedback = feedback.map(|data| {
        let path = dir.path().join("feedback.json");
        fs::write(&path, data.to_string()).expect("feedback");
        path
    });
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
        match measured {
            Measurements::Both => Some(json!({(first):size(72),(second):size(61)})),
            Measurements::SecondOnly => Some(json!({(second):size(61)})),
            Measurements::Missing => None,
        }
    };
    let result = BrowserlessRenderer::new()
        .execute_browserless_with_resize(
            &BrowserlessExecutionJob {
                artifact_root: dir.path().to_owned(),
                html,
                width: 800,
                height: 600,
                document_scripts: true,
                measurement_feedback,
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
fn diverging_second_registration_remeasures_the_whole_list() {
    let first = "/html[1]/body[1]/div[1]";
    let second = "/html[1]/body[1]/aside[1]";
    let prior = json!({
        "round": 1,
        "lookups": [
            {"xpath":first,"settledXpath":first,"registration":2},
            {"xpath":second,"settledXpath":second,"registration":99}
        ],
        "boxes": {(first): {"x":0,"y":0,"width":900,"height":20,
            "resize":{"contentWidth":900,"contentHeight":20,"paddingLeft":0,
            "paddingTop":0,"borderWidth":900,"borderHeight":20}}}
    });
    let output = replay_observers("", Measurements::Both, true, Some(prior));
    let html = output["html"].as_str().expect("document");
    assert!(html.contains("data-events=\"72+61\""), "{html}");
    for index in 0..2 {
        assert_eq!(
            output["measurementReads"]["reads"][index]["deliveryTime"],
            true
        );
    }
}

#[test]
fn an_unknown_entry_stays_pending_without_hiding_a_proven_sibling() {
    let output = replay_observers("", Measurements::SecondOnly, true, None);
    let html = output["html"].as_str().expect("document");
    assert!(html.contains("data-events=\"61\""), "{html}");
    let reads = &output["measurementReads"];
    assert_eq!(reads["pendingResizes"], 1);
    assert_eq!(reads["reads"][0]["status"], "unknown");
    assert_eq!(reads["reads"][1]["answer"]["width"], 61);
}

#[test]
fn shared_observer_gathers_in_order_before_callback_writes_or_cancellation() {
    for change in [
        "first.setAttribute('data-mode', 'x'); first.setAttribute('data-mode', 'x');",
        "second.style.width = '95px';",
        "second.replaceWith(second.cloneNode(true));",
        "observer.unobserve(second);",
        "observer.disconnect();",
    ] {
        let output = shared(change);
        let html = output["html"].as_str().expect("document");
        assert!(html.contains("data-events=\"72+61\""), "{change} {html}");
        let reads = &output["measurementReads"];
        assert_eq!(reads["count"], 2);
        assert_eq!(reads["pendingResizes"], 0);
        assert_eq!(reads["reads"][0]["answer"]["width"], 72);
        assert_eq!(reads["reads"][1]["answer"]["width"], 61);
    }
}

#[test]
fn callback_registration_is_a_new_ticket_and_never_joins_the_current_list() {
    let output = shared("observer.unobserve(second); observer.observe(second);");
    let html = output["html"].as_str().expect("document");
    assert!(html.contains("data-events=\"72+61\""), "{html}");
    let reads = &output["measurementReads"];
    assert_eq!(reads["count"], 3);
    assert_eq!(reads["pendingResizes"], 1);
    assert_eq!(reads["reads"][2]["pendingReason"], "delivery-invalidated");
}

#[test]
fn live_delivery_uses_one_snapshot_and_skips_cancelled_tickets() {
    let output = separate("");
    assert!(
        output["html"]
            .as_str()
            .expect("document")
            .contains("data-events=\"72,61\"")
    );
    assert_eq!(output["measurementReads"]["count"], 2);
    assert_eq!(output["measurementReads"]["pendingResizes"], 0);
    let output = separate("observer.unobserve(second);");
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
        let output = separate(change);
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
    let output = replay_observers("", Measurements::Missing, false, None);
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
const observer = new ResizeObserver(entries => {{ for (const entry of entries) notified = entry.contentRect.width; }});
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

#[test]
fn wide_document_preserves_paths_and_invalidates_the_next_delivery_after_mutation() {
    let dir = tempfile::tempdir().expect("fixture");
    let html = dir.path().join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><body><main></main><script type="module">
const host = document.querySelector('main');
host.innerHTML = '<i></i>text<!--skip--><b></b><i></i>'.repeat(4000);
const last = host.lastElementChild;
const sibling = last.previousElementSibling;
new ResizeObserver(entries => {
  document.body.dataset.measured = entries[0].contentRect.width;
  sibling.replaceWith(sibling.cloneNode(true));
}).observe(last);
new ResizeObserver(() => { document.body.dataset.stale = 'yes'; }).observe(sibling);
</script></body>"#,
    )
    .expect("fixture");
    let mut requests = 0;
    let mut measure = |doc: &Value| {
        requests += 1;
        let last = "/html[1]/body[1]/main[1]/i[8000]";
        let sibling = "/html[1]/body[1]/main[1]/b[4000]";
        assert_eq!(doc["targets"], json!([last, sibling]));
        let children = doc["tree"]["children"][1]["children"][0]["children"]
            .as_array()
            .expect("children");
        assert_eq!(children.len(), 16000);
        assert_eq!(children[15997]["value"], "text");
        assert_eq!(children[15998]["xpath"], sibling);
        assert_eq!(children[15999]["xpath"], last);
        let bytes = serde_json::to_vec(doc).expect("request").len();
        assert!(bytes > 1_048_576);

        let size = json!({"resize":{"contentWidth":72,"contentHeight":20,
            "paddingLeft":0,"paddingTop":0,"borderWidth":72,"borderHeight":20}});
        Some(json!({(last):size,(sibling):size}))
    };
    let output = BrowserlessRenderer::new()
        .execute_browserless_with_resize(
            &BrowserlessExecutionJob {
                artifact_root: dir.path().to_owned(),
                html,
                width: 800,
                height: 600,
                document_scripts: true,
                state: json!({"environment":{}}),
                ..BrowserlessExecutionJob::default()
            },
            Some(&mut measure),
        )
        .expect("worker")
        .output;
    assert_eq!(requests, 1);
    let html = output["html"].as_str().expect("document");
    let stats = &output["measurementReads"]["deliverySnapshot"];
    assert_eq!(stats["elements"], 12_005);
    assert!(stats["decodedBytes"].as_u64().expect("decoded") > 1_048_576);
    assert!((1..=1_048_576).contains(&stats["wireBytes"].as_u64().expect("frame")));
    assert!(html.contains("data-measured=\"72\""));
    assert!(!html.contains("data-stale"));
    assert_eq!(output["measurementReads"]["pendingResizes"], 1);
}

#[test]
fn over_budget_deliveries_report_the_limit_without_sending_a_frame() {
    for (setup, expected, count) in [
        (
            "for(let i=0;i<255;i++) observer.observe(document.body.appendChild(document.createElement('i')));",
            "delivery-registration-limit",
            257,
        ),
        (
            "document.body.insertAdjacentHTML('beforeend','<i></i>'.repeat(16384));",
            "delivery-element-limit",
            2,
        ),
        (
            "document.body.append('x'.repeat(524289));",
            "delivery-html-limit",
            2,
        ),
        (
            "document.body.append('界'.repeat(360000));",
            "delivery-byte-limit",
            2,
        ),
    ] {
        let dir = tempfile::tempdir().expect("fixture");
        let html = dir.path().join("index.html");
        fs::write(
            &html,
            format!(
                r#"<!doctype html><body><div></div><aside></aside><script type="module">
const observer = new ResizeObserver(() => {{ document.body.dataset.delivered = 'unexpected'; }});
observer.observe(document.querySelector('div'));
observer.observe(document.querySelector('aside'));
{setup}
</script></body>"#
            ),
        )
        .expect("html");
        let output = BrowserlessRenderer::new()
            .execute_browserless_with_resize(
                &BrowserlessExecutionJob {
                    artifact_root: dir.path().to_owned(),
                    html,
                    width: 800,
                    height: 600,
                    document_scripts: true,
                    state: json!({"environment":{}}),
                    ..BrowserlessExecutionJob::default()
                },
                Some(&mut |_| panic!("unexpected layout frame for {expected}")),
            )
            .expect("worker")
            .output;
        let reads = &output["measurementReads"];
        assert_eq!(reads["pendingResizes"], count, "{expected}");
        assert_eq!(reads["reads"].as_array().expect("reads").len(), count);
        for row in reads["reads"].as_array().expect("reads") {
            assert_eq!(row["pendingReason"], expected, "{row}");
            assert_eq!(row["status"], "unknown");
        }
        assert!(
            !output["html"]
                .as_str()
                .expect("html")
                .contains("data-delivered=")
        );
    }
}

#[test]
fn live_delivery_accepts_exact_source_limits_and_rejects_the_next_unit() {
    // Compute the remaining space from the worker's actual serialization.
    // The module source itself is ASCII, so each added U+754C costs 3 bytes.
    for (setup, reason, width, height) in [
        (
            "const n = 16384 - document.getElementsByTagName('*').length; document.body.insertAdjacentHTML('beforeend','<i></i>'.repeat(n + extra));",
            "delivery-element-limit",
            1440,
            920,
        ),
        (
            "document.body.append('x'.repeat(524288 - root.outerHTML.length + extra));",
            "delivery-html-limit",
            390,
            844,
        ),
        (
            r"const n=1048576 - root.outerHTML.length + extra; document.body.append('\u754c'.repeat(Math.floor(n/3))+'x'.repeat(n%3));",
            "delivery-byte-limit",
            1440,
            920,
        ),
    ] {
        for extra in 0..=1 {
            let dir = tempfile::tempdir().expect("fixture");
            let html = dir.path().join("index.html");
            fs::write(
                &html,
                format!(
                    r#"<!doctype html><body><div></div><script type="module">
const extra={extra}, root=document.documentElement;
const observer = new ResizeObserver(() => {{}});
observer.observe(document.querySelector('div'));
{setup}
</script></body>"#
                ),
            )
            .expect("document");
            let mut frames = 0;
            let output = BrowserlessRenderer::new()
                .execute_browserless_with_resize(
                    &BrowserlessExecutionJob {
                        artifact_root: dir.path().to_owned(),
                        html,
                        width,
                        height,
                        document_scripts: true,
                        state: json!({"environment":{}}),
                        ..BrowserlessExecutionJob::default()
                    },
                    Some(&mut |snapshot| {
                        assert!(snapshot["tree"].is_object());
                        frames += 1;
                        None
                    }),
                )
                .expect("live document")
                .output;
            let reads = &output["measurementReads"];
            assert_eq!(frames, 1 - extra, "{reason}: {reads}");
            assert_eq!(reads["pendingResizes"], 1);
            if extra == 1 {
                assert_eq!(reads["reads"][0]["pendingReason"], reason);
                assert_eq!(reads["reads"][0]["status"], "unknown");
                assert!(reads["deliverySnapshot"].is_null());
            } else {
                let snapshot = &reads["deliverySnapshot"];
                assert!(
                    snapshot["wireBytes"]
                        .as_u64()
                        .is_some_and(|size| size <= 1_048_576)
                );
                if reason == "delivery-element-limit" {
                    assert_eq!(snapshot["elements"], 16384);
                }
                if reason == "delivery-byte-limit" {
                    assert!(snapshot["decodedBytes"].as_u64().expect("expanded bytes") > 1_048_576);
                }
            }
        }
    }
}
