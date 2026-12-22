//! Reads in block, inline, flex and table layout.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::{
    expanded_root, find_element_by_class, find_element_by_tag, report_json, style_entries,
};
use crate::fixture::{run_execute_with_report, write_fixture};
use serde_json::Value;
use std::fs;

/// Inline-level replaced boxes use the bottom margin edge as their baseline (CSS 2.1
/// §10.8.1), and their horizontal margins take space in the line. Geometry measured in
/// Chrome: svg (7,4,16,16), probe top 34 with margin 4px 5px 6px 7px. The deterministic
/// measurer's strut descent makes the same structural line 33px tall.
#[test]
fn inline_replaced_margins_use_bottom_margin_edge_baseline() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'body { margin: 0; font: 16px/24px sans-serif; } svg { width: 16px; height: 16px; } .m { margin: 4px 5px 6px 7px; } .probe { height: 2px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const line = document.createElement('div');
const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
svg.setAttribute('viewBox', '0 0 16 16');
svg.setAttribute('class', 'm');
const rect = document.createElementNS('http://www.w3.org/2000/svg', 'rect');
rect.setAttribute('width', '16');
rect.setAttribute('height', '16');
svg.appendChild(rect);
line.appendChild(svg);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(line, probe);
document.body.appendChild(root);
const svgRect = svg.getBoundingClientRect();
const probeRect = probe.getBoundingClientRect();
if (Number.isFinite(svgRect.x)) svg.setAttribute('data-x', String(svgRect.x));
if (Number.isFinite(svgRect.y)) svg.setAttribute('data-y', String(svgRect.y));
if (Number.isFinite(probeRect.y)) probe.setAttribute('data-y', String(probeRect.y));
"#,
    );
    let out = directory.path().join("replaced-margin.json");
    let report = directory.path().join("replaced-margin-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let svg = find_element_by_class(&root, "m").expect("svg");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(svg["props"]["data-x"]["value"], "7", "{svg}");
    assert_eq!(svg["props"]["data-y"]["value"], "4", "{svg}");
    assert_eq!(probe["props"]["data-y"]["value"], "33", "{probe}");
}

/// A direct-child replaced float at the start of an atomic inline box is out of flow.
/// When its negative margin keeps it inside the box's padding, it does not consume inline
/// width or shift the following label (CSS 2.1 §9.5 and §10.6.7). Geometry measured in
/// Chrome: input (0,4,16,16), label x 24, probe top 26.
#[test]
fn negative_margin_float_inside_atomic_inline_is_extracted_without_shifting_label() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'body { margin: 0; font: 16px/24px sans-serif; } .check { display: inline-block; padding-left: 24px; min-height: 24px; margin-bottom: 2px; box-sizing: border-box; } .in { display: inline-block; float: left; margin: 4px 0 0 -24px; width: 16px; height: 16px; padding: 0; border: 0; appearance: none; } .lab { display: inline-block; } .probe { height: 6px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const check = document.createElement('div');
check.className = 'check';
const input = document.createElement('input');
input.type = 'checkbox';
input.className = 'in';
const label = document.createElement('label');
label.className = 'lab';
label.textContent = 'Label';
check.append(input, label);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(check, probe);
document.body.appendChild(root);
const inputRect = input.getBoundingClientRect();
const labelRect = label.getBoundingClientRect();
const probeRect = probe.getBoundingClientRect();
if (Number.isFinite(inputRect.x)) input.setAttribute('data-x', String(inputRect.x));
if (Number.isFinite(inputRect.y)) input.setAttribute('data-y', String(inputRect.y));
if (Number.isFinite(labelRect.x)) label.setAttribute('data-x', String(labelRect.x));
if (Number.isFinite(probeRect.y)) probe.setAttribute('data-y', String(probeRect.y));
"#,
    );
    let out = directory.path().join("float-inline-atomic.json");
    let report = directory.path().join("float-inline-atomic-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let input = find_element_by_class(&root, "in").expect("input");
    let label = find_element_by_class(&root, "lab").expect("label");
    let probe = find_element_by_class(&root, "probe").expect("probe");
    assert_eq!(input["props"]["data-x"]["value"], "0", "{input}");
    assert_eq!(input["props"]["data-y"]["value"], "4", "{input}");
    assert_eq!(label["props"]["data-x"]["value"], "24", "{label}");
    assert_eq!(probe["props"]["data-y"]["value"], "26", "{probe}");
}

