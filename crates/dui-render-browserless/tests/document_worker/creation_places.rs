//! The place in the page's own script that the report names for an element made by a script.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};
use std::fs;

/// The identifier, the line and the column of each element that `script` put into the body.
#[track_caller]
fn made(script: &str) -> Value {
    let site = tempfile::tempdir().expect("build");
    let job = BrowserlessExecutionJob {
        artifact_root: site.path().to_owned(),
        html: site.path().join("index.html"),
        state: json!({}),
        ..BrowserlessExecutionJob::default()
    };
    let page = "<!doctype html><body><script type=module src=app.js></script></body>";
    fs::write(&job.html, page).expect("document");
    fs::write(site.path().join("app.js"), script).expect("script");
    let report = BrowserlessRenderer::new()
        .execute_browserless(&job)
        .expect("execute document")
        .output;
    let body = super::body(&report["tree"]).expect("body");
    let children = body["children"].as_array().expect("children");
    children
        .iter()
        .filter(|node| node["attributes"]["id"].is_string())
        .map(|node| {
            let place = &node["provenance"]["generated"];
            let file = place["file"].as_str().unwrap_or_default();
            assert!(file.ends_with("app.js"), "{node}");
            json!([node["attributes"]["id"], place["line"], place["column"]])
        })
        .collect()
}

#[test]
fn an_element_has_the_place_of_the_call_that_made_it() {
    let places = made(
        "const add = (id, element) => { element.id = id; document.body.append(element); };
add('here', document.createElement('p'));
  add('copy', document.getElementById('here').cloneNode());
add('text', new Function('return document.createElement(\"p\")')());",
    );
    // A script made of a text is no file: the place that made it counts.
    assert_eq!(
        places,
        json!([["here", 2, 22], ["copy", 3, 47], ["text", 4, 13]])
    );
}

#[test]
fn a_page_with_its_own_text_for_a_stack_keeps_it() {
    let places = made(
        "let asked = 0;
Error.prepareStackTrace = (error, frames) => `${++asked} ${Array.isArray(frames)}`;
const element = document.createElement('p');
element.id = `${asked} then ${new Error('mine').stack}`;
document.body.append(element);",
    );
    assert_eq!(places, json!([["0 then 1 true", 3, 26]]));
}
