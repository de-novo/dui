//! What scrollbars take from their boxes.

use crate::expanded::{expanded_root, find_element_by_class, find_element_by_tag, report_json};
use crate::fixture::{
    run_execute_with_report, set_fixture_scrollbar_environment,
    set_fixture_scrollbar_of_unknown_thickness, write_fixture,
};
use serde_json::Value;

/// An undecided scroll-indicator declaration stays visible as modeled unresolved
/// evidence. The property applies to scroll containers only, so a box that cannot be
/// one keeps its layout reads proven.
#[test]
fn undecided_scrollbar_evidence_keeps_layout_reads_proven() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (display: unlisted){*{scrollbar-width:thin}} .probe{width:40px;height:10px}';
document.head.appendChild(sheet);
const probe = document.createElement('main');
probe.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
probe.className = 'probe';
document.body.appendChild(probe);
const width = probe.offsetWidth;
if (Number.isFinite(width)) probe.setAttribute('data-width', String(width));
"#,
    );
    let out = directory.path().join("undecided-scrollbar.json");
    let report = directory.path().join("undecided-scrollbar-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let read = &evidence["measurementReads"]["reads"][0];
    assert_eq!(read["api"], "offsetWidth");
    assert_eq!(read["status"], "known", "{read}");
    assert_eq!(read["answer"], 40.0, "{read}");

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(probe["props"]["data-width"]["value"], "40", "{probe}");
    let entries: Vec<&Value> = probe["style"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| {
            entry["property"] == "scrollbarWidth" && entry["value"]["kind"] == "unresolved"
        })
        .collect();
    assert_eq!(entries.len(), 1, "{probe}");
    assert!(
        entries[0]["value"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("@supports")),
        "{entries:?}"
    );
}

