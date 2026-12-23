//! The scroll size of the document.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::{expanded_root, find_element_by_class, report_json};
use crate::fixture::{run_execute_with_report, write_fixture};
use std::fs;

/// CSSOM View §7.1: the root element's client width is the viewport in standards mode,
/// even when another part of the root layout cannot be proven.
#[test]
fn root_client_width_is_the_viewport_despite_descendant_layout_unknowns() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const style = document.createElement('style');
style.textContent = '.unknown { width: 20px; height: 20px; content-visibility: auto; }';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.className = 'host';
const unknown = document.createElement('div');
unknown.className = 'unknown';
root.appendChild(unknown);
document.body.appendChild(root);
const width = document.documentElement.clientWidth;
if (Number.isFinite(width)) root.setAttribute('data-root-client-width', String(width));
"#,
    );
    let out = directory.path().join("root-client-width.json");
    let report = directory.path().join("root-client-width-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    let client_width = reads
        .iter()
        .find(|entry| entry["api"] == "clientWidth" && entry["xpath"] == "/html[1]")
        .expect("root clientWidth read");
    assert_eq!(client_width["status"], "known", "{reads:?}");
    assert_eq!(client_width["answer"], 390, "{client_width}");
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = find_element_by_class(&root, "host").expect("host");
    assert_eq!(
        host["props"]["data-root-client-width"]["value"], "390",
        "{host}"
    );
}

