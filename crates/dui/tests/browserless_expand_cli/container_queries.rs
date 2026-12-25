//! Container queries of executed documents.

use crate::document_fixture::{
    run_document_app_expand, run_document_app_expand_viewport,
    run_document_app_static_expand_viewport, write_document_app_fixture,
};
use crate::expanded::{
    expanded_model, expanded_width_by_id, expanded_width_state_by_id, report_json,
};
use crate::fixture::{run_execute_with_report, set_fixture_scrollbar_environment, write_fixture};
use serde_json::Value;

fn query_container_report(container: &str, css: &str) -> Value {
    let directory = tempfile::tempdir().expect("tempdir");
    let script = r#"
const sheet = document.createElement('style');
sheet.textContent = '.panel{display:flex}CONTAINER.item{box-sizing:border-box;display:flex;width:24px;height:18px;flex-shrink:0;padding:2px;border:1px solid}EXTRA';
document.head.appendChild(sheet);
const panel = document.createElement('main');
panel.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
panel.className = 'panel';
panel.innerHTML = '<div class="item"></div><div class="automatic"></div>';
document.body.appendChild(panel);
const item = panel.firstElementChild;
void item.offsetWidth;
void item.offsetHeight;
void item.getBoundingClientRect();
void item.getClientRects();
void item.offsetTop;
void item.scrollWidth;
void item.clientWidth;
void panel.lastElementChild.offsetWidth;
new ResizeObserver(([entry]) => {
  panel.setAttribute('data-observed', String(entry.contentRect.width));
}).observe(item);
"#.replace("CONTAINER", container).replace("EXTRA", css);
    write_fixture(directory.path(), &script);
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
    let report = report_json(&report);
    assert_eq!(report["layoutBridge"]["converged"], true);
    report
}

#[test]
fn query_container_fixed_item_proves_geometry_when_container_rules_are_decided() {
    let report = query_container_report(
        ".panel{container:panel/inline-size}",
        "@container panel (width > 10px){:is(.unused > *, .absent){width:30px}}",
    );
    let last = report["layoutBridge"]["rounds"]
        .as_array()
        .expect("rounds")
        .last()
        .expect("round");
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert_eq!(last["sizeOnlyBoxes"], 0, "{reads:?}");
    assert!(
        last["unresolvedMeasurementEvidence"]
            .as_array()
            .expect("evidence")
            .iter()
            .all(|entry| entry["sizeOnly"] != true),
        "{reads:?}"
    );
    assert_eq!(reads[0]["answer"], 24);
    assert_eq!(reads[1]["answer"], 18);
    for read in [&reads[2], &reads[3]] {
        assert_eq!(read["status"], "known", "{read}");
        assert_eq!(read["answer"]["x"], 8, "{read}");
        assert_eq!(read["answer"]["y"], 8, "{read}");
        assert_eq!(read["answer"]["width"], 24, "{read}");
        assert_eq!(read["answer"]["height"], 18, "{read}");
    }
    assert_eq!(reads[4]["status"], "unknown", "{reads:?}");
    for read in &reads[5..8] {
        assert_eq!(read["status"], "known", "{read}");
    }
    assert_eq!(reads[5]["answer"], 22);
    assert_eq!(reads[6]["answer"], 22);
    assert_eq!(reads[7]["answer"], 0);
    let resize = reads
        .iter()
        .find(|r| r["api"] == "ResizeObserver")
        .expect("observer");
    assert_eq!(resize["answer"]["width"], 18);
    assert_eq!(resize["answer"]["height"], 12);
    assert_eq!(report["measurementReads"]["pendingResizes"], 0);
}

#[test]
fn query_container_sibling_keeps_position_uncertain_but_not_a_fixed_size() {
    let report = query_container_report(".automatic{container-type:inline-size}", "");
    let reads = &report["measurementReads"]["reads"];
    assert_eq!(reads[0]["answer"], 24, "{reads}");
    assert_eq!(reads[1]["answer"], 18);
    assert_eq!(reads[2]["status"], "unknown");
    assert_eq!(reads[7]["status"], "unknown");
}

