//! Image observations from the bundled document worker, including page-visible effects.
mod formats;
mod missing_files;
mod selection;
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use formats::png;
use serde_json::{Value, json};
use std::{fs, time::Duration};

#[track_caller]
fn run(html: &str, files: &[(&str, Vec<u8>)], mut job: BrowserlessExecutionJob) -> Value {
    let site = tempfile::tempdir().expect("build");
    job.artifact_root = site.path().to_owned();
    job.html = site.path().join("index.html");
    fs::write(&job.html, html).expect("document");
    for (name, bytes) in files {
        fs::write(site.path().join(name), bytes).expect("image fixture");
    }
    let mut renderer = BrowserlessRenderer::new();
    let report = if job.document_scripts {
        renderer.execute_browserless(&job)
    } else {
        renderer.execute_with_inputs(&job, Some(1_700_000_000_000), Some(7))
    }
    .expect("execute image fixture")
    .output;
    assert_eq!(
        report["completedWithoutFatalError"], true,
        "{}",
        report["errors"]
    );
    assert_eq!(report["settled"], true, "{}", report["settle"]);
    report
}

fn module(body: &str, script: &str, files: &[(&str, Vec<u8>)], width: u32, state: Value) -> Value {
    run(
        &format!(
            r#"<!doctype html><html><head><meta charset="utf-8"></head><body>{body}<script type="module">{script}</script></body></html>"#
        ),
        files,
        BrowserlessExecutionJob {
            base_url: "https://generated.example/".into(),
            width,
            height: 768,
            state,
            wall_backstop: Some(Duration::from_secs(30)),
            ..Default::default()
        },
    )
}

fn load(script: &str, files: &[(&str, Vec<u8>)]) -> Value {
    module("", script, files, 1024, json!({}))
}

fn html(report: &Value) -> &str {
    report["html"].as_str().expect("document HTML")
}

fn images(report: &Value) -> &[Value] {
    report["images"].as_array().expect("image observations")
}

#[track_caller]
fn only_image(report: &Value) -> &Value {
    let [image] = images(report) else {
        panic!("expected one image: {}", report["images"])
    };
    image
}

#[track_caller]
fn loaded(image: &Value, width: u32, height: u32) {
    assert_eq!(image["status"], "loaded", "{image}");
    assert_eq!(image["naturalWidth"], width, "{image}");
    assert_eq!(image["naturalHeight"], height, "{image}");
}

fn requests<'a>(report: &'a Value, kind: &str) -> impl Iterator<Item = &'a Value> {
    report["network"][kind]
        .as_array()
        .expect("request ledger")
        .iter()
}

fn pictures<'a>(report: &'a Value, kind: &str) -> impl Iterator<Item = &'a Value> {
    requests(report, kind).filter(|entry| entry["type"] == "img")
}

fn ledger(report: &Value) -> impl Iterator<Item = &Value> {
    ["answered", "pending", "failed"]
        .into_iter()
        .flat_map(|kind| requests(report, kind))
}

#[track_caller]
fn never_requested(report: &Value, name: &str) {
    assert!(
        !ledger(report).any(|entry| entry["url"].as_str().expect("URL").contains(name)),
        "{}",
        report["network"]
    );
}

