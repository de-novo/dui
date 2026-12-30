//! Text that a script measures and takes away again.

use crate::expanded::report_json;
use crate::fixture::{run_execute_with_report, write_fixture};
use serde_json::Value;
use std::fs;

fn transient_text_report(script: &str) -> Value {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><style>body {font-size:10px;line-height:1.5}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let setup = r#"
document.querySelector('main').setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
let item = document.body.appendChild(document.createElement('span'));
item.style.cssText = 'position:absolute;top:-10000px;left:7px;white-space:pre';
function read(text) {
  item.textContent = text;
  return item.getBoundingClientRect().width;
}
"#;
    write_fixture(root, &format!("{setup}{script}"));
    fs::write(root.join("project/dist/index.html"), html).expect("html");
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    report_json(&path)
}

#[test]
fn transient_text_measures_a_later_word_separator_in_the_first_scheduled_batch() {
    let report = transient_text_report(
        r#"
const full = read('first second');
read('first');
if (Number.isFinite(full)) { read(' '); read('\u00a0'); }
"#,
    );
    let rounds = report["layoutBridge"]["rounds"].as_array().expect("rounds");
    assert_eq!(report["layoutBridge"]["converged"], true);
    let reads = &rounds[1]["measurementReads"]["reads"];
    for i in [2, 3] {
        assert_eq!(reads[i]["status"], "known", "{}", reads[i]);
        assert_eq!(reads[i]["readTime"], true);
        assert!(
            reads[i]["answer"]["width"]
                .as_f64()
                .is_some_and(|width| width > 0.0)
        );
    }
    let lookups = &report["measurementReads"]["lookups"];
    assert_ne!(lookups[2]["textRun"][0], lookups[3]["textRun"][0]);
}

#[test]
fn transient_text_uses_each_string_and_the_current_inherited_or_inline_font() {
    let report = transient_text_report(
        r#"
read('ab'); read('abcd'); read('a');
item.style.fontSize = '20px';
read('a'); read('ab'); read('abc');
"#,
    );
    assert_eq!(report["layoutBridge"]["converged"], true);
    assert!(report.get("textProbes").is_none());
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert_eq!(reads.len(), 6);
    // Chrome 161 measureText with the packaged Roboto regular face at
    // 10px and 20px. Rectangle diagnostics round to three decimal places.
    for (i, width) in [11.055, 21.929, 5.439, 10.879, 22.109, 32.578]
        .into_iter()
        .enumerate()
    {
        let read = &reads[i];
        assert_eq!(read["readTime"], true, "{read}");
        assert_eq!(read["answer"]["width"], width);
        assert_eq!(read["answer"]["height"], if i < 3 { 15.0 } else { 30.0 });
        assert_eq!(read["answer"]["x"], 7.0);
        assert_eq!(read["answer"]["y"], -10000.0);
    }
}

#[test]
fn transient_text_rectangles_follow_viewport_scroll_once() {
    let report = transient_text_report(
        r#"
const space = document.body.appendChild(document.createElement('div'));
space.style.cssText = 'width:1200px;height:2600px';
read('abc');
window.scrollTo(3, 120);
read('abc');
read('abcd');
window.scrollTo(0, 0);
read('abc');
window.scrollTo(3, 120);
document.body.style.position = 'relative';
read('abc');
"#,
    );
    let reads = &report["measurementReads"]["reads"];
    let lookups = &report["measurementReads"]["lookups"];
    for (i, x, y, width) in [
        (0, 7, -10000, 16.289),
        (1, 4, -10120, 16.289),
        (2, 4, -10120, 21.929),
        (3, 7, -10000, 16.289),
    ] {
        let answer = &reads[i]["answer"];
        assert_eq!(answer["left"], x, "{reads}");
        assert_eq!(answer["top"], y, "{reads}");
        assert_eq!(answer["width"], width, "{reads}");
        assert_eq!(lookups[i]["textRun"][1], x);
        assert_eq!(lookups[i]["textRun"][2], y);
    }
    assert_eq!(reads[4]["status"], "unknown", "{reads}");
}

#[test]
fn transient_text_does_not_transfer_across_stylesheet_changes_replacement_or_constraints() {
    let report = transient_text_report(
        r#"
read('abc');
document.styleSheets[0].insertRule('span {font-size:20px}',0);
read('abc');
const fresh = item.cloneNode(true);
item.replaceWith(fresh); item = fresh;
item.style.fontSize = '30px';
read('abc');
item.style.maxWidth = '5px';
read('abc');
"#,
    );
    let reads = &report["measurementReads"]["reads"];
    assert_eq!(reads[0]["answer"]["width"], 16.289, "{reads}");
    assert_eq!(reads[1]["answer"]["width"], 32.578);
    assert_eq!(reads[2]["answer"]["width"], 48.867);
    assert_eq!(reads[3]["status"], "unknown");
    assert!(reads[3].get("answer").is_none());
}