/// An empty absolutely stretched grid container has a definite size independent of its
/// tracks. With no grid items, even an undecomposed grid-template cannot affect layout.
#[test]
fn empty_stretched_grid_overlay_does_not_taint_container_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'body { margin: 0; } :root { --tracks: ". trailing" 1fr "leading ." auto / 1fr auto; } .scroller { position: relative; width: 100px; } .content { height: 10px; } .tracks { position: absolute; inset: 0; display: grid; grid-template: var(--tracks); }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const scroller = document.createElement('div');
scroller.className = 'scroller';
const content = document.createElement('div');
content.className = 'content';
const tracks = document.createElement('div');
tracks.className = 'tracks';
scroller.append(content, tracks);
root.appendChild(scroller);
document.body.appendChild(root);
if (tracks.clientWidth === tracks.clientWidth) {
  tracks.setAttribute('data-client-width', String(tracks.clientWidth));
}
"#,
    );
    let out = directory.path().join("empty-grid-overlay.json");
    let report = directory.path().join("empty-grid-overlay-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let tracks = find_element_by_class(&root, "tracks").expect("tracks");
    assert_eq!(
        tracks["props"]["data-client-width"]["value"], "100",
        "{tracks}"
    );
}

/// `display: contents` removes only the wrapper box. Its children remain in the parent's
/// formatting context and move later siblings exactly as Chrome lays them out.
#[test]
fn display_contents_children_layout_and_move_later_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = 'body { margin: 0; } .wrapper { display: contents; width: 300px; height: 40px; } .child { width: 20px; height: 10px; } .probe { width: 20px; height: 6px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const wrapper = document.createElement('div');
wrapper.className = 'wrapper';
const child = document.createElement('div');
child.className = 'child';
wrapper.appendChild(child);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(wrapper, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (top === top) probe.setAttribute('data-top', String(top));
"#,
    );
    let out = directory.path().join("display-contents.json");
    let report = directory.path().join("display-contents-report.json");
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
    assert_eq!(probe["props"]["data-top"]["value"], "10", "{probe}");
}

/// Closed select controls measure their option labels without making those labels ordinary
/// wrappable document text. An inherited break-word declaration therefore has no line-break
/// effect inside the control, even when the longest option is wider than the control.
#[test]
fn break_word_before_fixed_width_select_does_not_taint_later_reads() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.card { width: 80px; overflow-wrap: break-word; } select { width: 40px; } .probe { width: 20px; height: 6px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const card = document.createElement('div');
card.className = 'card';
const control = document.createElement('select');
const option = document.createElement('option');
option.textContent = 'supercalifragilisticexpialidocious';
control.appendChild(option);
card.appendChild(control);
const probe = document.createElement('div');
probe.className = 'probe';
root.append(card, probe);
document.body.appendChild(root);
const top = probe.getBoundingClientRect().top;
if (top === top) probe.setAttribute('data-top', String(top));
"#,
    );
    let out = directory.path().join("select-overflow-wrap.json");
    let report = directory.path().join("select-overflow-wrap-report.json");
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
    assert!(
        probe["props"]["data-top"]["value"].as_str().is_some(),
        "{probe}"
    );
}

