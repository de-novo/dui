//! Reads the layout cannot prove, and what they leave unverified.

use crate::expanded::{
    collect_elements, expanded_root, find_element_by_class, find_element_by_tag, report_json,
    style_entries, style_length_px,
};
use crate::fixture::{run_execute_with_report, write_fixture};
use crate::runtime_fixture::overflow_switch_script;
use serde_json::Value;
use std::fs;

#[test]
fn unknown_measurement_is_nan_and_marks_the_element_unresolved() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const box = document.createElement('div');
box.style.width = '100px';
box.style.height = '10px';
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.appendChild(box);
document.body.appendChild(root);
box.setAttribute('data-measured', String(box.offsetLeft));
"#,
    );
    let out = directory.path().join("unknown-measurement.json");
    let report = directory.path().join("unknown-measurement-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(expanded.contains("data-dui-measurement"), "{expanded}");
    assert!(expanded.contains("unresolved"), "{expanded}");
    assert!(expanded.contains("NaN"), "{expanded}");
    assert!(
        !expanded.contains("unresolved runtime measurement evidence"),
        "{expanded}"
    );
    assert!(!expanded.contains("\"closed\": false"), "{expanded}");
    assert!(
        !expanded.contains("\\\"0\\\"\n      },\n      \"kind\": \"literal\""),
        "{expanded}"
    );
    let report = report_json(&report);
    assert!(
        report["layoutBridge"].to_string().contains("offsetLeft"),
        "{}",
        report["layoutBridge"]
    );
    assert!(
        report["layoutBridge"].to_string().contains("unknown"),
        "{}",
        report["layoutBridge"]
    );
}

#[test]
fn unknown_layout_read_makes_the_settled_screen_unverified() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &overflow_switch_script("cell.offsetWidth < cell.scrollWidth"),
    );
    let out = directory.path().join("layout-taint.json");
    let report = directory.path().join("layout-taint-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let report = report_json(&report);
    let answers = &report["measurementReads"]["nonFiniteAnswers"];
    assert!(
        answers["count"].as_u64().is_some_and(|count| count >= 1),
        "{answers}"
    );
    assert_eq!(answers["first"]["api"], "scrollWidth", "{answers}");
    assert!(
        answers["first"]["xpath"]
            .as_str()
            .is_some_and(|xpath| xpath.ends_with("/main[1]/div[1]")),
        "{answers}"
    );

    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    assert!(
        model["diagnostics"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|diagnostic| diagnostic["code"] == "layout-read-unknown"
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("scrollWidth"))),
        "{}",
        model["diagnostics"]
    );
    assert_eq!(
        response["execution"]["verification"]["status"], "unverified",
        "{response}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let mut elements = Vec::new();
    collect_elements(&root, &mut elements);
    assert!(!elements.is_empty());
    for element in &elements {
        assert_eq!(
            element["props"]["data-dui-layout-read"]["value"], "unknown",
            "every settled element is tainted: {element}"
        );
    }
    // The screen is unverified, not unresolved: the observed declarations stay as decided, so
    // the executed screen is still drawn styled. The NaN branch kept the plain cell.
    let cell = find_element_by_class(&root, "cell").expect("NaN branch keeps the plain cell");
    let padding = style_entries(cell, "paddingStart")
        .into_iter()
        .find_map(style_length_px);
    assert_eq!(padding, Some(12.0), "{cell}");
    assert!(
        !serde_json::to_string(&root)
            .expect("root json")
            .contains("layout read unknown"),
        "no declaration is rewritten: {root}"
    );
    let status = find_element_by_class(&root, "status").expect("status line");
    assert!(!style_entries(status, "marginTop").is_empty(), "{status}");
}