#[test]
fn transient_text_distinguishes_empty_words_and_unsupported_geometry() {
    let report = transient_text_report(
        r#"
read('a b'); read(''); read('a');
item.style.transform = 'scale(2)';
read('a');
item.style.transform = '';
item.style.paddingLeft = '2px';
read('ab');
"#,
    );
    let reads = &report["measurementReads"]["reads"];
    assert_eq!(reads[0]["answer"]["width"], 13.535, "{reads}");
    assert_eq!(reads[1]["answer"]["width"], 0);
    assert_eq!(reads[1]["answer"]["height"], 0);
    assert_eq!(reads[2]["answer"]["width"], 5.439);
    for i in [3, 4] {
        assert_eq!(reads[i]["status"], "unknown", "{reads}");
    }
}

#[test]
fn one_off_positioned_text_stays_on_ordinary_feedback() {
    let report = transient_text_report("read('single');");
    let read = &report["measurementReads"]["reads"][0];
    assert_eq!(read["status"], "known", "{read}");
    assert!(read.get("readTime").is_none());
    assert!(
        report["measurementReads"]["lookups"][0]
            .get("textRun")
            .is_none()
    );
}

#[test]
fn transient_text_after_diagnostic_truncation_keeps_both_live_advances() {
    let report = transient_text_report(
        r#"
const svg = document.createElementNS('http://www.w3.org/2000/svg','text');
svg.textContent = 'x';
document.body.appendChild(svg);
for (let i=0; i<1100; i++) svg.getComputedTextLength();
const small = read('a');
const large = read('abcd');
document.querySelector('main').textContent = String(large > small);
"#,
    );
    let evidence = &report["measurementReads"];
    assert_eq!(evidence["count"], 1102);
    assert_eq!(evidence["truncated"], 78);
    assert_eq!(evidence["reads"].as_array().expect("sample").len(), 1024);
    let lookups = evidence["lookups"].as_array().expect("lookups");
    assert_eq!(lookups.len(), 2);
    assert_eq!(lookups[0]["textRun"][3], 5.439453125, "{lookups:?}");
    assert_eq!(lookups[1]["textRun"][3], 21.9287109375);
    assert_eq!(evidence["nonFiniteAnswers"]["count"], 0);
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn transient_text_canvas_measurement_sample_counts_once_and_reports_overflow() {
    for count in [0, 1024] {
        let report = transient_text_report(&format!(
            r#"
const svg = document.createElementNS('http://www.w3.org/2000/svg','text');
svg.textContent = 'x';
document.body.appendChild(svg);
for (let i=0; i<{count}; i++) svg.getComputedTextLength();
const ctx = document.body.appendChild(document.createElement('canvas')).getContext('2d');
ctx.measureText('a');ctx.measureText('abcd');
"#
        ));
        let evidence = &report["measurementReads"];
        assert_eq!(evidence["count"], count + 1);
        assert_eq!(evidence["truncated"], if count == 0 { 0 } else { 1 });
        assert_eq!(report["canvases"][0]["textMetrics"]["deterministic"], 2);
        if count == 0 {
            assert_eq!(
                evidence["reads"][0]["api"],
                "CanvasRenderingContext2D.measureText"
            );
        }
    }
}

#[test]
fn transient_text_outside_the_lookup_budget_cannot_borrow_the_last_width() {
    let report = transient_text_report(
        r#"
const detached = document.createElement('div');
for (let i=0; i<4096; i++) detached.getBoundingClientRect();
read('a');
read('abcd');
"#,
    );
    let evidence = &report["measurementReads"];
    assert_eq!(evidence["lookupCount"], 4098);
    assert_eq!(evidence["lookups"].as_array().expect("lookups").len(), 4096);
    assert_eq!(evidence["nonFiniteAnswers"]["count"], 2);
}

/// A page that asks for texts only when it knows how wide its box is, as a chart does.
fn after_the_box(texts: &str) -> Value {
    transient_text_report(&format!(
        "const box = document.querySelector('main').appendChild(document.createElement('div'));
box.style.cssText = 'width:240px;height:20px';
if (box.getBoundingClientRect().width > 0) {{ {texts} }}"
    ))
}

fn rectangle_widths(report: &Value) -> Vec<f64> {
    let reads = report["measurementReads"]["reads"].as_array();
    let reads = reads.expect("reads").iter();
    reads
        .map(|read| read["answer"]["width"].as_f64().unwrap_or(f64::NAN))
        .collect()
}

fn round_count(report: &Value) -> usize {
    let bridge = &report["layoutBridge"];
    assert_eq!(bridge["converged"], true, "{bridge}");
    bridge["rounds"].as_array().expect("rounds").len()
}

#[test]
fn texts_that_come_up_in_a_later_run_are_measured_in_that_run() {
    let box_only = after_the_box("");
    let report = after_the_box("read('ab'); read('abcd'); read('a'); read('ab');");
    assert_eq!(
        rectangle_widths(&report),
        [240.0, 11.055, 21.929, 5.439, 11.055]
    );
    assert_eq!(round_count(&report), round_count(&box_only));
}

#[test]
fn a_text_has_the_same_size_as_the_first_one_of_its_page_and_as_a_further_one() {
    let first = rectangle_widths(&after_the_box("read('ab'); read('abcd'); read('a');"));
    let further = rectangle_widths(&after_the_box("read('a'); read('abcd'); read('ab');"));
    assert_eq!(first, [240.0, 11.055, 21.929, 5.439]);
    assert_eq!(further, [240.0, 5.439, 21.929, 11.055]);
}

#[test]
fn a_chart_can_ask_for_many_texts_in_one_run() {
    // Pages have a limit of 13. The first text belongs to its page, and 256 others may follow.
    for (count, extra_rounds) in [(40, 0), (257, 0), (300, 1)] {
        let script = format!("for (let i = 0; i < {count}; i += 1) read('t' + i);");
        let report = after_the_box(&script);
        let widths = rectangle_widths(&report);
        assert_eq!(widths.len(), count + 1);
        assert!(widths.iter().all(|width| *width > 0.0), "{widths:?}");
        let expected = round_count(&after_the_box("")) + extra_rounds;
        assert_eq!(round_count(&report), expected, "{count}");
    }
}

#[test]
fn a_text_that_is_read_again_and_again_is_asked_for_once() {
    // More reads than texts that one run may ask for.
    let report = after_the_box("for (let i = 0; i < 300; i += 1) read('a'); read('b');");
    let widths = rectangle_widths(&report);
    assert_eq!(widths.len(), 302);
    assert!(
        widths[1..301].iter().all(|width| *width == 5.439),
        "{widths:?}"
    );
    assert_eq!(widths[301], 5.615);
    assert_eq!(round_count(&report), round_count(&after_the_box("")));
}

#[test]
fn a_text_in_a_page_that_changed_after_the_first_one_gets_a_size_of_its_own() {
    let report = after_the_box(
        "read('ab'); read('abc');
document.styleSheets[0].insertRule('span {font-size:20px}', 0);
read('ab'); read('abc');
item.style.fontSize = '10px';
read('ab');",
    );
    assert_eq!(
        rectangle_widths(&report),
        [240.0, 11.055, 16.289, 22.109, 32.578, 11.055]
    );
}

#[test]
fn a_box_that_a_text_makes_wider_is_measured_again() {
    let report = after_the_box(
        "read('ab');
box.style.width = read('abcd') * 10 + 'px';
box.dataset.width = box.getBoundingClientRect().width;",
    );
    let widths = rectangle_widths(&report);
    assert_eq!(widths[1..3], [11.055, 21.929]);
    assert!(
        (widths[3] - 219.287).abs() < 0.02,
        "{widths:?} {}",
        report["layoutBridge"]
    );
    let html = report["html"].as_str().unwrap_or_default();
    assert!(!html.contains("data-width=\"240\""), "{html}");
    let only_texts = after_the_box("read('ab'); read('abcd');");
    assert!(round_count(&report) >= round_count(&only_texts));
}

#[test]
fn a_run_that_measured_each_of_its_texts_is_the_last_one() {
    // The element ends with another text than the run before left in it.
    let report = transient_text_report("read('ab'); if (read('abcd') > 0) read('ab');");
    assert_eq!(rectangle_widths(&report), [11.055, 21.929, 11.055]);
    assert_eq!(round_count(&report), 2, "{}", report["layoutBridge"]);
}

#[test]
fn a_label_that_changes_with_a_box_beside_it_is_measured_with_its_last_text() {
    let report = transient_text_report(
        "const box = document.querySelector('main').appendChild(document.createElement('div'));
read('ab');
box.style.width = read('abcd') > 0 ? '100px' : '240px';
read(box.getBoundingClientRect().width === 100 ? 'abc' : 'a');",
    );
    let widths = rectangle_widths(&report);
    assert_eq!(
        widths,
        [11.055, 21.929, 100.0, 16.289],
        "{}",
        report["layoutBridge"]
    );
    assert!(round_count(&report) > 2, "{}", report["layoutBridge"]);
}