/// Flex items are interdependent in both directions: even a later item's unknown size can
/// change the container's sizing and distribution of an earlier item.
#[test]
fn later_flex_item_unknown_still_taints_an_earlier_item_read() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.frame { display: flex; } .probe { width: 20px; height: 6px; } .unknown { width: 30px; height: 8px; content-visibility: auto; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const frame = document.createElement('div');
frame.className = 'frame';
const probe = document.createElement('div');
probe.className = 'probe';
const unknown = document.createElement('div');
unknown.className = 'unknown';
frame.append(probe, unknown);
root.appendChild(frame);
document.body.appendChild(root);
if (probe.getBoundingClientRect().left === probe.getBoundingClientRect().left) {
  probe.setAttribute('data-left', String(probe.getBoundingClientRect().left));
}
"#,
    );
    let out = directory.path().join("flex-tainted.json");
    let report = directory.path().join("flex-tainted-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    assert!(
        report["measurementReads"]["nonFiniteAnswers"]["count"]
            .as_u64()
            .is_some_and(|count| count >= 1),
        "{}",
        report["measurementReads"]
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "layout-read-unknown",
        "{response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(!expanded.contains("data-left"), "{expanded}");
}

#[test]
fn named_areas_position_grid_items_across_explicit_tracks() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = 'html,body{margin:0;padding:0} main{display:grid;width:180px;grid-template-columns:40px 1fr;grid-template-rows:30px 50px;grid-template-areas:"rail banner" "rail content"} aside{grid-area:rail} header{grid-area:banner} section{grid-area:content}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.className = 'host';
root.innerHTML = '<section></section> <aside></aside><header></header>';
document.body.appendChild(root);
const content = root.querySelector('section').getBoundingClientRect();
const rail = root.querySelector('aside').getBoundingClientRect();
root.dataset.probe = [content.x,content.y,content.width,content.height,rail.width,rail.height].join(',');
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = find_element_by_class(&root, "host").expect("host");
    assert_eq!(host["props"]["data-probe"]["value"], "40,30,140,50,40,80");
}

#[test]
fn inherited_dimensions_use_parent_font_and_preserve_auto_height() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = 'html,body{margin:0;padding:0} main{font-size:20px;width:8em} section{font-size:10px;width:inherit;height:inherit} p{margin:0;height:24px}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.className = 'host';
root.innerHTML = '<section><p></p></section>';
document.body.appendChild(root);
const child = root.querySelector('section');
root.dataset.probe = [child.offsetWidth, child.offsetHeight,root.offsetWidth].join(',');
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = find_element_by_class(&root, "host").expect("host");
    assert_eq!(host["props"]["data-probe"]["value"], "160,24,160");
}

#[test]
fn inherited_spacing_from_an_undeclared_parent_unblocks_nested_geometry() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = 'html,body{margin:0;padding:0} main{display:flex;flex-direction:column;width:180px} section{display:flex;flex-direction:column;margin-bottom:inherit;padding-left:inherit} p{margin:0;margin-bottom:inherit;padding-left:inherit;width:100px;height:24px} aside{height:14px}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.className = 'host';
root.innerHTML = '<section><p></p><aside></aside></section>';
document.body.appendChild(root);
const p = root.querySelector('p');
const next = root.querySelector('aside');
root.dataset.probe = [p.getBoundingClientRect().x,p.offsetWidth,next.getBoundingClientRect().y,root.clientHeight].join(',');
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = find_element_by_class(&root, "host").expect("host");
    assert_eq!(host["props"]["data-probe"]["value"], "0,100,24,38");
}