/// CSS Scrollbars 1 §3 and CSS Overflow 3 §5.1: the scroll-indicator thickness applies
/// to scroll containers only. Undecided `@supports` evidence on inline elements folded
/// into an ancestor's inline content cannot change any box geometry, so siblings in the
/// same flow must stay fully proven.
#[test]
fn undecided_scrollbar_evidence_on_folded_inline_keeps_flow_siblings_proven() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (display: unlisted){*{scrollbar-width:thin;scrollbar-color:#444 transparent}} body{margin:0} widget-host{display:inline} .inner-block{display:block;width:50px;height:20px} .row{display:flex;width:320px;height:40px}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
const host = document.createElement('widget-host');
const inner = document.createElement('div');
inner.className = 'inner-block';
host.appendChild(inner);
root.appendChild(host);
const row = document.createElement('div');
row.className = 'row';
root.appendChild(row);
const rect = row.getBoundingClientRect();
if (Number.isFinite(rect.width) && Number.isFinite(rect.height)) {
  row.setAttribute('data-box', String(rect.width) + 'x' + String(rect.height));
}
"#,
    );
    let out = directory.path().join("folded-inline.json");
    let report = directory.path().join("folded-inline-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
    let read = &evidence["measurementReads"]["reads"][0];
    assert_eq!(read["api"], "getBoundingClientRect");
    assert_eq!(read["status"], "known", "{read}");

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let row = find_element_by_class(&root, "row").expect("row");
    assert_eq!(row["props"]["data-box"]["value"], "320x40", "{row}");
}

/// Inherited undecided scroll-indicator evidence: `scrollbar-color` inherits per CSS
/// Scrollbars 1 §2 but is paint-only, and `scrollbar-width` reserves space in scroll
/// containers only. Neither can change the geometry of non-scroll-container descendants.
#[test]
fn undecided_inherited_scrollbar_evidence_keeps_descendant_reads_proven() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (display: unlisted){html{scrollbar-width:thin;scrollbar-color:#444 transparent}} body{margin:0} .probe{width:40px;height:10px;display:block}';
document.head.appendChild(sheet);
const probe = document.createElement('main');
probe.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
probe.className = 'probe';
document.body.appendChild(probe);
const width = probe.offsetWidth;
if (Number.isFinite(width)) probe.setAttribute('data-width', String(width));
"#,
    );
    let out = directory.path().join("inherited-scrollbar.json");
    let report = directory.path().join("inherited-scrollbar-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
    let read = &evidence["measurementReads"]["reads"][0];
    assert_eq!(read["api"], "offsetWidth");
    assert_eq!(read["status"], "known", "{read}");
    assert_eq!(read["answer"], 40.0, "{read}");
}

/// The same undecided thickness evidence on a proven scroll container must stay honest:
/// the classic-scrollbar reservation is genuinely undecided there, so content-box reads
/// in the inline axis cannot be proven while the outer border box stays proven.
#[test]
fn undecided_scrollbar_evidence_on_scroll_container_keeps_outer_box_proven() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (display: unlisted){.scroller{scrollbar-width:thin}} body{margin:0} .scroller{width:200px;height:100px;overflow:auto;display:block} .after{width:50px;height:10px;display:block}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
const scroller = document.createElement('div');
scroller.className = 'scroller';
root.appendChild(scroller);
const after = document.createElement('div');
after.className = 'after';
root.appendChild(after);
const rect = scroller.getBoundingClientRect();
const afterRect = after.getBoundingClientRect();
if (Number.isFinite(rect.width) && Number.isFinite(afterRect.y)) {
  root.setAttribute('data-box', String(rect.width) + '/' + String(afterRect.y));
}
"#,
    );
    let out = directory.path().join("scroll-container.json");
    let report = directory.path().join("scroll-container-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    let reads = evidence["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    let border_box = reads
        .iter()
        .find(|read| read["api"] == "getBoundingClientRect")
        .expect("border box read");
    assert_eq!(border_box["status"], "known", "{border_box}");
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
}

/// Regression test: an undecided `scrollbar-width` winner (here inside an unsupported
/// `@supports` at-rule) on elements that are not scroll containers must never enter
/// layout unknowns. Even without a proven scroll-indicator environment, an
/// `overflow: visible` element cannot reserve scrollbar or gutter space, so its layout
/// and `getBoundingClientRect` stay fully proven.
#[test]
fn undecided_scrollbar_width_on_non_scroll_containers_never_blocks_layout() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '@supports (display: unlisted){*{scrollbar-width:thin}} .probe{display:block;overflow:visible;width:40px;height:10px}';
document.head.appendChild(sheet);
const probe = document.createElement('main');
probe.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
probe.className = 'probe';
document.body.appendChild(probe);
const rect = probe.getBoundingClientRect();
probe.setAttribute('data-rect', [rect.x, rect.y, rect.width, rect.height].join(','));
"#,
    );
    set_fixture_scrollbar_of_unknown_thickness(directory.path());
    let out = directory.path().join("undecided-visible.json");
    let report = directory.path().join("undecided-visible-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    assert_eq!(
        evidence["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        evidence["measurementReads"]
    );
    let reads = evidence["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert!(!reads.is_empty(), "{evidence}");
    for read in reads {
        assert_eq!(read["status"], "known", "{read}");
    }
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(probe["props"]["data-rect"]["value"], "8,8,40,10", "{probe}");
    // The undecided winner stays visible as modeled evidence; it just never blocks layout.
    assert!(
        probe["style"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|entry| entry["property"] == "scrollbarWidth"
                && entry["value"]["kind"] == "unresolved"),
        "{probe}"
    );
}

/// Regression test: without a proven thickness of the scroll bars, a scroll container's
/// unproven classic-scrollbar space is scoped to the content-box measurements of the
/// uncertain axis. The container's own outer border box and its siblings never depend
/// on that space, so they stay proven; `clientWidth`/`clientHeight` stay honestly
/// unknown exactly on the uncertain axes.
#[test]
fn unproven_scrollbar_environment_scopes_to_content_box_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = '.pane{box-sizing:border-box;display:block;width:160px;height:80px;border:2px solid black;margin:4px} .hiddenx{overflow-x:hidden} .auto{overflow:auto} .sibling{display:block;width:50px;height:20px}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
for (const name of ['hiddenx', 'auto']) {
  const pane = document.createElement('div');
  pane.className = 'pane ' + name;
  root.appendChild(pane);
  const sibling = document.createElement('div');
  sibling.className = 'sibling';
  root.appendChild(sibling);
}
const reads = [];
for (const pane of root.querySelectorAll('.pane')) {
  const rect = pane.getBoundingClientRect();
  reads.push([pane.offsetWidth, pane.offsetHeight, rect.width, rect.height, pane.clientWidth, pane.clientHeight].join(','));
}
reads.push([...root.querySelectorAll('.sibling')].map((sibling) => {
  const rect = sibling.getBoundingClientRect();
  return [sibling.offsetWidth, rect.width].join(',');
}).join('|'));
root.dataset.reads = reads.join(';');
"#,
    );
    set_fixture_scrollbar_of_unknown_thickness(directory.path());
    let out = directory.path().join("scoped-scrollbar.json");
    let report = directory.path().join("scoped-scrollbar-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let evidence = report_json(&report);
    let reads = evidence["measurementReads"]["reads"]
        .as_array()
        .expect("reads")
        .clone();
    let by_api = |api: &str, index: usize| {
        reads
            .iter()
            .filter(|read| read["api"] == api)
            .nth(index)
            .cloned()
            .unwrap_or_else(|| panic!("missing {api} read {index}: {reads:?}"))
    };
    // Outer border-box measurements of both panes and both siblings are proven.
    for index in 0..2 {
        for api in ["offsetWidth", "offsetHeight", "getBoundingClientRect"] {
            assert_eq!(
                by_api(api, index)["status"],
                "known",
                "{api} read {index}: {}",
                by_api(api, index)
            );
        }
    }
    // overflow-x:hidden converts overflow-y to auto; only the vertical scroll
    // indicator can consume inline content-box space, so clientWidth is unknown while
    // clientHeight is still proven.
    let hidden_client_width = by_api("clientWidth", 0);
    assert_eq!(
        hidden_client_width["status"], "unknown",
        "{hidden_client_width}"
    );
    let hidden_client_height = by_api("clientHeight", 0);
    assert_eq!(
        hidden_client_height["status"], "known",
        "{hidden_client_height}"
    );
    // overflow:auto leaves both axes uncertain.
    let auto_client_width = by_api("clientWidth", 1);
    assert_eq!(
        auto_client_width["status"], "unknown",
        "{auto_client_width}"
    );
    let auto_client_height = by_api("clientHeight", 1);
    assert_eq!(
        auto_client_height["status"], "unknown",
        "{auto_client_height}"
    );

    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-reads"]["value"],
        "160,80,160,80,NaN,76;160,80,160,80,NaN,NaN;50,50|50,50",
        "{}",
        evidence["measurementReads"]
    );
}

#[test]
fn proven_classic_scrollbar_environment_drives_layout_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet=document.createElement('style');
sheet.textContent='.pane{box-sizing:border-box;display:block;width:160px;height:80px;border:2px solid black;overflow-x:hidden;overflow-y:scroll;scrollbar-gutter:stable;contain:content}.both{scrollbar-gutter:stable both-edges}.thin{scrollbar-width:thin}.none{scrollbar-width:none}';
document.head.appendChild(sheet);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
for (const name of ['single','both','thin','none']) {
  const pane=document.createElement('div');
  pane.className=name==='single'?'pane':'pane '+name;
  root.appendChild(pane);
}
root.dataset.reads=[...root.children].map(pane=>[pane.clientWidth,pane.clientLeft,pane.clientHeight].join(',')).join('|');
"#,
    );
    set_fixture_scrollbar_environment(
        directory.path(),
        serde_json::json!({"type":"classic","autoThickness":15,"thinThickness":11}),
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let main = find_element_by_tag(&root, "main").expect("main");
    assert_eq!(
        main["props"]["data-reads"]["value"],
        "141,2,76|126,17,76|145,2,76|156,2,76",
        "{}",
        report_json(&report)["measurementReads"]
    );
}