#[test]
fn query_container_measurement_proof_separates_geometry_from_uncertainty() {
    for (css, border_width, content_width) in [
        (".item{width:auto}", 6.0, 0.0),
        (".item{width:23.5px}", 23.5, 17.5),
        (".item{width:var(--missing)}", 6.0, 0.0),
        (".item{flex-grow:1}", 374.0, 368.0),
        (".item{width:50%}", 187.0, 181.0),
        (".item{flex-shrink:1}", 24.0, 18.0),
        (".item{padding:5%}", 39.4, 0.0),
    ] {
        let report = query_container_report(".panel{container:panel/inline-size}", css);
        let reads = report["measurementReads"]["reads"]
            .as_array()
            .expect("reads")
            .clone();
        for (index, read) in reads.iter().enumerate() {
            if index == 4 {
                assert_eq!(read["status"], "unknown", "{css}: {read}");
            } else {
                assert_eq!(read["status"], "known", "{css}: {read}");
            }
        }
        for read in [&reads[2], &reads[3]] {
            let width = read["answer"]["width"].as_f64().expect("rect width");
            assert!(
                (width - border_width).abs() < 0.001,
                "{css}: expected {border_width}, got {width} in {read}"
            );
            assert_eq!(read["answer"]["x"], 8, "{css}: {read}");
            assert_eq!(read["answer"]["y"], 8, "{css}: {read}");
        }
        let resize = reads
            .iter()
            .find(|read| read["api"] == "ResizeObserver")
            .expect("observer");
        let resize_width = resize["answer"]["width"].as_f64().expect("resize width");
        assert!(
            (resize_width - content_width).abs() < 0.001,
            "{css}: expected content width {content_width}, got {resize_width} in {resize}"
        );
        assert_eq!(
            report["measurementReads"]["pendingResizes"], 0,
            "{css}: {reads:?}"
        );
    }

    for css in [
        ".panel{content-visibility:auto}",
        ".automatic{content-visibility:auto}",
        ".panel{container-type:size}",
    ] {
        let report = query_container_report(".panel{container:panel/inline-size}", css);
        let reads = &report["measurementReads"]["reads"];
        assert!(
            reads
                .as_array()
                .expect("reads")
                .iter()
                .all(|read| read["status"] == "unknown"),
            "{css}: {reads}"
        );
        assert_eq!(
            report["measurementReads"]["pendingResizes"], 1,
            "{css}: {reads}"
        );
    }

    for (css, width, height, content_width, content_height) in [
        (
            "@container panel (min-width:10px){:is(.absent, .item){width:20px}}",
            20.0,
            18.0,
            14.0,
            12.0,
        ),
        (
            "@container (min-width:10px){:not(.absent){height:40px}}",
            24.0,
            40.0,
            18.0,
            34.0,
        ),
        (
            "@container panel (min-width:10px){@container (min-width:20px){.item{height:40px}}}",
            24.0,
            40.0,
            18.0,
            34.0,
        ),
    ] {
        let report = query_container_report(".panel{container:panel/inline-size}", css);
        let reads = report["measurementReads"]["reads"]
            .as_array()
            .expect("reads")
            .clone();
        assert_eq!(reads[0]["answer"].as_f64(), Some(width), "{css}: {reads:?}");
        assert_eq!(
            reads[1]["answer"].as_f64(),
            Some(height),
            "{css}: {reads:?}"
        );
        for read in [&reads[2], &reads[3]] {
            assert_eq!(read["status"], "known", "{css}: {read}");
            assert_eq!(read["answer"]["x"], 8, "{css}: {read}");
            assert_eq!(read["answer"]["y"], 8, "{css}: {read}");
            assert_eq!(
                read["answer"]["width"].as_f64(),
                Some(width),
                "{css}: {read}"
            );
        }
        assert_eq!(reads[4]["status"], "unknown", "{css}: {reads:?}");
        for read in &reads[5..8] {
            assert_eq!(read["status"], "known", "{css}: {read}");
        }
        let resize = reads
            .iter()
            .find(|read| read["api"] == "ResizeObserver")
            .expect("observer");
        assert_eq!(
            resize["answer"]["width"].as_f64(),
            Some(content_width),
            "{css}: {resize}"
        );
        assert_eq!(
            resize["answer"]["height"].as_f64(),
            Some(content_height),
            "{css}: {resize}"
        );
        assert_eq!(
            report["measurementReads"]["pendingResizes"], 0,
            "{css}: {reads:?}"
        );
    }
}