#[test]
fn split_inline_proofs_ignore_paint_only_outline_uncertainty() {
    // Regression coverage for the corpus vector: once outlines are modeled, cascade
    // uncertainty about them surfaces as unresolved values in element.style. Paint-only
    // evidence can never move or size a box (CSS Basic UI 4 section 5), so the split-inline
    // union proof must answer exactly as if the declaration were absent, while the same
    // uncertainty about a geometry-affecting property must still discard the proof.
    for (css, expected) in [
        // An unconditional unresolved paint-only winner. The y offset is the first empty
        // fragment's strut line: the inline is split around its block child exactly as in
        // a browser, and the union is the child rectangle shifted by that line.
        (".wrap{outline-style:auto}", "0,20,200,20"),
        // An undecided pseudo-class keeps the cascade
        // winner unproven, but every longhand stays paint-only.
        (
            ".wrap:fullscreen{outline-style:solid;outline-width:2px}",
            "0,20,200,20",
        ),
        // Chrome ignores the rule of another browser (Selectors 4 section 3.9).
        (".wrap:-moz-focusring{width:50px}", "0,20,200,20"),
        // Negative control: the same cascade uncertainty about a geometry-affecting
        // property must keep the read unproven.
        (".wrap:fullscreen{width:50px}", "NaN,NaN,NaN,NaN"),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let script = format!(
            r#"
const sheet = document.createElement('style');
sheet.textContent = 'html,body{{margin:0;padding:0}} main{{width:200px;line-height:20px}} div{{height:20px}} {css}';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.className = 'host';
const span = document.createElement('span');
span.className = 'wrap';
span.appendChild(document.createElement('div'));
root.appendChild(span);
document.body.appendChild(root);
const box = span.getBoundingClientRect();
root.dataset.probe = [box.x,box.y,box.width,box.height].join(',');
"#,
        );
        write_fixture(directory.path(), &script);
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let host = find_element_by_class(&root, "host").expect("host");
        assert_eq!(
            host["props"]["data-probe"]["value"],
            serde_json::json!(expected),
            "{css}"
        );
    }
}

