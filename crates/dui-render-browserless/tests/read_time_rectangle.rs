use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::json;
use std::fs;

#[test]
fn read_time_answer_is_specific_to_one_occurrence_and_matching_styles() {
    let dir = tempfile::tempdir().expect("fixture");
    let html = dir.path().join("index.html");
    let measurements = dir.path().join("measurements.json");
    let path = "/html[1]/body[1]/div[1]";
    let run = |css: &str, request: &serde_json::Value| {
        fs::write(
            &html,
            format!(
                r#"<!doctype html><style>{css}</style>
<body><div></div><script type="module">
const item = document.querySelector('div');
const first = item.getBoundingClientRect().width;
const second = item.getBoundingClientRect().width;
item.style.setProperty('--track', first + 'px');
document.body.dataset.values = [first, second].join(',');
</script></body>"#
            ),
        )
        .expect("html");
        let lookup = json!({"xpath":path, "settledXpath":path});
        fs::write(
            &measurements,
            json!({"round":1, "boxes":{}, "lookups":[lookup,lookup],"readTime":request})
                .to_string(),
        )
        .expect("feedback");
        BrowserlessRenderer::new()
            .execute_browserless(&BrowserlessExecutionJob {
                artifact_root: dir.path().to_owned(),
                html: html.clone(),
                width: 800,
                height: 600,
                measurement_feedback: Some(measurements.clone()),
                document_scripts: true,
                state: json!({"environment": {}}),
                ..BrowserlessExecutionJob::default()
            })
            .expect("worker")
            .output
    };
    let mut request = json!({"xpath":path,"index":1,"api":"getBoundingClientRect"});
    let css = "div{width:46px}";
    let first = run(css, &request);
    let digest = &first["readTimeSnapshot"]["digest"];
    assert!(digest.is_string());
    request["digest"] = digest.clone();
    request["box"] = json!({"x":0,"y":0,"width":46,"height":22});
    for (style, expected) in [(css, "46,NaN"), ("div{width:90px}", "NaN,NaN")] {
        let replay = run(style, &request);
        let document = replay["html"].as_str().expect("document");
        assert!(document.contains(expected), "{document}");
    }
}
