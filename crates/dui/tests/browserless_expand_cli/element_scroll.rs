//! Scroll requests of single elements.

use crate::expanded::{element_with_id, expanded_root, literal_prop, report_json};
use crate::fixture::{run_execute_with_report, run_expand, write_fixture};
use crate::runtime_fixture::runtime_target_script;
use std::fs;

#[test]
fn unresolved_scroll_into_view_is_unverified_without_a_non_finite_answer() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        &runtime_target_script("queueMicrotask(() => target.scrollIntoView({behavior:'smooth'}));"),
    );
    let out = directory.path().join("scroll.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let verdict = &response["execution"]["verification"];
    assert_eq!(verdict["status"], "unverified", "{response}");
    assert_eq!(verdict["reason"], "layout-read-unknown");
    assert!(
        verdict["detail"]
            .as_str()
            .expect("reason")
            .contains("scrollIntoView")
    );
    assert!(
        fs::read_to_string(out)
            .expect("model")
            .contains("data-dui-layout-read")
    );
}

#[test]
fn element_scroll_distinguishes_measured_offsets_from_unresolved_requests() {
    for behavior in ["instant", "smooth"] {
        let directory = tempfile::tempdir().expect("fixture");
        write_fixture(
            directory.path(),
            &r#"
const style = document.createElement('style');
style.textContent = '.port { position:relative; overflow:auto; width:100px; height:40px; } .child { width:120px; height:150px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
const port = document.createElement('div');
port.className = 'port';
port.id = 'scroll-port';
root.appendChild(port);
const child = document.createElement('div');
child.className = 'child';
child.id = 'scroll-child';
for (const node of [port, child]) {
  for (const axis of ['left', 'top', 'max-left', 'max-top']) {
    node.setAttribute('data-dui-scroll-' + axis, '999');
  }
}
port.appendChild(child);
port.scrollTo({top:300,left:30,behavior:'BEHAVIOR'});
"#.replace("BEHAVIOR", behavior),
        );
        let out = directory.path().join("expanded.json");
        let report = directory.path().join("report.json");
        let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let verdict = &response["execution"]["verification"];
        assert_eq!(verdict["reason"], "layout-read-unknown", "{response}");
        let measurements = &report_json(&report)["measurementReads"];
        assert_eq!(measurements["nonFiniteAnswers"]["count"], 0);
        assert!(report_json(&out)["executedDocument"]["url"].is_string());
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let port = element_with_id(&root, "scroll-port").expect("scroll port");
        let child = element_with_id(&root, "scroll-child").expect("scroll child");
        assert_eq!(literal_prop(port, "data-dui-layout-read"), Some("unknown"));
        for (key, value) in [
            ("data-dui-scroll-left", "20"),
            ("data-dui-scroll-top", "110"),
            ("data-dui-scroll-max-left", "20"),
            ("data-dui-scroll-max-top", "110"),
        ] {
            assert_eq!(literal_prop(child, key), None);
            assert_eq!(
                literal_prop(port, key),
                (behavior == "instant").then_some(value)
            );
        }
        // Layout and renderer start the element where the page left it.
        let offsets: Vec<_> = port["style"]
            .as_array()
            .expect("style")
            .iter()
            .filter(|style| {
                let property = style["property"].as_str().expect("property");
                property.starts_with("initialScrollOffset")
            })
            .map(|style| (&style["property"], &style["value"]["value"]))
            .collect();
        if behavior == "instant" {
            assert_eq!(
                serde_json::json!(offsets),
                serde_json::json!([["initialScrollOffsetX", 20], ["initialScrollOffsetY", 110]])
            );
        } else {
            assert!(offsets.is_empty());
        }
        if behavior == "instant" {
            assert_eq!(measurements["unresolvedScrolls"], 0, "{measurements}");
            assert_eq!(measurements["elementScrollMoved"], true);
            assert_eq!(
                measurements["reads"][0]["answer"],
                serde_json::json!({"top":110,"left":20})
            );
        } else {
            assert_eq!(measurements["unresolvedScrolls"], 1);
            assert_eq!(measurements["elementScrollMoved"], false);
            assert!(
                verdict["detail"]
                    .as_str()
                    .expect("reason")
                    .contains("scrollTo")
            );
        }
    }
}

/// Such a list counts from its right end, with negative places. No place may be guessed for it.
#[test]
fn a_list_from_right_to_left_keeps_its_scroll_unresolved() {
    let directory = tempfile::tempdir().expect("fixture");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.port { direction:rtl; position:relative; overflow:auto; width:100px; height:40px; } .child { width:220px; height:150px; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.body.appendChild(root);
const port = document.createElement('div');
port.className = 'port';
port.id = 'scroll-port';
root.appendChild(port);
const child = document.createElement('div');
child.className = 'child';
port.appendChild(child);
port.scrollTo({left:-30,top:20,behavior:'instant'});
"#,
    );
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let measurements = &report_json(&report)["measurementReads"];
    assert_eq!(measurements["unresolvedScrolls"], 1, "{measurements}");
    let detail = &response["execution"]["verification"]["detail"];
    assert!(detail.as_str().expect("reason").contains("scrollTo"));
    let model = fs::read_to_string(out).expect("model");
    assert!(!model.contains("initialScrollOffset"));
    assert!(!model.contains("data-dui-scroll-left"));
}