#[test]
fn settled_grid_preview_keeps_the_unknown_read_and_independent_unicode_styles() {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = overflow_switch_script("cell.offsetWidth < cell.scrollWidth")
        + r#"
const first = document.createElement('style');
first.textContent = Array.from({ length: 96 }, (_, i) => '.ͼ' + i + '.item{color:red}').join('\n');
document.head.prepend(first);
const sheet = document.createElement('style');
sheet.textContent = '.panel{display:flex;overflow:hidden}.toolbar{display:grid;grid-template-columns:1fr var(--track, auto) 1fr}';
document.head.appendChild(sheet);
const panel = document.createElement('section');
panel.className = 'panel';
const toolbar = document.createElement('aside');
toolbar.className = 'toolbar';
toolbar.style.setProperty('--track', cell.scrollWidth + 'px');
toolbar.innerHTML = '<span>A</span><span>B</span><span>C</span>';
panel.appendChild(toolbar);
root.appendChild(panel);
"#;
    write_fixture(directory.path(), &script);
    let out = directory.path().join("preview.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let panel = find_element_by_class(&root, "panel").expect("panel");
    assert_eq!(style_entries(panel, "display")[0]["value"]["value"], "flex");
    let toolbar = find_element_by_class(&root, "toolbar").expect("toolbar");
    let columns = &style_entries(toolbar, "gridTemplateColumns")[0]["value"];
    assert_eq!(columns["kind"], "unresolved");
    assert_eq!(columns["text"], "1fr NaNpx 1fr");
    assert_eq!(
        columns["refinement"]["tracks"],
        serde_json::json!([{"fr":1},"auto",{"fr":1}])
    );
    assert_eq!(toolbar["props"]["style"]["value"]["--track"], "NaNpx");
}

#[test]
fn finite_layout_reads_leave_the_settled_document_untainted() {
    let directory = tempfile::tempdir().expect("tempdir");
    // Same component, but the branch reads only a box the layout bridge proves.
    write_fixture(
        directory.path(),
        &overflow_switch_script("cell.getBoundingClientRect().width > 1000"),
    );
    let out = directory.path().join("layout-known.json");
    let report = directory.path().join("layout-known-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(!expanded.contains("data-dui-layout-read"), "{expanded}");
    assert!(!expanded.contains("layout-read-unknown"), "{expanded}");
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let cell = find_element_by_class(&root, "cell").expect("plain cell");
    let padding = style_entries(cell, "paddingStart")
        .into_iter()
        .find_map(style_length_px);
    assert_eq!(padding, Some(12.0), "{cell}");
}

#[test]
fn unknown_stylesheet_property_names_do_not_make_layout_reads_unknown() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const status = document.createElement('p');
const clip = document.createElement('div');
clip.className = 'clip';
const wide = document.createElement('div');
wide.className = 'wide';
clip.appendChild(wide);
root.append(status, clip);
document.body.appendChild(root);
if (clip.offsetWidth < clip.scrollWidth) status.setAttribute('data-overflow', 'yes');
"#,
    );
    fs::write(
        directory.path().join("project/dist/index.html"),
        r#"<!doctype html><html><head><title>fixture</title><style>.clip { width: 40px; height: 10px; overflow: hidden; webkit-user-select: none; -moz-user-select: none; definitely-unknown-fixture-property: 1; -webkit-user-select: none; --fixture-custom: 1; cursor: pointer; } .wide { width: 120px; height: 10px; }</style></head><body><div id="root"></div><script type="module" src="/assets/index.js"></script></body></html>"#,
    )
    .expect("client shell with initial stylesheet");
    let out = directory.path().join("unknown-properties.json");
    let report = directory.path().join("unknown-properties-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let status = find_element_by_tag(&root, "p").expect("status");
    assert_eq!(status["props"]["data-overflow"]["value"], "yes", "{status}");
    let clip = find_element_by_class(&root, "clip").expect("clip");
    let unmodeled: Vec<&str> = clip["unmodeledStyle"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry["cssProperty"].as_str())
        .collect();
    assert!(
        unmodeled.contains(&"user-select"),
        "accepted prefixed names remain cascade evidence under their standard name: {clip}"
    );
    assert!(
        unmodeled.contains(&"cursor"),
        "valid unmodeled standard properties remain evidence: {clip}"
    );
    for dropped in [
        "webkit-user-select",
        "-moz-user-select",
        "definitely-unknown-fixture-property",
    ] {
        assert!(
            !unmodeled.contains(&dropped),
            "{dropped} must drop at parse time: {clip}"
        );
    }
}

/// Neutral fixture for #943: a clipping container measures `offsetWidth < scrollWidth` and
/// branches. Its overflow comes from a box, so the layout bridge proves every value the
/// branch reads; paint-only values the cascade cannot resolve (custom-property colors) do not
/// make a box unproven. The values are what Chrome reports for the same markup.
#[test]
fn proven_overflow_branch_matches_the_reference_engine() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.frame { position: relative; padding-left: 5px; scrollbar-width: thin; -webkit-backdrop-filter: blur(var(--missing-blur)); border-color: var(--missing-border); color: var(--missing-fg); } .clip { width: 40px; height: 10px; overflow: hidden; margin-left: 7px; border-left: 2px solid; border-color: var(--missing-border); } .wide { width: 120px; height: 10px; } .status { height: 4px; } .gone { display: none; width: 50px; height: 5px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.className = 'frame';
const status = document.createElement('p');
status.className = 'status';
const clip = document.createElement('div');
clip.className = 'clip';
const wide = document.createElement('div');
wide.className = 'wide';
clip.appendChild(wide);
const gone = document.createElement('section');
gone.className = 'gone';
root.append(status, clip, gone);
document.body.appendChild(root);
clip.setAttribute('data-metrics', [clip.offsetWidth, clip.clientWidth, clip.scrollWidth, clip.offsetLeft, clip.clientLeft, status.getBoundingClientRect().height].join(','));
gone.setAttribute('data-metrics', [gone.getBoundingClientRect().width, gone.offsetWidth, gone.getClientRects().length].join(','));
if (clip.offsetWidth < clip.scrollWidth) status.setAttribute('data-overflow', 'yes');
new ResizeObserver((entries) => {
  const rect = entries[0].contentRect;
  root.setAttribute('data-content-origin', [rect.x, rect.y].join(','));
}).observe(root);
"#,
    );
    let out = directory.path().join("proven-overflow.json");
    let report = directory.path().join("proven-overflow-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    assert!(
        response["execution"]["verification"].is_null(),
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let clip = find_element_by_class(&root, "clip").expect("clip");
    // offsetWidth 40 + 2px border, clientWidth 40, scrollWidth from the 120px child,
    // offsetLeft from the positioned frame's padding edge (5px padding + 7px margin).
    assert_eq!(
        clip["props"]["data-metrics"]["value"], "42,40,120,12,2,4",
        "{clip}"
    );
    let gone = find_element_by_class(&root, "gone").expect("hidden section");
    assert_eq!(gone["props"]["data-metrics"]["value"], "0,0,0", "{gone}");
    let status = find_element_by_class(&root, "status").expect("status");
    assert_eq!(status["props"]["data-overflow"]["value"], "yes", "{status}");
    let frame = find_element_by_class(&root, "frame").expect("frame");
    assert_eq!(
        frame["props"]["data-content-origin"]["value"], "5,0",
        "{frame}"
    );
}

/// The same branch on a box whose geometry the layout cannot prove (an unmodeled property
/// that can change layout) still answers NaN and leaves the screen unverified.
#[test]
fn unprovable_box_stays_nan_and_the_screen_unverified() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.clip { width: 40px; height: 10px; overflow: hidden; content-visibility: auto; } .wide { width: 120px; height: 10px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const status = document.createElement('p');
const clip = document.createElement('div');
clip.className = 'clip';
const wide = document.createElement('div');
wide.className = 'wide';
clip.appendChild(wide);
root.append(status, clip);
document.body.appendChild(root);
if (clip.offsetWidth < clip.scrollWidth) status.setAttribute('data-overflow', 'yes');
"#,
    );
    let out = directory.path().join("unprovable.json");
    let report = directory.path().join("unprovable-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let report = report_json(&report);
    let answers = &report["measurementReads"]["nonFiniteAnswers"];
    assert_eq!(answers["first"]["api"], "offsetWidth", "{answers}");
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(!expanded.contains("data-overflow"), "{expanded}");
}

#[test]
fn scroll_metrics_exclude_only_proven_clipped_or_viewport_fixed_content() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '* { backface-visibility:hidden; -webkit-backface-visibility:hidden; } .port { position:relative; width:100px; height:40px; overflow:auto; } .layer { width:20px; height:10px; } .clip { overflow:hidden; } .positioned { position:relative; } .fixed { position:fixed; left:1000px; top:0; width:20px; height:10px; } .absolute { position:absolute; left:1000px; top:0; width:20px; height:10px; } .transform { transform:translateZ(0); }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
for (const [portClass, layerClass, content] of [
    ['', 'clip positioned', 'text'],
    ['', 'clip', 'text'],
    ['', '', 'fixed'],
    ['transform', '', 'fixed'],
    ['', '', 'text'],
    ['', 'clip', 'absolute'],
    ['', 'clip positioned', 'absolute'],
    ['', 'clip positioned', 'break'],
    ['', '', 'break'],
]) {
    const port = document.createElement('div');
    port.className = 'port ' + portClass;
    const layer = document.createElement('div');
    layer.className = 'layer ' + layerClass;
    const item = document.createElement('div');
    if (content === 'break') item.appendChild(document.createElement('br'));
    else if (content === 'text') item.textContent = 'unmeasured text beyond the clip';
    else item.className = content;
    layer.appendChild(item);
    port.appendChild(layer);
    root.appendChild(port);
}
for (const port of root.children) void port.scrollWidth;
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
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads")
        .iter()
        .filter(|r| r["api"] == "scrollWidth")
        .collect::<Vec<_>>();
    assert_eq!(reads.len(), 9, "{reads:?}");
    for (read, known) in reads
        .iter()
        .zip([true, true, true, false, false, false, true, true, false])
    {
        if known {
            assert_eq!(read["answer"], 100, "{reads:?}");
        } else {
            assert_eq!(read["status"], "unknown", "{reads:?}");
            assert_eq!(read["metricUnavailable"], true, "{reads:?}");
        }
    }
}

