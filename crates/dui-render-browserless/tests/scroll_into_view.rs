use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::json;
use std::fs;

#[test]
fn scroll_into_view_uses_measured_bounds_and_withholds_unproven_completion() {
    let dir = tempfile::tempdir().expect("fixture");
    let html = dir.path().join("index.html");
    let measurements = dir.path().join("measurements.json");
    fs::write(
        &measurements,
        json!({"round":1,"boxes":{
            "/html[1]/body[1]/div[1]":{"x":0,"y":800,"width":100,"height":100},
            "/html[1]/body[1]/div[2]":{"x":0,"y":1300,"width":100,"height":100}
        }})
        .to_string(),
    )
    .expect("measurements");
    fs::write(&html, r#"<!doctype html><html><head><script type="module">
const target = document.querySelector('div');
let events = 0;
document.addEventListener('scroll', () => events++);
const positions = [];
for (const option of [false, {block: 'center'}, true, {block: 'nearest'}]) {
  const result = await target.scrollIntoView(option);
  if (!result.interrupted) positions.push(window.scrollY);
}
await document.querySelectorAll('div')[1].scrollIntoView();
positions.push(window.scrollY);
try { await target.scrollIntoView({inline:'invalid'}); } catch (e) { positions.push(e.name); }
const unexpected = () => document.body.setAttribute('data-unproven', 'done');
target.scrollIntoView({behavior:'smooth'}).then(unexpected);
document.querySelector('section span').scrollIntoView().then(unexpected);
document.body.setAttribute('data-result', positions.join(',') + ':' + events);
</script></head><body><div>Target</div><div>Last</div><section><span>Unknown</span></section></body></html>"#).expect("document");
    let output = BrowserlessRenderer::new()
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
        .expect("execution")
        .output;
    assert_eq!(output["completedWithoutFatalError"], true, "{output}");
    let html = output["html"].as_str().expect("html");
    assert!(
        html.contains(r#"data-result="300,550,800,800,800,TypeError:3""#),
        "{html}"
    );
    assert!(!html.contains(r#"data-unproven="done""#));
    assert_eq!(output["measurementReads"]["unresolvedScrolls"], 2);
    assert_eq!(output["measurementReads"]["nonFiniteAnswers"]["count"], 0);
}
