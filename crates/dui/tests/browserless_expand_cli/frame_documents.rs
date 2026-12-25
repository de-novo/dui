//! Pages of the app inside the frames of another page.

use crate::fixture::{base64_png, run_static_expand, write_static_heading_fixture_with_head};
use serde_json::Value;
use std::{fs, path::Path};

/// The page inside says how large its window is; the page around it shows `frames`.
fn fixture(root: &Path, frames: &str) {
    write_static_heading_fixture_with_head(
        root,
        r#"
const own = document.querySelector('h1');
if (own) own.textContent = `inside ${innerWidth} x ${innerHeight}`;
document.querySelector('#tab').setAttribute('aria-selected', 'true');
"#,
        r#"<script src="./site.js"></script>"#,
        r#"<h1>Example page</h1><img src="./dot.png" alt="dot">"#,
        "",
    );
    let project = root.join("static-project");
    let page = fs::read_to_string(project.join("index.html")).expect("page");
    let page = page.replace("</main>", &format!("{frames}</main>"));
    fs::write(project.join("index.html"), page).expect("page with frames");
    let model = dui_lang_html::extract(&project, Path::new("index.html")).expect("html model");
    fs::write(
        root.join("static-model/source-model.json"),
        serde_json::to_vec(&model).expect("model json"),
    )
    .expect("source model");
    // Written after the model: `dui map` puts the pictures it found beside the model, which this
    // fixture does not do.
    fs::write(project.join("dot.png"), base64_png()).expect("picture");
}

fn expanded(frames: &str) -> (tempfile::TempDir, Value, Value) {
    let root = tempfile::tempdir().expect("temporary directory");
    fixture(root.path(), frames);
    let out = root.path().join("out/expanded.json");
    let (summary, stderr) = run_static_expand(root.path(), &out, &["--execute"]);
    assert_eq!(
        summary["execution"]["status"], "executed",
        "{summary} {stderr}"
    );
    let model = serde_json::from_slice(&fs::read(&out).expect("output")).expect("model");
    (root, summary, model)
}

fn elements<'a>(node: &'a Value, tag: &str, found: &mut Vec<&'a Value>) {
    if node["tag"] == tag {
        found.push(node);
    }
    for child in node["children"].as_array().into_iter().flatten() {
        elements(child, tag, found);
    }
}

fn all<'a>(model: &'a Value, tag: &str) -> Vec<&'a Value> {
    let mut found = Vec::new();
    elements(&model["components"][0]["root"], tag, &mut found);
    found
}

fn codes(model: &Value) -> Vec<&str> {
    let diagnostics = model["diagnostics"].as_array().into_iter().flatten();
    diagnostics.filter_map(|one| one["code"].as_str()).collect()
}

#[test]
fn a_page_of_the_app_runs_inside_its_frame() {
    let (root, summary, model) = expanded(
        r#"<iframe src="./examples.html" style="box-sizing:border-box;width:210px;height:110px;border:5px solid"></iframe>"#,
    );
    let frames = all(&model, "iframe");
    let inside = &frames[0]["embeddedDocument"];
    let heading = serde_json::to_string(&all(inside, "h1")).expect("heading");
    assert!(heading.contains("inside 200 x 100"), "{heading}");
    let evidence = &summary["execution"]["evidence"]["frames"][0];
    assert_eq!(evidence["status"], "executed", "{summary}");
    assert_eq!(
        evidence["path"], "/examples.html",
        "the address the frame names"
    );
    let picture = all(inside, "img")[0]["props"]["assetSrc"]["value"]
        .as_str()
        .expect("the picture of the page inside is published");
    assert!(root.path().join("out").join(picture).is_file());
    let model: dui_core::source_model::SourceModel =
        serde_json::from_value(model).expect("typed model");
    assert_eq!(dui_core::source_model::validate(&model), Ok(()));
}

#[test]
fn frames_of_other_sites_and_unknown_pages_are_not_run() {
    let (_root, _, model) = expanded(
        r#"<iframe src="https://example.com/examples.html"></iframe><iframe src="./examples.html" sandbox></iframe><iframe src="./nowhere.html"></iframe><iframe src="./examples.html" style="display:none"></iframe>"#,
    );
    let frames = all(&model, "iframe");
    assert_eq!(frames.len(), 4);
    assert!(
        frames
            .iter()
            .all(|frame| frame.get("embeddedDocument").is_none())
    );
    let missing = codes(&model);
    let missing = missing
        .iter()
        .filter(|code| **code == "frame-document-not-opened");
    assert_eq!(missing.count(), 1, "only the unknown page of the app");
}

#[test]
fn a_page_that_shows_itself_ends() {
    let (_root, _, model) =
        expanded(r#"<iframe src="./index.html" style="width:200px;height:100px"></iframe>"#);
    let first = &all(&model, "iframe")[0]["embeddedDocument"];
    let second = all(first, "iframe")[0];
    assert!(second.get("embeddedDocument").is_none());
    assert_eq!(
        codes(first)
            .iter()
            .filter(|code| **code == "frame-document-not-opened")
            .count(),
        1
    );
}