#[test]
fn static_offsets_before_unresolved_table_require_an_independent_block_chain() {
    // With table-layout and border-spacing modeled, the fixed table is proven in
    // every case: its used width is the greatest of the width property, the
    // min-width and the column sum plus spacing (CSS 2.1 §17.5.2.1), matching the
    // reference browser. Cases that broke the static offset chain before only did
    // so because the unresolved table poisoned it; the chain itself is independent.
    for (body, main, spacing, expected) in [
        ("margin:0", "", 0, "19,13"),
        ("margin:0", "", 32, "19,13"),
        ("margin:8px", "", 32, "NaN,NaN"),
        ("margin:0", "position:relative", 32, "19,13"),
        ("margin:0", "overflow:auto", 32, "19,13"),
        ("margin:0", "display:flex", 32, "19,13"),
        ("margin:0", "display:inline-block", 0, "19,13"),
        ("margin:0", "display:inline-block", 32, "19,13"),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{{body}}}main{{display:block;padding:13px 19px;{main}}}
section{{width:100%;height:144px}}
table{{width:320px;table-layout:fixed;border-collapse:separate;border-spacing:{spacing}px;min-width:640px}}
td{{width:320px;height:40px;padding:0}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<section></section><table><tbody><tr><td></td><td></td></tr></tbody></table>';
const first = host.firstChild;
host.dataset.result = [first.offsetLeft,first.offsetTop].join(',');
host.dataset.table = String(host.lastChild.offsetWidth);
"#;
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, script, &[]);
        let path = root.join("report.json");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &out,
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let settled = report["html"].as_str().expect("html");
        assert!(
            settled.contains(&format!("data-result=\"{expected}\"")),
            "{body} {main} {spacing} {settled}"
        );
        let table_width = if spacing == 0 { "640" } else { "736" };
        assert!(
            settled.contains(&format!("data-table=\"{table_width}\"")),
            "{body} {main} {spacing} {settled}"
        );
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

#[test]
fn executed_screen_matches_inherited_device_sizes_and_clipped_icon_geometry() {
    let html = r#"<!doctype html><html><head><style>
body { margin: 0 }
main { --size: 16px; overflow: hidden; overflow: none; display: grid; grid-template-columns: calc(var(--size) + 8px) 1fr 3rem }
@media screen and (min-device-width: 1440px) { main { --size: 36px } }
@media screen and (min-device-width: 1921px) { main { --size: 38px } }
svg { width: var(--size); height: var(--size); overflow: hidden; stroke-linecap: round; stroke-linejoin: round }
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<svg viewBox="0 0 30 30"><path d="M0 0 L30 30"/></svg>';
const rect = host.firstChild.getBoundingClientRect();
host.dataset.result = [screen.width, screen.height,
  matchMedia('screen and (min-device-width: 1440px)').matches,
  matchMedia('(max-device-height: 919px)').matches,
  matchMedia('(device-height: 920px)').matches,
  matchMedia('(max-device-width: 399px), (device-width: 1440px)').matches,
  matchMedia('not screen and (max-device-height: 919px)').matches,
  rect.width, rect.height].join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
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
        document.contains(r#"data-result="1440,920,true,false,true,true,true,36,36""#),
        "{document} {}",
        report["layoutBridge"]
    );
    let expanded = expanded_root(&root.join("expanded.json"), "index.html#document");
    let main = find_element_by_tag(&expanded, "main").expect("main");
    let columns = &style_entries(main, "gridTemplateColumns")[0]["value"];
    assert_eq!(columns["kind"], "tracks");
    assert_eq!(columns["tracks"][0]["value"], 44.0);
    assert!(style_entries(main, "gridColumnMinimum").is_empty());
    assert_eq!(report["measurementReads"]["nonFiniteAnswers"]["count"], 0);
}

#[test]
fn intrinsic_fallback_needs_visibility_and_size_containment_evidence() {
    for (visibility, extra, expected) in [
        ("visible", "", "72,72"),
        ("auto", "", "NaN,NaN"),
        ("hidden", "", "160,72"),
        (
            "visible",
            "section{content-visibility:hidden!important}",
            "160,72",
        ),
        (
            "visible",
            "@media(min-width:200px){section{content-visibility:auto}}",
            "NaN,NaN",
        ),
        ("visible", "section{contain:size}", "160,72"),
        ("visible", "section{container-type:size}", "NaN,NaN"),
        (
            "visible",
            "section{contain-intrinsic-height:140px;contain:strict}",
            "140,72",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const sheet=document.createElement('style');
sheet.textContent='section{{width:200px;contain-intrinsic-size:auto 160px;content-visibility:{visibility}}}section div{{height:72px}}{extra}';
document.head.appendChild(sheet);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const box=document.createElement('section'),child=document.createElement('div');
child.textContent='Content';
box.appendChild(child);root.appendChild(box);document.body.appendChild(root);
root.dataset.measured=[box.offsetHeight,child.getBoundingClientRect().height].join(',');
"#
            ),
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
            main["props"]["data-measured"]["value"], expected,
            "{visibility} {extra}"
        );
        let section = find_element_by_tag(&root, "section").expect("section");
        for property in ["contentVisibility", "containedIntrinsicHeight"] {
            assert!(
                section["style"]
                    .as_array()
                    .expect("styles")
                    .iter()
                    .any(|s| s["property"] == property)
            );
        }
        let report = report_json(&report);
        let evidence = &report["layoutBridge"]["rounds"]
            .as_array()
            .expect("rounds")
            .last()
            .expect("round")["unresolvedMeasurementEvidence"];
        let examples = evidence
            .as_array()
            .expect("evidence")
            .iter()
            .filter_map(|row| row["blockingBoxes"].as_array())
            .flatten()
            .filter_map(|b| b.get("exampleContentVisibility"))
            .collect::<Vec<_>>();
        if visibility == "auto" || extra.contains("content-visibility:auto") {
            assert!(!examples.is_empty(), "{evidence}");
            assert!(examples.iter().all(|x| x["declared"] == "auto"
                && x["skipped"] == "unverified"
                && x["rememberedSize"] == "unverified"));
        } else {
            assert!(examples.is_empty(), "{examples:?}");
        }
    }
}

