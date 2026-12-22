//! List markers and the reads beside them.

use crate::expanded::{
    expanded_root, final_layout_evidence, find_element_by_class, report_json, style_entries,
};
use crate::fixture::{base64_png, run_execute_with_report, write_fixture};
use serde_json::Value;
use std::fs;

/// A proven text marker participates in the list item's laid-out first line, so it no
/// longer blocks independent measurement reads.
#[test]
fn proven_text_list_marker_does_not_block_layout_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'body { font-family: Arial; } ul { list-style: disc; margin: 0; padding-left: 20px; } .probe { width: 20px; height: 6px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const list = document.createElement('ul');
const item = document.createElement('li');
item.textContent = 'item';
list.appendChild(item);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(list, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (top === top) probe.setAttribute('data-top', String(top));
"#,
    );
    let out = directory.path().join("marker-unknown.json");
    let report = directory.path().join("marker-unknown-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    assert_ne!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("data-top"), "{expanded}");
}

fn execute_list_probe_script(script: &str) -> (tempfile::TempDir, Value, Value) {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), script);
    let dist = directory.path().join("project/dist");
    fs::write(dist.join("image.png"), base64_png()).expect("marker image");
    fs::write(
        dist.join("small.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"/></svg>"#,
    )
    .expect("small svg");
    fs::write(
        dist.join("large.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect width="64" height="64"/></svg>"#,
    )
    .expect("large svg");
    let out = directory.path().join("expanded.json");
    let report_path = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report_path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    (directory, response, report_json(&report_path))
}

fn execute_list_probe_fixture(css: &str) -> (tempfile::TempDir, Value, Value) {
    let script = format!(
        r#"
const sheet = document.createElement('style');
sheet.textContent = {css};
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const list = document.createElement('ul');
list.className = 'list';
const item = document.createElement('li');
item.className = 'item';
item.textContent = 'marker probe';
list.appendChild(item);
root.appendChild(list);
document.body.appendChild(root);
void item.getBoundingClientRect();
"#,
        css = serde_json::json!(css)
    );
    execute_list_probe_script(&script)
}

/// CSS Lists 3 §3.2: a `none` image never generates a marker, and an outside image
/// marker whose concrete height fits under the first line baseline cannot move the
/// content or the scrollable overflow area in LTR horizontal flow.
#[test]
fn none_and_small_outside_image_markers_do_not_block_layout_reads() {
    for css in [
        ".list{list-style:none}",
        ".list{list-style:none url(image.png)}",
        ".list{list-style-image:url(image.png);list-style-type:none}",
        ".list{list-style:none url(small.svg)}",
        ".list{list-style:none url(image.png)}.item{display:block}",
        // An inside image of a known size is laid out at the start of the first line.
        ".list{list-style:inside none url(image.png)}",
        // An image above the ascent of the font makes the first line taller.
        ".list{list-style:none url(large.svg)}",
        // Chrome 161: the font of the marker raises the line although it has no text.
        ".list{list-style:none url(image.png)}.item::marker{font-size:32px}",
    ] {
        let (directory, _response, report) = execute_list_probe_fixture(css);
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
            "{css}: {}",
            report["measurementReads"]
        );
        let root = expanded_root(
            &directory.path().join("expanded.json"),
            "src/routes/login.tsx#LoginCard",
        );
        let item = find_element_by_class(&root, "item").expect("list item");
        let images = style_entries(item, "listStyleImage");
        assert_eq!(images.len(), 1, "{css}: {images:?}");
    }
}

/// The size of an image that does not load is not known, and the image may push the first
/// baseline down: such markers stay unknown with a reason, inside and outside.
#[test]
fn unproven_image_markers_keep_layout_reads_unknown() {
    for (css, reason) in [
        (
            ".list{list-style:inside none url(missing.png)}",
            "inside marker whose inline geometry is not modeled",
        ),
        (
            ".list{list-style:none url(missing.png)}",
            "list-style-image marker geometry is not proven",
        ),
    ] {
        let (_directory, _response, report) = execute_list_probe_fixture(css);
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"], 1,
            "{css}: {}",
            report["measurementReads"]
        );
        assert!(
            final_layout_evidence(&report).contains(reason),
            "{css}: {}",
            final_layout_evidence(&report)
        );
    }
}

/// Chromium forces `li` markers outside a list element to the inside position, which
/// is unmodeled inline geometry.
#[test]
fn image_marker_on_li_without_list_ancestor_stays_unknown() {
    let (_directory, _response, report) = execute_list_probe_script(
        r#"
const sheet = document.createElement('style');
sheet.textContent = '.list{list-style:none url(image.png)}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.className = 'list';
const item = document.createElement('li');
item.className = 'item';
item.textContent = 'marker probe';
root.appendChild(item);
document.body.appendChild(root);
void item.getBoundingClientRect();
"#,
    );
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 1,
        "{}",
        report["measurementReads"]
    );
    assert!(
        final_layout_evidence(&report).contains("forced inside marker"),
        "{}",
        final_layout_evidence(&report)
    );
}