#[test]
fn inline_containment_separates_intrinsic_width_and_descendant_geometry() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}main{display:grid;grid-template-columns:auto 1fr;width:300px}
section{display:flex;flex-direction:column}aside{display:grid;grid-auto-flow:column;CONTAIN}
header{width:72px;height:12px}div{width:400px;height:34px}
EXTRA
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<section><header></header><aside><div></div></aside></section><article></article>';
const panel = host.firstChild.lastChild;
const a = panel.getBoundingClientRect();
const b = panel.firstChild.getBoundingClientRect();
const c = host.lastChild.getBoundingClientRect();
host.dataset.result = [a.width,a.height,b.width,b.height,c.x,c.width].join(',');
"#;
    for (rule, extra, expected) in [
        ("contain:inline-size", "", "72,34,400,34,72,228"),
        ("container:panel/inline-size", "", "72,34,400,34,72,228"),
        ("", "", "400,34,400,34,400,0"),
        ("contain:size", "", "72,0,400,34,72,228"),
        (
            "contain:inline-size",
            "aside{contain-intrinsic-width:110px}",
            "NaN,NaN,NaN,NaN,NaN,NaN",
        ),
        (
            "container:panel/inline-size",
            "@container panel (width > 20px){div{width:25px}}",
            "72,34,25,34,72,228",
        ),
        (
            "contain:inline-size",
            "body{writing-mode:vertical-rl}",
            "NaN,NaN,NaN,NaN,NaN,NaN",
        ),
    ] {
        let html = html.replace("CONTAIN", rule).replace("EXTRA", extra);
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, &html, &html, script, &[]);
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
            "{rule} {extra} {document}"
        );
    }
}

fn document_container_size_evidence(report: &Value) -> Vec<f64> {
    report["layoutBridge"]["rounds"]
        .as_array()
        .into_iter()
        .flatten()
        .last()
        .into_iter()
        .flat_map(|round| {
            round["containerInlineSizes"]
                .as_object()
                .into_iter()
                .flatten()
        })
        .filter_map(|(_, width)| width.as_f64())
        .collect()
}

#[test]
fn container_query_flex_content_width_decides_at_desktop_and_mobile() {
    for (viewport, expected_card, expected_container) in
        [(1440.0, 100.0, 1340.0), (390.0, 40.0, 290.0)]
    {
        let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.shell{display:flex;width:100%}.side{width:100px;flex:none}
.content{flex:1;min-width:0;container-type:inline-size}
.card{height:20px}
@container (width >= 80rem){.card{width:100px}}
@container (width < 80rem){.card{width:40px}}
</style></head><body><main><div class="shell"><div class="side"></div><div class="content"><div id="card-target" class="card"></div></div></div></main></body></html>"#;
        let built_html = r#"<!doctype html><html><head><style>
body{margin:0}.shell{display:flex;width:100%}.side{width:100px;flex:none}
.content{flex:1;min-width:0;container-type:inline-size}
.card{height:20px}
@container (width >= 80rem){.card{width:100px}}
@container (width < 80rem){.card{width:40px}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
        let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<div class="shell"><div class="side"></div><div class="content"><div id="card-target" class="card"></div></div></div>';
const card = document.querySelector('.card');
host.dataset.width = String(card.getBoundingClientRect().width);
"#;
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(root, source_html, built_html, script, &[]);
        let static_out = root.join("static-expanded.json");
        let (static_response, static_stderr) = run_document_app_static_expand_viewport(
            root,
            "index.html#document",
            viewport,
            &static_out,
            &[],
        );
        assert_eq!(
            static_response["status"], "ok",
            "{static_stderr} {static_response}"
        );
        let static_model = expanded_model(&static_out);
        assert_eq!(
            expanded_width_by_id(&static_model, "card-target"),
            Some(expected_card),
            "static expansion at {viewport}: {static_model}"
        );

        let report_path = root.join("report.json");
        let out = root.join("expanded.json");
        let (response, stderr) = run_document_app_expand_viewport(
            root,
            "index.html#document",
            viewport,
            &out,
            &["--execution-report", report_path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let model = expanded_model(&out);
        assert_eq!(
            expanded_width_by_id(&model, "card-target"),
            Some(expected_card),
            "executed expansion at {viewport}: {model}"
        );
        let report = report_json(&report_path);
        let read = report["measurementReads"]["reads"]
            .as_array()
            .expect("reads")
            .iter()
            .find(|read| read["api"] == "getBoundingClientRect")
            .expect("rectangle read");
        assert_eq!(
            read["answer"]["width"].as_f64(),
            Some(expected_card),
            "{report}"
        );
        assert!(
            document_container_size_evidence(&report)
                .iter()
                .any(|width| (*width - expected_container).abs() < 0.25),
            "expected a proven {expected_container}px container in {report}"
        );
        assert_eq!(report["layoutBridge"]["converged"], true, "{report}");
    }
}

#[test]
fn container_query_named_container_uses_the_name_filter_with_not() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}.outer{container:content / inline-size;width:800px;display:block}
.inner{container-type:inline-size;width:600px;display:block}.card{height:20px}
@container content not (width < 650px){.card{width:80px}}
</style></head><body><main><div class="outer"><div class="inner"><div id="card-target" class="card"></div></div></div></main></body></html>"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_viewport(root, "index.html#document", 1440.0, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    assert_eq!(
        expanded_width_by_id(&model, "card-target"),
        Some(80.0),
        "the named 800px outer container, not the unnamed 600px inner container, decides: {model}"
    );
}

