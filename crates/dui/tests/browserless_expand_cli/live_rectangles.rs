//! Rectangles of elements that move, appear or change while scripts run.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::report_json;
use crate::fixture::{run_execute_with_report, write_fixture};
use serde_json::Value;
use std::fs;

#[test]
fn layout_bridge_answers_a_read_with_the_same_nodes_settled_box() {
    // At read time a transient sibling precedes the root, so the measured node's read-time
    // XPath is `main[2]/div[1]`. At settle the transient is gone and another node sits at
    // `main[2]/div[1]`. The read must get the measured node's own settled box (120px),
    // never the box of whatever node holds its read-time XPath at settle (300px).
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const transient = document.createElement('main');
document.body.appendChild(transient);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const box = document.createElement('div');
box.style.width = '120px';
box.style.height = '30px';
root.appendChild(box);
document.body.appendChild(root);
const width = box.getBoundingClientRect().width;
box.setAttribute('data-measure', Number.isFinite(width) ? String(width) : 'unknown');
transient.remove();
const other = document.createElement('main');
const wide = document.createElement('div');
wide.style.width = '300px';
wide.style.height = '30px';
other.appendChild(wide);
document.body.appendChild(other);
"#,
    );
    let out = directory.path().join("identity.json");
    let report = directory.path().join("identity-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("data-measure"), "{expanded}");
    assert!(expanded.contains("\"value\": \"120\""), "{expanded}");
    assert!(!expanded.contains("\"value\": \"300\""), "{expanded}");
    let report = report_json(&report);
    let lookups = report["measurementReads"]["lookups"]
        .as_array()
        .expect("box lookups");
    assert!(
        lookups.iter().any(|lookup| lookup["xpath"]
            .as_str()
            .is_some_and(|xpath| xpath.ends_with("/main[2]/div[1]"))
            && lookup["settledXpath"]
                .as_str()
                .is_some_and(|xpath| xpath.ends_with("/main[1]/div[1]"))),
        "{lookups:?}"
    );
    let bridge = &report["layoutBridge"];
    assert_eq!(bridge["converged"], true, "{bridge}");
    assert!(!bridge.to_string().contains("\"lookups\""), "{bridge}");
}

#[test]
fn rectangles_are_proven_before_the_target_moves_and_is_replaced() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}div{width:72px;height:20px}aside{height:18px;width:50px}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const item = document.createElement('div');
root.append(item);
const before = item.getBoundingClientRect();
const list = item.getClientRects();
const sheet = document.styleSheets[0];
sheet.insertRule('div {width: 95px}', sheet.cssRules.length);
const changed = item.getBoundingClientRect();
const sibling = document.createElement('div');
sibling.style.width = '300px';
item.before(sibling);
const moved = item.getBoundingClientRect();
const updated = document.createElement('div');
updated.style.width = '410px';
item.replaceWith(updated);
root.dataset.values = [before.width, list.length, changed.width, moved.y, moved.width].join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(
        document.contains("data-values=\"72,1,95,20,95\""),
        "{document}"
    );
    let measurements = &report["measurementReads"];
    assert_eq!(measurements["nonFiniteAnswers"]["count"], 0);
    assert_eq!(measurements["reads"][3]["answer"]["y"], 20);
    assert!(
        measurements["reads"]
            .as_array()
            .expect("reads")
            .iter()
            .all(|row| row["readTime"] == true)
    );
    assert!(report["layoutBridge"].get("limitEvidence").is_none());
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn compact_feedback_remeasures_dimension_writes_without_reusing_old_boxes() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}div{width:var(--track,50px);height:20px}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const item = root.appendChild(document.createElement('div'));
const answers = [];
for (let i = 0; i < 14; i++) {
  const width = item.getBoundingClientRect().width;
  answers.push(width);
  item.style.setProperty('--track', (width + 1) + 'px');
  item.dataset.step = String(i);
}
document.body.dataset.values = answers.join(',');
root.innerHTML = '<p>Done</p>';
"#;
    for (padding, expected, unknown) in [
        ("", "50,51,52,53,54,55,56,57,58,59,60,61,NaN,NaN", 2),
        // More than 512 KiB of UTF-8 but well within the HTML code unit limit.
        (
            "document.body.dataset.padding='한'.repeat(180000);",
            "50,51,52,53,54,55,NaN,NaN,NaN,NaN,NaN,NaN,NaN,NaN",
            8,
        ),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, html, html, &format!("{padding}{script}"), &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("report")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let document = report["html"].as_str().expect("html");
        assert!(
            document.contains(&format!(r#"data-values="{expected}""#)),
            "unexpected chain of width measurements"
        );
        assert_eq!(
            report["measurementReads"]["nonFiniteAnswers"]["count"],
            unknown
        );
        if padding.is_empty() {
            // The live read already answered the sampled occurrence. Waiting
            // another round would leave a later branch too little time to settle.
            assert_eq!(
                report["layoutBridge"]["rounds"][1]["measurementReads"]["nonFiniteAnswers"]["count"],
                2
            );
        }
        assert_eq!(
            response["execution"]["verification"]["reason"],
            "layout-read-unknown"
        );
    }
}

#[test]
fn rectangle_feedback_stops_when_the_document_budget_is_exhausted() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}div{height:20px}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const item = document.createElement('div');
root.append(item);
const answers = [];
let width = 50;
for (let i = 0; i < 8; i++) {
  item.style.width = width + 'px';
  const measured = item.getBoundingClientRect().width;
  answers.push(measured);
  width = Number.isFinite(measured) ? measured + 1 : width + 2;
}
item.remove();
root.innerHTML = '<p>Done</p>';
root.dataset.values = answers.join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(
        document.contains("data-values=\"50,51,52,53,54,55,NaN,NaN\""),
        "{document}"
    );
    assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 2);
    assert!(
        report["layoutBridge"]["rounds"]
            .as_array()
            .expect("rounds")
            .len()
            <= 4
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
}