#[test]
fn zero_width_flex_text_does_not_expand_a_scroll_table() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet=document.createElement('style');
sheet.textContent='body{margin:0} main{display:block;width:240px;overflow:auto} .wrap{display:table;min-width:100%} .row{display:flex} .label{flex:none;width:36px} .item{width:0;flex:1 1 0%;overflow:hidden} .single{white-space:nowrap}';
document.head.appendChild(sheet);
function add(parent, tag, cls) {
  const n=document.createElement(tag);
  n.className=cls;
  parent.appendChild(n);
  return n;
}
const root=add(document.body,'main','root');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const boxes=[];
for (const mode of ['normal','single']) {
  const wrap=add(root,'div','wrap'), row=add(wrap,'div','row');
  add(row,'div','label');
  const item=add(row,'div','item '+mode);
  item.textContent='long word '.repeat(15);
  boxes.push(wrap,row,item);
}
root.dataset.widths=boxes.map(el=>el.getBoundingClientRect().width).join(',');
"#,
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
        main["props"]["data-widths"]["value"],
        "240,240,204,240,240,204",
        "{}",
        report_json(&report)["measurementReads"]
    );
}

#[test]
fn table_cell_probes_keep_flex_distribution_and_unknown_reads() {
    for (extra, expected) in [
        ("", "240,240,120,120,240"),
        (
            "content-visibility:auto;contain-intrinsic-size:auto 4rem",
            "NaN,NaN,NaN,NaN,NaN",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const sheet=document.createElement('style');
sheet.textContent='body{{margin:0}}main{{display:block;width:240px}}.table{{display:table;min-width:100%}}.row{{display:table-row}}.cell{{display:table-cell}}.flex{{display:flex}}.item{{width:0;flex:1 1 0%;overflow:hidden}}.first{{min-width:80px}}.extra{{{extra}}}';
document.head.appendChild(sheet);
function add(p,cls,tag='div') {{
  const n=document.createElement(tag);n.className=cls;p.appendChild(n);return n;
}}
const root=add(document.body,'root','main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const table=add(root,'table'),cell=add(add(table,'row'),'cell'),flex=add(cell,'flex');
const first=add(flex,'item first'),second=add(flex,'item');
first.textContent='First';second.textContent='Second';
add(cell,'extra').textContent='Details';
const blank=add(add(add(root,'table'),'row'),'cell');
add(blank,'empty');
root.dataset.widths=[table,cell,first,second,blank].map(el=>el.getBoundingClientRect().width).join(',');
"#
            ),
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
            main["props"]["data-widths"]["value"],
            expected,
            "{}",
            report_json(&report)["measurementReads"]
        );
    }
}

#[test]
fn text_wrap_keeps_overflow_pretty_and_inherited_breaks_unverified() {
    for (css, content, expected) in [
        ("text-wrap:balance", "Short heading", "40"),
        ("text-wrap:pretty", "Short heading", "40"),
        (
            "text-wrap:balance;width:42px",
            "Several words on several lines",
            "40",
        ),
        (
            "text-wrap:pretty;width:42px",
            "Several words on several lines",
            "40",
        ),
        (
            "white-space:nowrap!important;text-wrap:balance;width:42px",
            "Several words on one line",
            "40",
        ),
        (
            "white-space:nowrap;text-wrap:pretty;width:42px",
            "Several words on several lines",
            "40",
        ),
        ("text-wrap:balance", "A <span>nested</span> run", "NaN"),
        (
            "text-wrap:balance;white-space:nowrap",
            "<span style='white-space:normal'>Several words</span>",
            "40",
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style = document.createElement('style');
style.textContent='section{{display:block;font:16px/20px monospace;width:300px;{css}}}aside{{width:40px;height:20px}}';
document.head.append(style);
const main = document.body.appendChild(document.createElement('main'));
main.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
main.innerHTML = `<section>{content}</section><aside></aside>`;
main.dataset.width = main.lastChild.getBoundingClientRect().width;
"#
            ),
        );
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let data = report_json(&report);
        assert!(
            data["html"]
                .as_str()
                .expect("html")
                .contains(&format!("data-width=\"{expected}\"")),
            "{css} {content} {} {}",
            data["measurementReads"],
            data["layoutBridge"]["rounds"]
                .as_array()
                .expect("rounds")
                .last()
                .expect("round")["unresolvedMeasurementEvidence"]
        );
    }
}