#[test]
fn container_query_nested_containers_converge_in_two_size_rounds() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.shell{display:flex;width:800px}.side{width:200px;flex:none}
.outer{container:outer/inline-size;display:grid;flex:1;min-width:0;justify-items:start}
.inner{container:inner/inline-size;display:block;min-width:0}.card{height:20px}
@container outer (width > 500px){.inner{width:400px}}
@container inner (width > 300px){.card{width:70px}}
</style></head><body><main><div class="shell"><div class="side"></div><div class="outer"><div class="inner"><div id="card-target" class="card"></div></div></div></div></main></body></html>"#;
    let built_html = r#"<!doctype html><html><head><style>
body{margin:0}.shell{display:flex;width:800px}.side{width:200px;flex:none}
.outer{container:outer/inline-size;display:grid;flex:1;min-width:0;justify-items:start}
.inner{container:inner/inline-size;display:block;min-width:0}.card{height:20px}
@container outer (width > 500px){.inner{width:400px}}
@container inner (width > 300px){.card{width:70px}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<div class="shell"><div class="side"></div><div class="outer"><div class="inner"><div id="card-target" class="card"></div></div></div></div>';
host.dataset.width = String(document.querySelector('.card').getBoundingClientRect().width);
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, built_html, script, &[]);
    let static_out = root.join("static-expanded.json");
    let (static_response, static_stderr) = run_document_app_static_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &static_out,
        &[],
    );
    assert_eq!(
        static_response["status"], "ok",
        "{static_stderr} {static_response}"
    );
    let static_model = expanded_model(&static_out);
    assert_eq!(
        expanded_width_by_id(&static_model, "card-target"),
        Some(70.0),
        "nested static fixed point: {static_model}"
    );

    let report_path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &out,
        &["--execution-report", report_path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report_path);
    let rounds = report["layoutBridge"]["rounds"].as_array().expect("rounds");
    assert!(
        rounds
            .iter()
            .any(|round| round["containerQueryRounds"].as_u64() >= Some(3)),
        "outer and inner sizes need separate fixed-point rounds: {report}"
    );
}