#[test]
fn new_sibling_rectangles_follow_live_nodes_after_a_measured_branch() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}div{height:20px}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const first = document.createElement('div');
first.style.width = '75px';
root.append(first);
const initial = first.getBoundingClientRect().width;
const values = [initial];
if (Number.isFinite(initial)) {
  for (const width of [54, 82]) {
    const row = document.createElement('div');
    row.style.width = width + 'px';
    root.append(row);
    const rect = row.getBoundingClientRect();
    values.push(rect.width, rect.y);
    row.remove();
  }
  const item = document.createElement('div');
  item.style.cssText = 'scroll-marker-group:before;width:100px';
  root.append(item);
  values.push(item.getBoundingClientRect().width);
  item.remove();
}
root.dataset.values = values.join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(
        document.contains("data-values=\"75,54,20,82,20,NaN\""),
        "{document}"
    );
    assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 1);
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn atomic_inline_child_rectangles_are_proven_to_layout_reads() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const line = document.createElement('div');
const parent = document.createElement('div');
parent.style.cssText = 'display:inline-flex;height:36px;padding:3px;box-sizing:border-box';
const probe = document.createElement('button');
probe.style.cssText = 'display:inline-flex;flex-grow:1;flex-basis:0%;height:29px;box-sizing:border-box';
probe.textContent = 'A';
parent.append(probe);
line.append(parent, document.createTextNode('next'));
root.append(line);
const rect = probe.getBoundingClientRect();
const parentRect = parent.getBoundingClientRect();
root.dataset.atomicRead = [rect.height, rect.y - parentRect.y].join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(document.contains("data-atomic-read=\"29,3\""), "{document}");
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn sibling_reads_share_one_synchronous_layout_and_invalidate_after_changes() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}div{height:20px}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const first = document.createElement('div');
first.style.width = '75px';
root.append(first);
const initial = first.getBoundingClientRect().width;
const values = [initial];
if (Number.isFinite(initial)) {
  const rows = Array.from({length: 140}, () => document.createElement('div'));
  root.append(...rows);
  const rects = rows.map(row => row.getBoundingClientRect());
  values.push(rects.every((r, i) => r.height === 20 && r.y === (i + 1) * 20));
  rows[0].style.height = '41px';
  values.push(rows[1].getBoundingClientRect().y);
  document.styleSheets[0].insertRule('main > div { height: 26px; }', document.styleSheets[0].cssRules.length);
  values.push(rows[1].getBoundingClientRect().height);
  for (const row of rows) row.remove();
}
root.dataset.values = values.join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(
        document.contains("data-values=\"75,true,61,26\""),
        "{document}"
    );
    assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 0);
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn detached_or_unproven_rectangles_do_not_borrow_replacement_geometry() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}div{height:20px}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
const item = document.createElement('div');
item.style.cssText = 'width:75px;height:20px;scroll-marker-group:before';
const detached = item.getBoundingClientRect().width;
root.append(item);
const uncertain = item.getBoundingClientRect().width;
item.remove();
root.innerHTML = '<div style="width:93px;height:22px"></div>';
root.dataset.values = [detached, uncertain].join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(document.contains("data-values=\"0,NaN\""), "{document}");
    assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 1);
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
}

