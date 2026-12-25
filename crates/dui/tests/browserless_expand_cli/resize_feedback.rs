//! Resize observers and the writes they answer with.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::{expanded_root, find_element_by_class, find_element_by_tag, report_json};
use crate::fixture::{run_execute_with_report, run_expand, write_fixture};
use std::fs;

#[test]
fn layout_bridge_converges_and_measurement_reads_are_recorded() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const box = document.createElement('div');
box.style.width = '100px';
box.style.height = '40px';
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.appendChild(box);
document.body.appendChild(root);
const measure = () => {
  const rect = box.getBoundingClientRect();
  box.setAttribute('data-measure', String(rect.width));
};
measure();
const observer = new ResizeObserver((entries) => {
  box.setAttribute('data-observer', String(entries[0].contentRect.width));
});
observer.observe(box);
"#,
    );
    let out = directory.path().join("measured.json");
    let report = directory.path().join("measured-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("data-measure"), "{expanded}");
    assert!(expanded.contains("\"value\": \"100\""), "{expanded}");
    let report = report_json(&report);
    let bridge = &report["layoutBridge"];
    assert_eq!(bridge["maxRounds"], 4);
    assert_eq!(bridge["converged"], true);
    assert_eq!(bridge["rounds"].as_array().map(Vec::len), Some(2));
    assert!(
        bridge.to_string().contains("getBoundingClientRect"),
        "{bridge}"
    );
    assert!(bridge.to_string().contains("ResizeObserver"), "{bridge}");
}

#[test]
fn resize_observer_uses_the_ratio_items_final_cross_size() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '.row{display:flex;align-items:center;width:326px}.wide{width:406px}.frame{display:flex;flex:1;aspect-ratio:1;max-height:192px}.probe{width:100%;height:100%}.label{width:168px;height:50px}.flat{height:0}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.className = 'observations';
document.body.appendChild(root);
for (const name of ['small','wide','flat']) {
  const row = document.createElement('div');
  row.className = name === 'wide' ? 'row wide' : 'row';
  row.innerHTML = '<div class="frame"><div class="probe"></div></div><div class="label"></div>';
  root.appendChild(row);
  if (name === 'flat') row.firstElementChild.className = 'frame flat';
  new ResizeObserver(([entry]) => {
    root.setAttribute('data-' + name, String(entry.contentRect.height));
  }).observe(row.firstElementChild.firstElementChild);
}
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(evidence["measurementReads"]["pendingResizes"], 0);
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let observations = find_element_by_class(&root, "observations").expect("observer output");
    for (name, expected) in [
        ("data-small", "158"),
        ("data-wide", "192"),
        ("data-flat", "0"),
    ] {
        assert_eq!(
            observations["props"][name]["value"], expected,
            "{name}: {}",
            evidence["measurementReads"]
        );
    }
}

#[test]
fn pending_resize_never_writes_a_non_finite_track_or_claims_verification() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const box = document.createElement('section');
box.style.cssText = 'width: 40px; height: 20px; content-visibility: auto';
root.appendChild(box);
document.body.appendChild(root);
new ResizeObserver(([entry]) => {
  root.style.setProperty('--track', 'minmax(0px, ' + entry.contentRect.width + 'px)');
  root.setAttribute('data-delivered', 'yes');
  // A consumer retries positioning when its rectangle has no usable width.
  for (let attempt = 0; attempt < 8; attempt++) {
    if (box.getBoundingClientRect().width === box.offsetWidth) break;
  }
}).observe(box);
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    let reads = &report["measurementReads"];
    assert_eq!(reads["pendingResizes"], 1, "{reads}");
    assert_eq!(
        reads["count"], 1,
        "a withheld callback must not start retries"
    );
    assert_eq!(reads["reads"][0]["api"], "ResizeObserver");
    assert_eq!(reads["nonFiniteAnswers"]["count"], 0);
    assert_eq!(reads["reads"][0]["status"], "unknown");
    assert!(reads["nonFiniteDimensions"].is_null());
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
    assert!(
        !report["html"]
            .as_str()
            .expect("html")
            .contains("data-delivered=")
    );
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn dimension_write_trace_distinguishes_order_from_causality_and_tracks_moved_nodes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const box = document.createElement('div');
box.style.cssText = 'width:40px; height:20px; content-visibility:auto';
root.appendChild(box);
document.body.appendChild(root);
root.style.setProperty('--initial', 'NaNpx');
root.style.setProperty('--quoted', '"NaNpx"');
root.style.setProperty('--finite', 'minmax(0, 42px)');
root.style.setProperty('--unsupported', 'calc(1px + 1cqw)');
const size = box.getBoundingClientRect().width;
void document.documentElement.clientWidth;
box.style.setProperty('--track', 'minmax(0px, ' + size + 'px)');
root.prepend(document.createElement('div'));
for (let i = 0; i < 35; i++) root.style.setProperty('--test' + i, '-Infinityrem');
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    let reads = &report["measurementReads"];
    let evidence = &reads["nonFiniteDimensions"];
    let writes = evidence["writes"].as_array().expect("writes");
    assert_eq!(writes.len(), 32);
    assert_eq!(evidence["truncated"], 5);
    assert_eq!(writes[0]["property"], "--initial");
    assert_eq!(writes[0]["afterRead"], 0);
    assert!(writes[0]["precedingNonFiniteRead"].is_null());
    assert_eq!(writes[1]["property"], "--track");
    assert_eq!(writes[1]["afterRead"], 2);
    assert_eq!(writes[1]["precedingNonFiniteRead"], 1);
    assert_eq!(
        writes[1]["snapshotXpath"],
        reads["reads"][0]["settledXpath"]
    );
    assert!(
        writes[1]["snapshotXpath"]
            .as_str()
            .expect("path")
            .ends_with("/div[2]")
    );
    assert_eq!(reads["nonFiniteAnswers"]["count"], 1);
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
}