#[test]
fn wrapping_lines_keep_independent_visibility_but_not_ambiguous_placement() {
    for (container, item, separator, proven) in [
        ("", "", "\\n  ", true),
        ("flex-wrap:wrap-reverse", "", " ", false),
        ("height:300px;align-content:space-between", "", " ", false),
        ("", "width:50%", " ", false),
        ("", "order:1", " ", false),
        ("", "flex-basis:0", " ", false),
        ("", "", "&nbsp;", false),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}article{{display:flex;flex-wrap:wrap;{container}}}
section,aside{{width:100%;max-width:100%;box-sizing:border-box;padding:12px;{item}}}
header{{height:100px}}p{{text-wrap:pretty;font:15px/22px monospace}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = format!(
            r#"
const main=document.querySelector('main');
main.innerHTML='<article><section><header></header></section>{separator}<aside><p>Plan your <span>next</span><br>trip</p></aside></article>';
const banner=main.querySelector('header');
main.dataset.first=String(banner.offsetHeight);
main.dataset.last=String(main.querySelector('p').offsetHeight);
new IntersectionObserver(([e])=>main.dataset.seen=String(e.isIntersecting)).observe(banner);
"#
        );
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, &script, &[]);
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let actual = report["html"].as_str().expect("document");
        let size = if proven { "100" } else { "NaN" };
        assert!(
            actual.contains(&format!("data-first=\"{size}\"")),
            "{container} {item} {separator} {actual}"
        );
        assert!(actual.contains("data-last=\"NaN\""), "{actual}");
        assert_eq!(actual.contains("data-seen=\"true\""), proven, "{actual}");
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
}