#[test]
fn layout_reads_track_removed_and_moved_nodes_and_multiple_blockers() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const transient = document.createElement('main');
document.body.appendChild(transient);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.innerHTML = '<div style="scroll-marker-group:before"><div style="scroll-marker-group:after"><i></i></div></div>';
document.body.appendChild(root);
transient.getBoundingClientRect();
root.querySelector('i').getBoundingClientRect();
transient.remove();
"#,
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&report);
    let round = report["layoutBridge"]["rounds"]
        .as_array()
        .expect("rounds")
        .last()
        .expect("last");
    let reads = round["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert!(
        reads
            .iter()
            .any(|r| r.get("settledXpath") == Some(&Value::Null)),
        "{reads:?}"
    );
    let moved = reads
        .iter()
        .find(|r| r["xpath"].as_str().is_some_and(|x| x.ends_with("/i[1]")))
        .expect("read");
    assert!(
        moved["settledXpath"]
            .as_str()
            .is_some_and(|x| x.contains("/main[1]/")),
        "{moved}"
    );
    let entry = round["unresolvedMeasurementEvidence"]
        .as_array()
        .expect("evidence")
        .iter()
        .find(|e| e["xpath"] == moved["settledXpath"])
        .expect("settled target");
    let group = entry["blockingBoxes"]
        .as_array()
        .expect("blockers")
        .iter()
        .find(|b| {
            b["count"] == 2
                && b["reason"]
                    .as_str()
                    .is_some_and(|s| s.contains("scroll-marker-group"))
        })
        .expect("both containment blockers");
    let extra = group["additionalNodeIds"]
        .as_array()
        .expect("additional IDs");
    assert_eq!(extra.len(), 1);
    assert_ne!(group["exampleNodeId"], extra[0]);
    assert!(group.get("nodeIdsTruncated").is_none());
    assert_eq!(moved["status"], "unknown");
}

#[test]
fn blocker_id_limit_keeps_full_counts_separate_from_trace_truncation() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.innerHTML = '<div style="scroll-marker-group:before">'.repeat(35) + '<i></i>' + '</div>'.repeat(35);
document.body.appendChild(root);
root.querySelector('i').getBoundingClientRect();
"#,
    );
    let out = directory.path().join("out.json");
    let path = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &path);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&path);
    let round = report["layoutBridge"]["rounds"]
        .as_array()
        .expect("rounds")
        .last()
        .expect("last");
    let row = round["unresolvedMeasurementEvidence"]
        .as_array()
        .expect("evidence")
        .iter()
        .find(|e| e["xpath"].as_str().is_some_and(|x| x.ends_with("/i[1]")))
        .expect("target");
    assert!(row.get("blockersTruncated").is_none());
    let group = &row["blockingBoxes"][0];
    assert_eq!(group["count"], 35, "{row}");
    assert_eq!(group["nodeIdsTruncated"], true);
    let ids = group["additionalNodeIds"]
        .as_array()
        .expect("additional IDs");
    assert_eq!(ids.len(), 31);
    assert!(ids.iter().all(|id| id != &group["exampleNodeId"]));
    assert!(
        ids.windows(2)
            .all(|pair| pair[0].as_str() < pair[1].as_str())
    );
}

