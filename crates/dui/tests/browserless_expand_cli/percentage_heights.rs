//! Percentage heights and the boxes they count from.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::{expanded_root, find_element_by_class, find_element_by_tag, report_json};
use crate::fixture::{run_execute_with_report, write_fixture};
use serde_json::Value;

#[test]
fn stretched_flex_item_supplies_atomic_inline_percentage_height() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const sheet = document.createElement('style');
sheet.textContent = 'body { margin: 0; font-family: monospace; font-size: 16px; line-height: 24px; } .row { display: flex; margin: 0; } .item { padding: 4px 0; margin: 0; } .rule { display: inline-block; width: 1px; height: 100%; min-height: 1em; margin: 0 8px; } .sibling { width: 20px; height: 40px; }';
document.head.appendChild(sheet);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const row = document.createElement('div');
row.className = 'row';
const item = document.createElement('section');
item.className = 'item';
const rule = document.createElement('span');
rule.className = 'rule';
item.appendChild(rule);
const sibling = document.createElement('aside');
sibling.className = 'sibling';
row.append(item, sibling);
root.appendChild(row);
document.body.appendChild(root);
rule.setAttribute('data-metrics', [item.offsetHeight, rule.offsetHeight, rule.getBoundingClientRect().height].join(','));
"#,
    );
    let out = directory.path().join("atomic-percentage-height.json");
    let report = directory
        .path()
        .join("atomic-percentage-height-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&report);
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let rule = find_element_by_class(&root, "rule").expect("rule");
    assert_eq!(rule["props"]["data-metrics"]["value"], "40,32,32", "{rule}");
}

#[test]
fn in_flow_calculated_heights_require_a_definite_content_box() {
    for (height, expected) in [("32px", "24,24"), ("40px", "32,32"), ("auto", "NaN,NaN")] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const style = document.createElement('style');
style.textContent = 'main {{ display:flex; flex-direction:column }} .parent {{ display:inline-flex; height:{height}; box-sizing:border-box; padding:3px; border-bottom:1px solid black }} .child {{ height:calc(100% - 1px); box-sizing:border-box; width:50px }}';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const parent = document.createElement('div');
parent.className = 'parent';
const child = document.createElement('div');
child.className = 'child';
parent.appendChild(child);
root.appendChild(parent);
document.body.appendChild(root);
root.dataset.measured = [child.offsetHeight, child.getBoundingClientRect().height].join(',');
"#
            ),
        );
        let out = directory.path().join("model.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let main = find_element_by_tag(&root, "main").expect("main");
        assert_eq!(
            main["props"]["data-measured"]["value"],
            expected,
            "{height}: {}",
            report_json(&report)["measurementReads"]
        );
        let child = find_element_by_class(&root, "child").expect("child");
        assert!(
            child["style"]
                .as_array()
                .expect("style")
                .iter()
                .any(|d| d["property"] == "height"
                    && d["from"]["text"]
                        .as_str()
                        .is_some_and(|s| s.contains("calc(100% - 1px)"))),
            "{}",
            child["style"]
        );
    }
}

/// Runs a generated document whose module script reads `#probe`'s height and returns the
/// recorded answer together with the execution report.
fn percentage_calc_probe(body: &str) -> (String, Value) {
    let html = r#"<!doctype html><html><head><style>body{margin:0}</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = format!(
        r#"
document.querySelector('main').innerHTML = {body:?};
const probe = document.getElementById('probe');
const height = probe.getBoundingClientRect().height;
document.body.dataset.answer = Number.isFinite(height) ? String(height) : 'unknown';
"#
    );
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, &script, &[]);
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
    let answer = document
        .split("data-answer=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("answer attribute")
        .to_owned();
    (answer, report)
}

#[test]
fn percentage_calc_height_resolves_for_a_flex_item_in_a_definite_container() {
    // CSS Flexbox 1 §9.8 item 1 and CSS2 §10.5: the inline-flex container's height is a
    // definite 36px border box, so the button's `calc(100% - 1px)` resolves against the
    // 30px content box. Chrome answers 29px.
    let (answer, report) = percentage_calc_probe(
        r#"<div style="display:inline-flex;height:36px;padding:3px;box-sizing:border-box"><button id="probe" style="display:inline-flex;flex:1;height:calc(100% - 1px);box-sizing:border-box">A</button></div>"#,
    );
    assert_eq!(answer, "29", "{report}");
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{report}"
    );
}

#[test]
fn percentage_calc_height_resolves_in_a_block_level_definite_flex_container() {
    // CSS Flexbox 1 §9.8: a block-level flex container with a definite 40px height gives its
    // row items a definite percentage basis. Chrome answers 39px.
    let (answer, report) = percentage_calc_probe(
        r#"<div style="display:flex;height:40px"><div id="probe" style="flex:1;height:calc(100% - 1px)">A</div></div>"#,
    );
    assert_eq!(answer, "39", "{report}");
}

#[test]
fn percentage_calc_height_stays_unknown_without_a_definite_container() {
    for (label, body) in [
        (
            "content-sized container",
            r#"<div style="display:inline-flex;padding:3px"><button id="probe" style="display:inline-flex;flex:1;height:calc(100% - 1px)">A</button></div>"#,
        ),
        (
            "basis depends on an unresolved sibling",
            r#"<div style="display:flex;flex-direction:column;height:80px"><div style="height:calc(10% + var(--missing))">B</div><div style="display:flex;flex:1"><div id="probe" style="height:calc(100% - 1px)">A</div></div></div>"#,
        ),
    ] {
        let (answer, report) = percentage_calc_probe(body);
        assert_eq!(answer, "unknown", "{label}: {report}");
        assert!(
            report["measurementReads"]["nonFiniteAnswers"]["count"]
                .as_u64()
                .is_some_and(|count| count > 0),
            "{label}: {report}"
        );
    }
}