/// Layout is not local: a box whose own styles are all proven still moves when an earlier
/// sibling's size is unknown. The unknown taints its whole layout scope, so a read of the
/// later box answers NaN. An unknown inside an absolutely positioned subtree changes no box
/// outside it, so the same read stays answered when the unknown moves there.
#[test]
fn unknown_box_taints_its_layout_scope_but_not_outside_an_out_of_flow_subtree() {
    let script = |unknown_class: &str| {
        format!(
            r#"
const style = document.createElement('style');
style.textContent = '.frame {{ position: relative; }} .unknown {{ width: 40px; height: 10px; content-visibility: auto; }} .layer {{ position: absolute; top: 0; left: 0; width: 30px; height: 30px; }} .probe {{ width: 20px; height: 6px; }} .plain {{ font-feature-settings: "tnum"; transform: translateX(var(--missing-shift)); }}';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.className = 'frame';
const layer = document.createElement('div');
layer.className = 'layer';
const first = document.createElement('div');
first.className = '{unknown_class}';
const inner = document.createElement('div');
inner.className = 'unknown';
layer.appendChild(inner);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(layer, first, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (top === top) probe.setAttribute('data-top', String(probe.offsetTop));
"#
        )
    };
    // The earlier in-flow sibling carries the unknown: the probe's position is not proven.
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &script("unknown"));
    let out = directory.path().join("tainted.json");
    let report = directory.path().join("tainted-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    let answers = &report["measurementReads"]["nonFiniteAnswers"];
    assert_eq!(
        answers["first"]["api"], "getBoundingClientRect",
        "{answers}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(!expanded.contains("data-top"), "{expanded}");

    // Only the absolutely positioned layer holds a layout unknown: the probe is answered,
    // and its offsetTop is what Chrome reports (the empty sibling above it has no height).
    // The sibling's font-feature-settings only changes text advances, and its unresolved
    // transform only moves its own subtree, so neither taints the probe.
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &script("plain"));
    let out = directory.path().join("isolated.json");
    let report = directory.path().join("isolated-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(probe["props"]["data-top"]["value"], "0", "{probe}");
}