#[test]
fn detached_load_inserts_a_visible_image_once() {
    let script = r#"
    let detachedLoads = 0;
    const detached = new Image();
    detached.onload = () => {
      detachedLoads += 1;
      if (detached.naturalWidth === 2 && detached.naturalHeight === 3) {
        const visible = document.createElement('img');
        visible.src = '/red.png';
        visible.width = detached.naturalWidth;
        visible.height = detached.naturalHeight;
        document.body.appendChild(visible);
      }
    };
    detached.src = '/red.png';
    setTimeout(() => document.body.setAttribute('data-detached-loads', String(detachedLoads)), 10);
  "#;
    let report = load(script, &[("red.png", png(2, 3))]);
    let all = images(&report);
    assert_eq!(all.len(), 2);
    assert_eq!(all.iter().filter(|i| i["connected"] == true).count(), 1);
    loaded(
        all.iter()
            .find(|i| i["connected"] == false)
            .expect("detached"),
        2,
        3,
    );
    let tag = html(&report)
        .split_once("<img")
        .expect("visible image")
        .1
        .split('>')
        .next()
        .expect("attributes");
    let (_, after_width) = tag.split_once(r#"width="2""#).expect("width");
    assert!(after_width.contains(r#"height="3""#));
    assert!(html(&report).contains(r#"data-detached-loads="1""#));
    assert_eq!(
        pictures(&report, "answered")
            .filter(|e| e["url"].as_str().expect("url").ends_with("/red.png"))
            .count(),
        1
    );
}

#[test]
fn detached_src_attribute_starts_loading() {
    let script = r#"
    let loads = 0;
    const image = document.createElement('img');
    image.addEventListener('load', () => { loads += 1; });
    image.setAttribute('src', '/red.png');
    setTimeout(() => document.body.setAttribute('data-attribute-loads', String(loads)), 10);
  "#;
    let report = load(script, &[("red.png", png(6, 7))]);
    let image = only_image(&report);
    assert_eq!(image["connected"], false);
    loaded(image, 6, 7);
    assert!(html(&report).contains(r#"data-attribute-loads="1""#));
}

#[test]
fn delayed_detached_write_restarts_quiet_period() {
    let script = r#"
    const image = new Image();
    setTimeout(() => { image.src = '/red.png'; }, 10);
  "#;
    let report = load(script, &[("red.png", png(2, 2))]);
    loaded(only_image(&report), 2, 2);
    assert_eq!(report["settle"]["virtualTime"], 510);
    assert_eq!(report["settle"]["quietMs"], 500);
}

#[test]
fn decode_resolves_after_detached_load() {
    let script = r#"
    const image = new Image();
    image.src = '/red.png';
    image.decode().then(
      () => document.body.setAttribute('data-decode', 'resolved'),
      (error) => document.body.setAttribute('data-decode', 'rejected:' + error.name),
    );
  "#;
    let report = load(script, &[("red.png", png(8, 9))]);
    loaded(only_image(&report), 8, 9);
    assert!(html(&report).contains(r#"data-decode="resolved""#));
}

#[test]
fn decode_rejects_without_a_source() {
    let script = r#"
    const image = new Image();
    image.decode().then(
      () => document.body.setAttribute('data-decode-unavailable', 'resolved'),
      (error) => document.body.setAttribute('data-decode-unavailable', error.name),
    );
  "#;
    let report = load(script, &[]);
    assert!(html(&report).contains(r#"data-decode-unavailable="EncodingError""#));
}

#[test]
fn missing_remote_response_stays_pending() {
    let script = r#"
    const image = new Image();
    image.src = 'https://media.example/missing.png';
  "#;
    let report = load(script, &[]);
    let image = only_image(&report);
    assert_eq!(image["connected"], false);
    assert_eq!(image["status"], "pending");
    assert_eq!(image["complete"], false);
    let pending: Vec<_> = pictures(&report, "pending")
        .filter(|e| e["url"] == "https://media.example/missing.png")
        .collect();
    assert_eq!(pending.len(), 1);
    for record in [image, pending[0]] {
        assert!(
            record["reason"]
                .as_str()
                .expect("reason")
                .contains("no recorded remote response")
        );
    }
}

#[test]
fn only_last_synchronous_source_is_requested() {
    let script = r#"
    const image = new Image();
    image.src = '/never-requested.png';
    image.src = '/red.png';
  "#;
    let report = load(script, &[("red.png", png(3, 2))]);
    let image = only_image(&report);
    loaded(image, 3, 2);
    assert_eq!(image["currentSrc"], "https://generated.example/red.png");
    never_requested(&report, "never-requested.png");
}

#[test]
fn declared_failure_fires_error_and_rejects_decode() {
    let script = r#"
    let errors = 0;
    const image = new Image();
    image.addEventListener('error', () => { errors += 1; });
    image.src = '/broken.png';
    image.decode().then(
      () => document.body.setAttribute('data-decode-error', 'resolved'),
      (error) => document.body.setAttribute('data-decode-error', error.name),
    );
    setTimeout(() => document.body.setAttribute('data-image-errors', String(errors)), 10);
  "#;
    let report = module(
        "",
        script,
        &[],
        1024,
        json!({"environment":{"resources":{"/broken.png":"failed"}}}),
    );
    let image = only_image(&report);
    assert_eq!(image["status"], "failed");
    assert_eq!(image["reason"], "declared-failure");
    assert_eq!(image["complete"], true);
    assert!(html(&report).contains(r#"data-image-errors="1""#));
    assert!(html(&report).contains(r#"data-decode-error="EncodingError""#));
    assert_eq!(
        pictures(&report, "failed")
            .filter(|e| e["url"] == "/broken.png")
            .count(),
        1
    );
}

#[test]
fn replacing_pending_request_rejects_first_decode() {
    let script = r#"
    const image = new Image();
    image.src = 'https://media.example/missing.png';
    image.decode().then(
      () => document.body.setAttribute('data-first-decode', 'resolved'),
      (error) => document.body.setAttribute('data-first-decode', error.name),
    );
    setTimeout(() => {
      image.src = '/second.png';
      image.decode().then(
        () => document.body.setAttribute('data-second-decode', 'resolved'),
        (error) => document.body.setAttribute('data-second-decode', 'rejected:' + error.name),
      );
    }, 10);
  "#;
    let report = load(script, &[("second.png", png(7, 6))]);
    assert!(html(&report).contains(r#"data-first-decode="EncodingError""#));
    assert!(html(&report).contains(r#"data-second-decode="resolved""#));
    loaded(only_image(&report), 7, 6);
}