#[test]
fn container_query_eight_sibling_containers_resolve_in_one_document() {
    let rows: String = (0..8)
        .map(|index| {
            format!(
                r#"<div class="shell"><div class="side"></div><div class="content"><div class="card" id="card-{index}"></div></div></div>"#
            )
        })
        .collect();
    let css = r#"body{margin:0}.shell{display:flex;width:100%}.side{width:100px;flex:none}
.content{flex:1;min-width:0;container-type:inline-size}.card{height:20px}
@container (width >= 80rem){.card{width:100px}}
@container (width < 80rem){.card{width:40px}}"#;
    let source_html = format!(
        "<!doctype html><html><head><style>\n{css}\n</style></head><body><main>{rows}</main></body></html>"
    );
    let built_html = format!(
        "<!doctype html><html><head><style>\n{css}\n</style></head><body><main></main><script type=\"module\" src=\"/assets/index.js\"></script></body></html>"
    );
    let script = format!(
        r#"
const host = document.querySelector('main');
host.innerHTML = '{rows}';
for (const card of document.querySelectorAll('.card')) {{
  card.dataset.width = String(card.getBoundingClientRect().width);
}}
"#
    );
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, &source_html, &built_html, &script, &[]);
    let static_out = root.join("static-expanded.json");
    let (static_response, static_stderr) = run_document_app_static_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &static_out,
        &[],
    );
    assert_eq!(
        static_response["status"], "ok",
        "{static_stderr} {static_response}"
    );
    let static_model = expanded_model(&static_out);
    for index in 0..8 {
        assert_eq!(
            expanded_width_by_id(&static_model, &format!("card-{index}")),
            Some(100.0),
            "sibling container {index} must resolve in one document: {static_model}"
        );
    }

    let report_path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &out,
        &["--execution-report", report_path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report_path);
    let rounds = report["layoutBridge"]["rounds"].as_array().expect("rounds");
    let last = rounds.last().expect("at least one round");
    assert_eq!(
        last["containerQueryFixedPoint"].as_bool(),
        Some(true),
        "{report}"
    );
    assert_eq!(
        rounds[0]["containerQueryRounds"].as_u64(),
        Some(2),
        "independent sibling containers must converge in two rounds, not one round per container: {report}"
    );
    assert_eq!(
        last["containerQueryRounds"].as_u64(),
        Some(1),
        "sizes proven for the run before are only proven again: {report}"
    );
    let sizes = last["containerInlineSizes"].as_object().expect("sizes");
    assert_eq!(sizes.len(), 8, "every sibling container proven: {report}");
    assert!(
        sizes.values().all(|width| width
            .as_f64()
            .is_some_and(|width| (width - 1340.0).abs() < 0.25)),
        "every container measures the shared flex content width: {report}"
    );
}

#[test]
fn container_query_nested_depth_three_resolves_within_depth_plus_one_rounds() {
    let css = r#"body{margin:0}
.c1{width:800px;container-type:inline-size}
.c2{width:50%;container-type:inline-size}
.c3{width:50%;container-type:inline-size}
@container (width >= 700px){.w1{width:600px}}
@container (width < 700px){.w1{width:200px}}
@container (width >= 250px){.w2{width:280px}}
@container (width < 250px){.w2{width:90px}}
@container (width >= 100px){.w3{width:50px}}
@container (width < 100px){.w3{width:20px}}"#;
    let markup = r#"<div class="c1"><div class="w1"><div class="c2"><div class="w2"><div class="c3"><div class="w3" id="target"></div></div></div></div></div></div>"#;
    let source_html = format!(
        "<!doctype html><html><head><style>\n{css}\n</style></head><body><main>{markup}</main></body></html>"
    );
    let built_html = format!(
        "<!doctype html><html><head><style>\n{css}\n</style></head><body><main></main><script type=\"module\" src=\"/assets/index.js\"></script></body></html>"
    );
    let script = format!(
        r#"
const host = document.querySelector('main');
host.innerHTML = '{markup}';
host.dataset.width = String(document.querySelector('.w3').getBoundingClientRect().width);
"#
    );
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, &source_html, &built_html, &script, &[]);
    let static_out = root.join("static-expanded.json");
    let (static_response, static_stderr) = run_document_app_static_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &static_out,
        &[],
    );
    assert_eq!(
        static_response["status"], "ok",
        "{static_stderr} {static_response}"
    );
    let static_model = expanded_model(&static_out);
    assert_eq!(
        expanded_width_by_id(&static_model, "target"),
        Some(50.0),
        "c1=800 decides w1=600, c2=300 decides w2=280, c3=140 decides w3=50: {static_model}"
    );

    let report_path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &out,
        &["--execution-report", report_path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report_path);
    let rounds = report["layoutBridge"]["rounds"].as_array().expect("rounds");
    let last = rounds.last().expect("at least one round");
    assert_eq!(
        last["containerQueryFixedPoint"].as_bool(),
        Some(true),
        "{report}"
    );
    let container_rounds = last["containerQueryRounds"].as_u64().expect("round count");
    assert!(
        container_rounds <= 4,
        "a depth-3 chain must converge within depth+1 rounds, got {container_rounds}: {report}"
    );
    let sizes = last["containerInlineSizes"].as_object().expect("sizes");
    assert_eq!(sizes.len(), 3, "all three nesting levels proven: {report}");
    let mut sorted: Vec<f64> = sizes.values().filter_map(|width| width.as_f64()).collect();
    sorted.sort_by(|a, b| a.partial_cmp(b).expect("finite"));
    assert!(
        sorted
            .iter()
            .zip([140.0, 300.0, 800.0])
            .all(|(actual, expected)| (*actual - expected).abs() < 0.25),
        "nested sizes 140/300/800, got {sorted:?}: {report}"
    );
}