#[test]
fn read_time_rectangles_break_grid_feedback_without_rewriting_invalid_css() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}main{display:grid;grid-template-columns:var(--track,auto) 1fr;align-items:start}
section{display:flex;justify-self:start}aside{display:contents}div{width:46px;height:22px;flex:0 0 auto}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    for (assignment, expected) in [
        ("'minmax('+r.width+'px,'+r.width+'px)'", "minmax(46px,46px)"),
        ("'minmax(NaNpx,NaNpx)'", "minmax(NaNpx,NaNpx)"),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<section><aside><div></div></aside></section>';
const item = host.firstChild;
const r = item.getBoundingClientRect();
const count = item.getClientRects().length;
host.dataset.result = [r.width,r.height,count].join(',');
host.style.setProperty('--track', ASSIGNMENT);
"#
        .replace("ASSIGNMENT", assignment);
        write_document_app_fixture(root, html, html, &script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let document = report["html"].as_str().expect("document");
        assert!(document.contains(r#"data-result="46,22,1""#), "{document}");
        assert!(document.contains(expected), "{document}");
        assert!(report.get("readTimeSnapshot").is_none());
        assert_eq!(report["layoutBridge"]["converged"], true);
        let reads = &report["measurementReads"]["reads"];
        assert_eq!(reads[0]["readTime"], true);
        assert_eq!(reads[1]["readTime"], true);
        assert_eq!(
            report["layoutBridge"]["rounds"][0]["measurementReads"]["nonFiniteDimensions"]["writes"]
                [0]["precedingNonFiniteRead"],
            2
        );
    }
}

#[test]
fn read_time_rectangles_prioritize_a_blocked_dimension_after_other_writes() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}main{display:grid;grid-template-columns:var(--track,auto) 1fr}
section{width:46px;height:22px}aside{width:16px;height:20px}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<section></section><aside></aside>';
host.style.setProperty('--unrelated', host.getBoundingClientRect().width + 'px');
const a = host.firstChild.getBoundingClientRect();
MUTATION
const b = host.lastChild.getBoundingClientRect();
host.style.setProperty('--track', (a.width + b.width) + 'px');
host.dataset.result = [a.width,b.width].join(',');
"#;
    for (mutation, expected) in [
        ("", "46,16"),
        ("host.firstChild.style.width='88px';", "NaN,16"),
    ] {
        let script = script.replace("MUTATION", mutation);
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, html, html, &script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let document = report["html"].as_str().expect("document");
        assert!(
            document.contains(&format!("data-result=\"{expected}\"")),
            "{document}"
        );
        assert!(report.get("readTimeSnapshot").is_none());
        let reads = &report["measurementReads"]["reads"];
        assert_eq!(reads[0]["status"], "unknown", "{reads}");
        assert_eq!(reads[2]["readTime"], true, "{reads}");
        if mutation.is_empty() {
            assert!(document.contains("--track: 62px"), "{document}");
            assert_eq!(reads[1]["readTime"], true);
        } else {
            assert!(document.contains("--track: NaNpx"), "{document}");
            assert_eq!(reads[1]["status"], "unknown");
        }
    }
}

#[test]
fn a_read_after_a_container_changed_its_width_gets_no_size_of_the_old_one() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}.outer{container-type:inline-size;width:300px}.small{width:200px}
.inner{width:40px;height:20px}@container (min-width:250px){.inner{width:90px}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    // Each read sees a container of another width, or another container at the same path.
    let script = r#"
const root = document.querySelector('main');
const card = (name) => {
  const outer = document.createElement('div');
  outer.className = name;
  outer.innerHTML = '<div class="inner"></div>';
  return outer;
};
const outer = root.appendChild(card('outer'));
const inner = outer.firstChild;
const widths = [];
const read = () => widths.push(inner.getBoundingClientRect().width);
read();
outer.className = 'outer small';
read();
outer.className = 'outer';
read();
outer.before(card('outer small'));
read();
outer.previousSibling.className = 'outer';
outer.className = 'outer small';
read();
// Only what is gone at the end is answered at the moment of its read.
inner.replaceWith(card('outer'));
root.dataset.values = widths.join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(
        document.contains("data-values=\"90,40,90,90,40\""),
        "{document}"
    );
    assert_eq!(report["layoutBridge"]["converged"], true);
}