fn document_metrics(css: &str, content: &str, change: &str, standards: bool) -> String {
    let directory = tempfile::tempdir().expect("fixture");
    let script = r#"
const style = document.createElement('style');
style.textContent = 'html,body{margin:0;padding:0}CSS';
document.head.appendChild(style);
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
root.className = 'host';
root.innerHTML = 'CONTENT';
document.body.appendChild(root);
const html = document.documentElement;
const sizes = () => [html.scrollWidth,html.scrollHeight];
const answers = [html.clientWidth,html.clientHeight,...sizes()];
CHANGE
root.dataset.sizes = answers.join(',');
"#
    .replace("CSS", css)
    .replace("CONTENT", content)
    .replace("CHANGE", change);
    write_fixture(directory.path(), &script);
    if !standards {
        let file = directory.path().join("project/dist/index.html");
        let html = fs::read_to_string(&file).expect("html");
        fs::write(file, html.replace("<!doctype html>", "")).expect("quirks");
    }
    let out = directory.path().join("expanded.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = find_element_by_class(&root, "host").expect("host");
    let info = report_json(&report);
    let counts = &info["measurementReads"]["viewportScrollReads"];
    let answers = host["props"]["data-sizes"]["value"]
        .as_str()
        .expect("answers")
        .split(',')
        .skip(2)
        .collect::<Vec<_>>();
    for (index, axis, missing) in [(0, "width", "unknownWidth"), (1, "height", "unknownHeight")] {
        assert_eq!(counts[axis], answers.len() / 2);
        assert_eq!(
            counts[missing],
            answers
                .iter()
                .skip(index)
                .step_by(2)
                .filter(|v| **v == "NaN")
                .count()
        );
    }
    host["props"]["data-sizes"]["value"]
        .as_str()
        .expect("sizes")
        .to_owned()
}

#[test]
fn document_scroll_uses_live_bounds_with_a_viewport_floor() {
    assert_eq!(
        document_metrics(
            "main{height:30px}",
            "",
            "root.style.cssText='height:1100px;width:700px'; answers.push(...sizes());",
            true
        ),
        "390,844,390,844,700,1100"
    );
    assert_eq!(
        document_metrics(
            "body{margin:8px}main{height:1000px;width:500px}",
            "",
            "",
            true
        ),
        "390,844,508,1016"
    );
}

#[test]
fn document_scroll_distinguishes_nested_clips_from_exposed_overflow() {
    assert_eq!(
        document_metrics(
            "section{position:fixed;top:0;left:0;height:1000px;width:800px}",
            "<section></section>",
            "",
            true
        ),
        "390,844,390,844"
    );
    assert_eq!(
        document_metrics(
            "main{height:10px;overflow:hidden}section{position:absolute;top:0;left:0;height:1000px;width:800px}",
            "<section></section>",
            "",
            true
        ),
        "390,844,NaN,NaN"
    );
    for (overflow, expected) in [
        ("hidden", "390,844,390,844"),
        ("visible", "390,844,700,970"),
    ] {
        assert_eq!(
            document_metrics(
                &format!(
                    "main{{height:20px;overflow:{overflow}}}section{{height:970px;width:700px}}"
                ),
                "<section></section>",
                "",
                true
            ),
            expected
        );
    }
}

#[test]
fn document_scroll_proves_each_axis_separately() {
    assert_eq!(
        document_metrics(
            "main{width:700px;height:1000px;margin-bottom:-20px}",
            "",
            "",
            true
        ),
        "390,844,700,NaN"
    );
    assert_eq!(
        document_metrics(
            "main{width:30px;white-space:pre;line-height:20px;height:1000px}",
            "UnbrokenText",
            "",
            true
        ),
        "390,844,NaN,1000"
    );
}

#[test]
fn document_scroll_refuses_ambiguous_or_unbounded_contributions() {
    for css in [
        "main{transform:translateX(500px)}",
        "html{direction:rtl}",
        "body{overflow:hidden}",
        "main{writing-mode:vertical-rl}",
    ] {
        assert_eq!(
            document_metrics(css, "", "", true),
            "390,844,NaN,NaN",
            "{css}"
        );
    }
    assert_eq!(
        document_metrics("main{width:20px}", "Text that can wrap", "", true),
        "390,844,NaN,NaN"
    );
    assert!(document_metrics("main{height:1100px}", "", "", false).ends_with(",NaN,NaN"));
}

#[test]
fn single_line_scroll_height_does_not_fabricate_scroll_width() {
    let html = r#"<!doctype html><html><head><style>
body{margin:0}
section{display:flex;position:relative;width:100px;height:32px;overflow:auto}
article{box-sizing:border-box;display:block;height:100%;width:100%;min-width:0;padding:4px 0}
.line{display:block;white-space:pre;line-height:16px;font-size:12px;padding:4px 0}
span{display:inline-block;vertical-align:top;white-space:pre}
img{display:inline;position:absolute;width:0;height:1em;vertical-align:text-top}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
const pill = '<img alt=""><span>Placeholder</span><br>';
for (const [content,css] of [
  ['AnUnbrokenSequenceThatOverflowsTheAvailableWidth',''],
  [pill,''],
  ['overflow','height:64px'],
  ['txt','white-space:normal'],
  ['a\nb',''],
  ['txt','transform:translateY(20px)'],
  ['<span>first</span><br><br>',''],
  ['<span style="position:relative;top:60px">text</span>',''],
  ['<span style="height:80px">text</span>',''],
  ['<img style="top:120px"><span>text</span><br>','']
]) {
 const port=host.appendChild(document.createElement('section'));
 port.innerHTML='<article><div class="line" style="'+css+'">'+content+'</div></article>';
}
for (const [padding,width,height] of [['right',140,20],['bottom',80,60]]) {
 const port=host.appendChild(document.createElement('section'));
 port.style.setProperty('padding-'+padding,'4px');
 port.innerHTML='<div style="flex:none;width:'+width+'px;height:'+height+'px"></div>';
}
host.dataset.values=Array.from(host.children,p=>[p.scrollHeight,p.scrollWidth].join('/')).join(',');
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    // The zero-space reads below are only proven when the environment rules out
    // classic scrollbar gutters, so the fixture states that fact explicitly.
    let inputs = root.join("inputs.json");
    fs::write(
        &inputs,
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {
                "slots": {},
                "expressions": {},
                "environment": {"language":"en-US","resources":{},"scrollbar":{"type":"overlay"}}
            }}
        }))
        .expect("inputs json"),
    )
    .expect("inputs");
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &[
            "--execution-report",
            path.to_str().expect("report"),
            "--inputs",
            inputs.to_str().expect("inputs"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert_eq!(reads.len(), 24);
    assert_eq!(reads[20]["answer"], 32, "{reads:?}");
    assert_eq!(reads[21]["status"], "unknown");
    assert_eq!(reads[22]["status"], "unknown");
    assert_eq!(reads[23]["answer"], 100);
    for (i, pair) in reads[..20].as_chunks::<2>().0.iter().enumerate() {
        if i < 3 {
            assert_eq!(
                pair[0]["answer"],
                if i == 2 { 76 } else { 32 },
                "case {i}: {pair:?}"
            );
        } else {
            assert_eq!(pair[0]["status"], "unknown", "case {i}: {pair:?}");
        }
        assert_eq!(pair[1]["status"], "unknown", "case {i}: {pair:?}");
    }
    assert_eq!(report["layoutBridge"]["converged"], true);
}