#[test]
fn a_proven_resize_delivers_only_after_layout_without_an_invalid_first_write() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const box = document.createElement('section');
box.style.cssText = 'width:48px; height:20px; padding:3px; border:none';
root.appendChild(box);
document.body.appendChild(root);
new ResizeObserver(([entry]) => {
  root.style.setProperty('--track', 'minmax(0px, ' + entry.contentRect.width + 'px)');
  root.setAttribute('data-received', String(entry.contentRect.width));
}).observe(box);
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    let rounds = report["layoutBridge"]["rounds"].as_array().expect("rounds");
    assert_eq!(rounds[0]["measurementReads"]["pendingResizes"], 1);
    assert!(
        rounds
            .iter()
            .all(|r| r["measurementReads"]["nonFiniteDimensions"].is_null())
    );
    assert_eq!(report["measurementReads"]["pendingResizes"], 0);
    assert_eq!(report["layoutBridge"]["converged"], true);
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("observed container");
    assert_eq!(main["props"]["data-received"]["value"], "48");
}

#[test]
fn selected_snapshot_excludes_later_invalid_dimension_writes_and_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.style.setProperty('content-visibility', 'auto');
document.body.appendChild(root);
root.style.setProperty('--before', 'NaNpx');
setTimeout(() => {
  root.style.setProperty('--after', root.getBoundingClientRect().width + 'px');
}, 2000);
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execute-time-ms",
            "500",
            "--execution-report",
            report.to_str().expect("path"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    let reads = &report["measurementReads"];
    assert_eq!(reads["count"], 0, "{reads}");
    assert_eq!(reads["nonFiniteAnswers"]["count"], 0);
    let writes = reads["nonFiniteDimensions"]["writes"]
        .as_array()
        .expect("writes");
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0]["property"], "--before");
}

#[test]
fn observer_can_measure_before_its_own_callback_changes_attributes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.card { width:42px; height:20px; } .card:not([pending]) { animation: reveal 1s both; } @keyframes reveal { from { width:1px; } to { width:80px; } }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const card = document.createElement('div');
card.className = 'card';
card.setAttribute('pending', 'true');
root.appendChild(card);
document.body.appendChild(root);
new IntersectionObserver(([entry]) => {
  card.setAttribute('data-first-width', String(entry.boundingClientRect.width));
}).observe(card);
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    assert_eq!(report["layoutBridge"]["converged"], true);
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let card = find_element_by_class(&root, "card").expect("observed card");
    assert_eq!(
        card["props"]["data-first-width"]["value"], "42",
        "{}",
        report["measurementReads"]
    );
}