#[test]
fn unprovable_container_does_not_taint_unrelated_sibling_containers() {
    let css = r#"body{margin:0}
.shell{display:flex;width:100%}.side{width:100px;flex:none}
.content{flex:1;min-width:0;container-type:inline-size}
@keyframes narrow{from{width:500px}to{width:600px}}
.unstable{flex:1;min-width:0;container-type:inline-size;animation:narrow 1s}
.card{height:20px}
@container (width >= 80rem){.card{width:100px}}
@container (width < 80rem){.card{width:40px}}"#;
    let unstable_row = r#"<div class="shell"><div class="side"></div><div class="unstable"><div class="card" id="card-unstable"></div></div></div>"#;
    let stable_row = r#"<div class="shell"><div class="side"></div><div class="content"><div class="card" id="card-stable"></div></div></div>"#;
    let source_html = format!(
        "<!doctype html><html><head><style>\n{css}\n</style></head><body><main>{unstable_row}{stable_row}</main></body></html>"
    );
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, &source_html, &source_html, "", &[]);
    let out = root.join("expanded.json");
    let (response, stderr) =
        run_document_app_static_expand_viewport(root, "index.html#document", 1440.0, &out, &[]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let model = expanded_model(&out);
    assert_eq!(
        expanded_width_by_id(&model, "card-stable"),
        Some(100.0),
        "the animation-driven container must not taint the unrelated sibling row: {model}"
    );
    let unstable =
        expanded_width_state_by_id(&model, "card-unstable").expect("unstable card width");
    assert_eq!(
        unstable["kind"], "unresolved",
        "the unprovable container's own descendants stay unresolved: {model}"
    );
}