#[test]
fn flattened_block_order_uses_the_actual_container_for_measurements() {
    // The article needs a permanently unproven blocker so the header
    // measurement exercises the flattened-order fallback. An atomic inline
    // box is outside the measured pretty/balance subset, so its element keeps
    // an unresolved line-break strategy instead of silently greedy geometry.
    let blocker = "<span style='display:inline-block;width:4px;height:4px'></span>";
    let article = |tail: &str| format!("Many words need{blocker}several lines{tail}");
    for (layout, content, known) in [
        (
            "",
            format!(
                "<div><div><header></header></div></div><article>{}</article>",
                article("")
            ),
            true,
        ),
        (
            "",
            format!(
                "<div><header></header><div><article>{}</article></div></div>",
                article("")
            ),
            true,
        ),
        (
            "",
            format!(
                "<div><article>{}</article></div><header></header>",
                article("")
            ),
            false,
        ),
        (
            "display:flex",
            format!(
                "<div><header></header><article>{}</article></div>",
                article("")
            ),
            false,
        ),
        (
            "display:grid",
            format!(
                "<div><header></header><article>{}</article></div>",
                article("")
            ),
            false,
        ),
        (
            "",
            format!(
                "<div><header style='float:left'></header></div><article>{}</article>",
                article("")
            ),
            false,
        ),
        (
            "",
            format!(
                "<div><header style='position:absolute'></header></div><article>{}</article>",
                article("")
            ),
            false,
        ),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        let html = format!(
            r#"<!doctype html><html><head><style>
main{{width:300px;{layout}}}div{{display:contents}}header{{width:88px;height:20px}}
article{{width:44px;text-wrap:pretty;font:16px/20px monospace}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = r#"
const host=document.querySelector("main");
host.innerHTML=MARKUP;
const probe=document.querySelector("header");
host.dataset.probe=String(probe.getBoundingClientRect().width);
host.dataset.later=String(document.querySelector("article").getBoundingClientRect().width);
new IntersectionObserver(entries=>{host.dataset.observed=String(entries[0].boundingClientRect.width)}).observe(probe);
"#;
        write_document_app_fixture(
            root,
            &html,
            &html,
            &script.replace("MARKUP", &serde_json::json!(content).to_string()),
            &[],
        );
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
        let actual = report["html"].as_str().expect("html");
        let expected = if known { "88" } else { "NaN" };
        assert!(
            actual.contains(&format!("data-probe=\"{expected}\"")),
            "{layout} {actual}"
        );
        assert_eq!(
            actual.contains("data-observed=\"88\""),
            known,
            "{layout} {actual}"
        );
        assert!(actual.contains("data-later=\"NaN\""), "{actual}");
    }
}

#[test]
fn fixed_table_preserves_registered_spacing_provenance_and_unresolved_cases() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><style>
@property --horizontal {syntax:"<length>";inherits:false;initial-value:0px}
@property --vertical {syntax:"<length>";inherits:false;initial-value:0px}
:root{--unit:0.25rem}
table{width:300px;table-layout:fixed;border-collapse:separate;--horizontal:calc(var(--unit) * .5);--vertical:4px;border-spacing:var(--horizontal) var(--vertical)}
.bad{--horizontal:orange}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    write_document_app_fixture(
        root,
        html,
        html,
        r#"
const row = '<tr><td>Alpha</td><td>Beta</td></tr>';
document.querySelector('main').innerHTML='<table>'+row+'</table><table class="bad">'+row+'</table>';
"#,
        &[],
    );
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand(root, "index.html#document", &out, &[]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let model = report_json(&out);
    fn collect_tables<'a>(node: &'a Value, tables: &mut Vec<&'a Value>) {
        if node["tag"] == "table" {
            tables.push(node);
        }
        for child in node["children"].as_array().into_iter().flatten() {
            collect_tables(child, tables);
        }
    }
    fn collect_unmodeled<'a>(node: &'a Value, entries: &mut Vec<&'a Value>) {
        if let Some(styles) = node["unmodeledStyle"].as_array() {
            entries.extend(
                styles
                    .iter()
                    .filter(|e| e["cssProperty"] == "border-spacing"),
            );
        }
        for child in node["children"].as_array().into_iter().flatten() {
            collect_unmodeled(child, entries);
        }
    }
    let mut unmodeled = Vec::new();
    collect_unmodeled(&model["components"][0]["root"], &mut unmodeled);
    assert!(unmodeled.is_empty(), "{unmodeled:?}");
    let mut tables = Vec::new();
    collect_tables(&model["components"][0]["root"], &mut tables);
    assert_eq!(tables.len(), 2, "{tables:?}");
    // `border-spacing` is a modeled property now, so the winners cascade into the
    // typed pair with their var() provenance instead of unmodeled evidence.
    // css-properties-values-api-1 §3: the second table's `--horizontal: orange`
    // violates the registered `<length>` syntax at computed-value time and resets
    // to the registered initial 0px. CSS 2.1 §17.6.1 computes both axes to
    // absolute lengths, so calc(0.25rem * .5) at the proven 16px root is 2px.
    for (table, horizontal) in [(tables[0], 2.0), (tables[1], 0.0)] {
        let entries: Vec<&Value> = table["style"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|entry| entry["property"] == "borderSpacing")
            .collect();
        assert_eq!(entries.len(), 1, "{table}");
        assert!(
            entries[0]["from"]["text"]
                .as_str()
                .is_some_and(|text| text.contains("var(--horizontal)")),
            "{entries:?}"
        );
        for (axis, expected) in [("horizontal", horizontal), ("vertical", 4.0)] {
            let dimension = &entries[0]["value"][axis];
            assert_eq!(
                dimension["kind"],
                serde_json::json!("dimension"),
                "{axis}: {entries:?}"
            );
            assert_eq!(
                dimension["unit"],
                serde_json::json!("px"),
                "{axis}: {entries:?}"
            );
            assert_eq!(
                dimension["value"].as_f64(),
                Some(expected),
                "{axis}: {entries:?}"
            );
        }
    }
}