#[test]
fn moved_dimensions_use_each_live_box_before_unresolved_settle() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const transient=document.body.appendChild(document.createElement('main'));
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const item=host.appendChild(document.createElement('div'));
item.style.cssText='width:120px;height:32px;border:2px solid';
const a=item.clientWidth;
item.style.width='144px';
const b=item.offsetWidth;
item.style.scrollMarkerGroup='before';
const c=item.clientHeight;
transient.remove();
const replacement=document.body.appendChild(document.createElement('main'));
replacement.innerHTML='<div style="width:800px"></div>';
host.dataset.values=[a,b,c].join(',');
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let reads = &report["measurementReads"]["reads"];
    assert_eq!(reads[0]["answer"], 120, "{reads}");
    assert_eq!(reads[1]["answer"], 148, "{reads}");
    assert_eq!(reads[2]["status"], "unknown", "{reads}");
    assert_eq!(reads[1]["readTime"], true);
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn moved_resize_callback_keeps_its_checkpoint_when_it_changes_final_layout() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const transient = document.body.appendChild(document.createElement('main'));
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const item = host.appendChild(document.createElement('div'));
item.style.cssText='width:142px;height:30px';
new ResizeObserver(([entry]) => {
  host.dataset.values = [entry.contentRect.width, item.clientWidth].join(',');
  item.style.scrollMarkerGroup = 'before';
}).observe(item);
setTimeout(() => transient.remove(), 40);
"#,
    );
    let path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_execute_with_report(root, &out, &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let reads = &report["measurementReads"]["reads"];
    assert_eq!(reads[0]["api"], "ResizeObserver", "{reads}");
    assert_eq!(reads[1]["answer"], 142, "{reads}");
    assert_eq!(reads[0]["deliveryTime"], true, "{reads}");
    assert_eq!(report["layoutBridge"]["converged"], true, "{reads}");
    let document = report["html"].as_str().expect("html");
    assert!(document.contains(r#"data-values="142,142""#), "{document}");
}

#[test]
fn resize_delivery_measures_the_current_document_after_lookup_divergence() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><style>
main{display:block}div{width:72px;height:20px}aside{width:61px;height:20px}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
root.innerHTML = '<div></div><aside></aside><b></b>';
const target = root.querySelector('aside');
const first = root.firstChild.getBoundingClientRect().width;
if (Number.isFinite(first)) {
  target.style.width = '95px';
  root.lastChild.getBoundingClientRect();
}
let calls = 0;
const observer = new ResizeObserver(entries => {
  observer.disconnect();
  const width = target.getBoundingClientRect().width;
  document.body.dataset.delivery = [++calls, entries[0].contentRect.width, width].join(',');
  target.style.width = '122px';
  const sibling = document.createElement('main');
  sibling.innerHTML = '<aside style="width:400px"></aside>';
  document.body.prepend(sibling);
});
observer.observe(target);
observer.unobserve(target);
observer.observe(target);
"#;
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
    assert!(document.contains("data-delivery=\"1,95,95\""), "{document}");
    assert!(document.contains("122px"), "{document}");
    let reads = &report["layoutBridge"]["rounds"][1]["measurementReads"];
    assert_eq!(reads["reads"][2]["api"], "ResizeObserver");
    assert_eq!(reads["reads"][2]["deliveryTime"], true);
    assert_eq!(reads["reads"][2]["answer"]["width"], 95);
    assert_eq!(reads["reads"][3]["answer"]["width"], 95);
    assert_eq!(reads["pendingResizes"], 0);
}

#[test]
fn a_conditional_repeat_keeps_resize_delivery_on_the_original_node() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><style>
main{display:block}div{width:72px;height:20px}aside{width:61px;height:20px}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const root = document.querySelector('main');
root.innerHTML = '<div></div><aside></aside>';
const item = root.firstChild;
const first = item.getBoundingClientRect().width;
const extra = Number.isFinite(first) ? item.getBoundingClientRect().width : undefined;
new ResizeObserver(entries => {
  document.body.dataset.delivery = entries[0].contentRect.width;
}).observe(root.lastChild);
queueMicrotask(() => {
  document.body.dataset.values = [first, extra].join(',');
  const sibling = document.createElement('main');
  sibling.innerHTML = '<div style="width:300px"></div><aside style="width:400px"></aside>';
  document.body.prepend(sibling);
});
"#;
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
    let bridge = &report["layoutBridge"];
    // Only the second round differs in order. Checking the fixed point alone
    // misses the transient 300px and 400px answers from the inserted sibling.
    let reads = &bridge["rounds"][1]["measurementReads"]["reads"];
    assert_eq!(reads[0]["answer"]["width"], 72);
    assert_eq!(reads[1]["repeatOf"], 1);
    assert_eq!(reads[1]["answer"]["width"], 72);
    assert_eq!(reads[2]["api"], "ResizeObserver");
    assert_eq!(reads[2]["answer"]["width"], 61);
    assert_eq!(bridge["converged"], true);
}

#[test]
fn layout_bridge_stops_at_the_documented_round_bound() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const box = document.createElement('div');
box.style.height = '10px';
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.appendChild(box);
document.body.appendChild(root);
const measured = box.getBoundingClientRect().width;
box.style.width = !Number.isFinite(measured) ? '100px' : measured === 100 ? '200px' : '100px';
box.setAttribute('data-measured', String(measured));
"#,
    );
    let out = directory.path().join("oscillating.json");
    let report = directory.path().join("oscillating-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    let bridge = &report["layoutBridge"];
    assert_eq!(bridge["maxRounds"], 4);
    assert_eq!(bridge["converged"], false);
    assert_eq!(bridge["stopReason"], "round-limit");
    assert_eq!(
        bridge["limitEvidence"],
        serde_json::json!({
            "boxesChanged": true,
            "inputLookupCount": 1,
            "outputLookupCount": 1,
            "firstChangedLookup": null,
            "refutedAnswer": "getBoundingClientRect of /html[1]/body[1]/main[1]/div[1]: \
                the page was told width 100.0, the layout has 200.0",
        })
    );
    assert_eq!(bridge["rounds"].as_array().map(Vec::len), Some(4));
}
