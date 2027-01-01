//! What one execution of a document or a server entry reports, from the bundled workers.
mod address_reads;
mod attribute_order;
#[cfg(unix)]
mod caller;
mod creation_places;
mod interface_names;
mod page_errors;
mod seeded_keys;
mod sign_in;
mod style_blocks;
mod window_facts;

use dui_ports::{BrowserlessExecutionJob, BrowserlessServerRenderJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::{fs, time::Duration};

/// The report of a document with its own scripts.
#[track_caller]
fn run(html: &str, state: Value) -> Value {
    run_measured(html, state, None)
}

/// The same with the `boxes` that an earlier round measured, by element path.
#[track_caller]
fn run_measured(html: &str, state: Value, boxes: Option<&Value>) -> Value {
    let site = tempfile::tempdir().expect("build");
    let job = BrowserlessExecutionJob {
        artifact_root: site.path().to_owned(),
        html: site.path().join("index.html"),
        document_scripts: true,
        state,
        measurement_feedback: boxes.map(|boxes| {
            let file = site.path().join("measurements.json");
            fs::write(&file, json!({"round": 1, "boxes": boxes}).to_string()).expect("boxes");
            file
        }),
        ..BrowserlessExecutionJob::default()
    };
    fs::write(&job.html, html).expect("document");
    BrowserlessRenderer::new()
        .execute_browserless(&job)
        .expect("execute document")
        .output
}

/// What `script` returns inside a document. It may await.
#[track_caller]
fn evaluate(script: &str, state: Value, boxes: Option<&Value>) -> Value {
    let page = format!(
        "<!doctype html><html><body><script>
    (async () => {{ {script} }})().then(
      (value) => document.body.setAttribute('data-result', JSON.stringify({{ value }})),
      (error) => document.body.setAttribute('data-result', JSON.stringify({{ error: String(error) }})),
    );
  </script></body></html>"
    );
    let report = run_measured(&page, state, boxes);
    let body = body(&report["tree"]).expect("body of the page");
    let text = body["attributes"]["data-result"].as_str();
    let mut result: Value =
        serde_json::from_str(text.unwrap_or_else(|| panic!("no result: {report}"))).expect("JSON");
    assert_eq!(result.get("error"), None, "{result}");
    result["value"].take()
}

fn body(node: &Value) -> Option<&Value> {
    if node["tag"] == "body" {
        return Some(node);
    }
    node["children"].as_array()?.iter().find_map(body)
}

/// The report of one request to a CommonJS server entry that exports `handler(request, response)`.
#[track_caller]
fn render_on_server(entry: &str) -> Value {
    let build = tempfile::tempdir().expect("build");
    let root = build.path().canonicalize().expect("root");
    let server_entry = root.join("entry.cjs");
    fs::write(&server_entry, entry).expect("server entry");
    BrowserlessRenderer::new()
        .render_browserless_server(&BrowserlessServerRenderJob {
            build_output_root: root,
            server_entry,
            request_url: "/".into(),
            state: json!({
                "serverRoute": "/",
                "serverContract": {"export": "handler", "construct": "direct", "invoke": "node"},
                "serverRouteMatcher": {
                    "page": "/", "regex": "^/$", "namedRegex": "^/$", "routeKeys": {},
                },
            }),
            timeout: Duration::from_secs(30),
            memory_cap_bytes: 512 * 1024 * 1024,
            output_size_cap_bytes: 64 * 1024 * 1024,
            cancellation: None,
        })
        .expect("render entry")
        .output
}

fn html(report: &Value) -> &str {
    report["html"].as_str().expect("HTML")
}

/// The JSON that the page left in the attribute `name`.
fn attribute(report: &Value, name: &str) -> Option<Value> {
    let (_, rest) = html(report).split_once(&format!("{name}=\""))?;
    let text = rest.split('"').next()?.replace("&quot;", "\"");
    Some(serde_json::from_str(&text).expect("JSON of the page"))
}
