//! `scrollHeight` of a list whose rows are paragraphs of text.

use crate::document_fixture::{run_document_app_expand_size, write_document_app_fixture};
use crate::expanded::report_json;
use crate::fixture::write_document_inputs_with_overlay_scrollbars;
use std::fs;

const FONT: &[u8] = include_bytes!(
    "../../../../adapters/render-gpui/fixtures/page-fonts/fonts/DuiTestSans-Regular.ttf"
);

const HTML: &str = r#"<!doctype html><html><head><title>Messages</title><link rel="stylesheet" href="/assets/index.css"></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;

const CSS: &str = "@font-face{font-family:Probe;src:url(/assets/probe.ttf) format('truetype')}\
body{margin:0}\
.list{width:200px;height:60px;overflow:auto;font:14px/20px Probe}\
.list p{margin:0;padding:8px}\
.low p{padding:0;line-height:8px}\
.fixed p{height:20px}\
.other{font-family:NotOnThisPage}";

const SCRIPT: &str = r#"
const main = document.querySelector('main');
for (const name of ['plain', 'low', 'fixed', 'long', 'other']) {
  const list = main.appendChild(document.createElement('div'));
  list.className = 'list ' + name;
  for (let i = 0; i < 4; i++) {
    const row = list.appendChild(document.createElement('p'));
    row.textContent = name === 'long' ? 'w'.repeat(60) : 'some words that do not fit on one line of it';
  }
  const rows = [...list.children].reduce((sum, row) => sum + row.getBoundingClientRect().height, 0);
  document.body.dataset[name] = list.scrollHeight + ' of ' + rows;
}
"#;

#[test]
fn a_list_of_paragraphs_is_as_high_as_its_rows() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, HTML, HTML, SCRIPT, &[]);
    let assets = root.join("doc-app/dist/assets");
    fs::write(assets.join("index.css"), CSS).expect("sheet");
    fs::write(assets.join("probe.ttf"), FONT).expect("font");
    let inputs = write_document_inputs_with_overlay_scrollbars(root);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand_size(
        root,
        "index.html#document",
        800.0,
        600.0,
        &root.join("expanded.json"),
        &[
            "--execution-report",
            path.to_str().expect("report"),
            "--inputs",
            inputs.to_str().expect("inputs"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("document");
    let size = |name: &str| {
        let (_, rest) = document
            .split_once(&format!("data-{name}=\""))
            .unwrap_or_else(|| panic!("{name}: {document}"));
        rest.split('"').next().expect("a value").to_owned()
    };
    assert_eq!(
        size("plain"),
        "224 of 224",
        "{}",
        report["measurementReads"]
    );
    // Letters higher than the line, lines lower than the row, a word wider than the row, and
    // a font that the page does not have: how far the text reaches is not known.
    for name in ["low", "fixed", "long", "other"] {
        assert!(size(name).starts_with("NaN"), "{name}: {}", size(name));
    }
}