#[test]
fn undecided_container_rule_keeps_the_layout_read_guard() {
    let source_html = r#"<!doctype html><html><head><style>
body{margin:0}.content{box-sizing:border-box;display:grid;width:800px;min-width:800px;max-width:800px;container-type:inline-size}
.spacer{height:10px}.card{width:40px;height:20px}
@container (width > 500px) and (width > 1em){.spacer{height:50px}}
</style></head><body><main><div class="content"><div class="spacer"></div><div id="card-target" class="card"></div></div></main></body></html>"#;
    let built_html = r#"<!doctype html><html><head><style>
body{margin:0}.content{box-sizing:border-box;display:grid;width:800px;min-width:800px;max-width:800px;container-type:inline-size}
.spacer{height:10px}.card{width:40px;height:20px}
@container (width > 500px) and (width > 1em){.spacer{height:50px}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
host.innerHTML = '<div class="content"><div class="spacer"></div><div id="card-target" class="card"></div></div>';
void document.querySelector('.card').getBoundingClientRect();
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, source_html, built_html, script, &[]);
    let report_path = root.join("report.json");
    let out = root.join("expanded.json");
    let (response, stderr) = run_document_app_expand_viewport(
        root,
        "index.html#document",
        1440.0,
        &out,
        &["--execution-report", report_path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report_path);
    let read = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads")
        .iter()
        .find(|read| read["api"] == "getBoundingClientRect")
        .expect("rectangle read");
    assert_eq!(read["status"], "unknown", "{report}");
    let last = report["layoutBridge"]["rounds"]
        .as_array()
        .expect("rounds")
        .last()
        .expect("round");
    let evidence = last["unresolvedMeasurementEvidence"]
        .as_array()
        .expect("evidence");
    assert!(
        evidence.iter().any(|entry| entry["reasons"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .any(|reason| reason.contains("container-type"))),
        "an undecided layout-affecting rule must retain the containment guard: {report}"
    );
    assert_eq!(report["layoutBridge"]["converged"], true, "{report}");
}

#[test]
fn classic_scrollbar_width_feeds_container_query_fixed_point() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet=document.createElement('style');
sheet.textContent='.content{container-type:inline-size;display:block;width:160px;overflow-x:hidden;overflow-y:scroll;scrollbar-gutter:stable}.card{display:block;height:20px;width:10px}@container (min-width:150px){.too-small{width:100px}}@container (min-width:140px){.large-enough{width:100px}}';
document.head.appendChild(sheet);
const root=document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
root.innerHTML='<div class="content"><div id="too-small" class="card too-small"></div><div id="large-enough" class="card large-enough"></div></div>';
document.body.appendChild(root);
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
    let model = expanded_model(&out);
    assert_eq!(
        expanded_width_by_id(&model, "too-small"),
        Some(10.0),
        "the 145px content width must not satisfy min-width:150px: {model}"
    );
    assert_eq!(
        expanded_width_by_id(&model, "large-enough"),
        Some(100.0),
        "the 145px content width must satisfy min-width:140px: {model}"
    );
}

#[test]
fn query_container_in_a_definite_column_is_local_to_its_panel() {
    // Every answer here is that of Chrome 161; the cases without one are not proven.
    let columns = "repeat(2,minmax(0,1fr))";
    let mut wrong = Vec::new();
    for (tracks, panel, figure, query, expected) in [
        (
            columns,
            "",
            "",
            "visibility:visible",
            ["160,0", "160", "true"],
        ),
        (
            columns,
            "",
            "",
            "visibility:hidden",
            ["160,0", "160", "true"],
        ),
        (
            columns,
            "",
            "",
            "visibility:collapse",
            ["160,0", "160", "true"],
        ),
        (
            columns,
            "visibility:collapse",
            "",
            "visibility:visible",
            ["160,0", "160", "true"],
        ),
        (
            columns,
            "flex-wrap:wrap",
            "",
            "visibility:visible",
            ["160,0", "160", "true"],
        ),
        (
            columns,
            "",
            "container-type:size",
            "visibility:visible",
            ["NaN,NaN", "NaN", ""],
        ),
        (
            columns,
            "",
            "max-width:42rem",
            "visibility:visible",
            ["160,0", "160", "true"],
        ),
        (
            columns,
            "",
            "",
            "visibility:visible;width:240px",
            ["160,0", "160", "true"],
        ),
        (
            columns,
            "",
            "",
            "visibility:var(--state)",
            ["160,0", "160", "true"],
        ),
        (
            "1fr 1fr",
            "",
            "",
            "visibility:visible",
            ["160,0", "160", "true"],
        ),
        (
            columns,
            "overflow:visible",
            "",
            "visibility:visible",
            ["160,0", "160", "true"],
        ),
        (
            columns,
            "justify-self:start",
            "",
            "visibility:visible",
            ["160,0", "0", "true"],
        ),
        (
            columns,
            "",
            "width:auto",
            "visibility:visible",
            ["160,0", "160", "true"],
        ),
        (
            columns,
            "",
            "writing-mode:vertical-rl",
            "visibility:visible",
            ["NaN,NaN", "NaN", ""],
        ),
        (
            columns,
            "",
            "aspect-ratio:1",
            "visibility:visible",
            ["160,0", "160", "true"],
        ),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}main{{display:flex;flex-direction:column;width:320px}}
article{{display:grid;grid-template-columns:{tracks}}}
section,aside{{display:flex;flex-direction:column;overflow:hidden}}
aside{{{panel}}}header{{height:32px}}
figure{{display:block;box-sizing:border-box;margin:0;container-type:inline-size;width:100%;{figure}}}
figcaption{{position:absolute;width:1px;height:1px}}
.label{{display:block;width:600px;height:80px;visibility:hidden}}
@container (width > 100px){{.label{{{query}}}}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let script = r#"
const host=document.querySelector('main');
host.innerHTML='<article><section><header></header></section><aside><figure><figcaption></figcaption><div class="label"></div></figure></aside></article>';
const target=document.querySelector('header'),rect=target.getBoundingClientRect();
host.dataset.rect=[rect.width,rect.left].join(',');
host.dataset.inside=String(document.querySelector('figure').offsetWidth);
new IntersectionObserver(([entry])=>host.dataset.visible=String(entry.isIntersecting)).observe(target);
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
        let answer = |name: &str| {
            let rest = settled.split_once(&format!("data-{name}=\""))?.1;
            rest.split_once('"').map(|(value, _)| value.to_owned())
        };
        let found = ["rect", "inside", "visible"].map(|name| answer(name).unwrap_or_default());
        if found != expected {
            wrong.push(format!(
                "{tracks} | {panel} | {figure} | {query}: {found:?}"
            ));
        }
        assert_eq!(report["layoutBridge"]["converged"], true);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
