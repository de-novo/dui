//! Style sheets that scripts add or change take part in the cascade.

use crate::expanded::{
    element_with_id, expanded_root, find_element_by_tag, html_entry_target, style_entries,
    style_length_px,
};
use crate::fixture::{
    html_entry_target_script, run_expand, run_html_entry_expand, write_fixture,
    write_html_entry_execution_fixture,
};
use crate::runtime_fixture::{
    insert_head_fixture_markup, runtime_order_font_size, runtime_style_script,
    runtime_target_script,
};
use serde_json::Value;
use std::{fs, path::Path};

#[test]
fn cssom_inserted_rule_beats_a_presentation_attribute() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_style_script(
            r#"
const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
const target = document.createElementNS('http://www.w3.org/2000/svg', 'g');
target.setAttribute('font-size', '10');
target.setAttribute('class', 'runtime-font-target');
svg.appendChild(target);
window.__duiTarget = svg;
const style = document.createElement('style');
document.head.appendChild(style);
style.sheet.insertRule('.runtime-font-target { font-size: 12px; }', 0);
"#,
        ),
    );
    let out = directory.path().join("cssom-cascade.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let group = find_element_by_tag(&root, "g").expect("executed svg g");
    let font_size = style_entries(group, "fontSize")
        .into_iter()
        .find_map(style_length_px);
    assert_eq!(
        font_size,
        Some(12.0),
        "{}",
        serde_json::to_string_pretty(group).unwrap_or_default()
    );
}

#[test]
fn runtime_text_style_participates_in_stylesheet_order() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_style_script(
            r#"
const target = document.createElement('span');
target.setAttribute('class', 'runtime-order-target');
target.textContent = 'ordered';
window.__duiTarget = target;
const first = document.createElement('style');
first.textContent = '.runtime-order-target { font-size: 11px; }';
document.head.appendChild(first);
const second = document.createElement('style');
second.textContent = '.runtime-order-target { font-size: 17px; }';
document.head.appendChild(second);
"#,
        ),
    );
    let out = directory.path().join("runtime-order.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = find_element_by_tag(&root, "span").expect("executed span");
    let font_size = style_entries(target, "fontSize")
        .into_iter()
        .find_map(style_length_px);
    assert_eq!(
        font_size,
        Some(17.0),
        "{}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
}

#[test]
fn inline_svg_style_participates_in_document_order_and_namespaces() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_style_script(
            r#"
const shell = document.createElement('div');
const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
svg.setAttribute('viewBox', '0 0 10 10');
const defs = document.createElementNS('http://www.w3.org/2000/svg', 'defs');
const svgStyle = document.createElementNS('http://www.w3.org/2000/svg', 'style');
svgStyle.textContent = '@namespace url(http://www.w3.org/2000/svg); .svg-order-target { font-size: 23px; } text { letter-spacing: 2px; }';
defs.appendChild(svgStyle);
svg.appendChild(defs);
const svgText = document.createElementNS('http://www.w3.org/2000/svg', 'text');
svgText.setAttribute('id', 'svg-order-target');
svgText.setAttribute('class', 'svg-order-target');
svgText.textContent = 'SVG text';
svg.appendChild(svgText);
shell.appendChild(svg);
const htmlStyle = document.createElement('style');
htmlStyle.textContent = '.svg-order-target { font-size: 11px; opacity: 0.5; } text { margin-top: 5px; }';
shell.appendChild(htmlStyle);
const htmlText = document.createElement('text');
htmlText.setAttribute('id', 'html-type-probe');
htmlText.textContent = 'HTML text';
shell.appendChild(htmlText);
window.__duiTarget = shell;
"#,
        ),
    );
    let out = directory.path().join("svg-inline-style.json");
    let report = directory.path().join("svg-inline-style-execution.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("utf-8 report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let svg_text = element_with_id(&root, "svg-order-target").expect("svg text");
    let html_text = element_with_id(&root, "html-type-probe").expect("html text");
    let length = |element: &Value, property: &str| {
        style_entries(element, property)
            .into_iter()
            .find_map(style_length_px)
    };
    let number = |element: &Value, property: &str| {
        style_entries(element, property)
            .into_iter()
            .find_map(|entry| entry["value"]["value"].as_f64())
    };
    assert_eq!(
        length(svg_text, "fontSize"),
        Some(11.0),
        "the later HTML sheet wins the shared declaration: {}",
        serde_json::to_string_pretty(svg_text).unwrap_or_default()
    );
    assert_eq!(
        length(svg_text, "letterSpacing"),
        Some(2.0),
        "the SVG sheet's own winner is resolved: {}",
        serde_json::to_string_pretty(svg_text).unwrap_or_default()
    );
    assert_eq!(number(svg_text, "opacity"), Some(0.5), "{svg_text}");
    assert_eq!(
        length(html_text, "marginTop"),
        Some(5.0),
        "the HTML sheet's type selector still matches an HTML element after the SVG sheet: {}",
        serde_json::to_string_pretty(html_text).unwrap_or_default()
    );
    assert!(
        style_entries(html_text, "letterSpacing")
            .into_iter()
            .all(|entry| style_length_px(entry) != Some(2.0)),
        "the SVG sheet's namespace must not qualify the HTML element: {}",
        serde_json::to_string_pretty(html_text).unwrap_or_default()
    );
    let execution: Value = serde_json::from_slice(&fs::read(&report).expect("execution report"))
        .expect("execution report json");
    let sheets = execution["stylesheets"]
        .as_array()
        .expect("stylesheet evidence");
    let svg_sheet = sheets
        .iter()
        .find(|sheet| {
            sheet["kind"] == "style"
                && sheet["ownerXpath"]
                    .as_str()
                    .is_some_and(|xpath| xpath.contains("/svg"))
        })
        .expect("svg style sheet evidence");
    assert_eq!(svg_sheet["status"], "readable", "{svg_sheet}");
    assert_eq!(svg_sheet["source"], "element-text", "{svg_sheet}");
    assert!(
        svg_sheet["cssText"]
            .as_str()
            .unwrap_or_default()
            .contains(".svg-order-target"),
        "{svg_sheet}"
    );
}

#[test]
fn unreadable_runtime_stylesheet_degrades_cascade_winners_to_unresolved() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_style_script(
            r#"
const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
const target = document.createElementNS('http://www.w3.org/2000/svg', 'g');
target.setAttribute('font-size', '10');
target.setAttribute('class', 'runtime-font-target');
svg.appendChild(target);
window.__duiTarget = svg;
const style = document.createElement('style');
document.head.appendChild(style);
style.sheet.insertRule('.runtime-font-target { font-size: 12px; }', 0);
const missing = document.createElement('link');
missing.rel = 'stylesheet';
missing.href = 'https://external.invalid/unreadable.css';
document.head.appendChild(missing);
"#,
        ),
    );
    let out = directory.path().join("unreadable-runtime.json");
    let cascade = directory.path().join("unreadable-cascade.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--cascade-report",
            cascade.to_str().expect("utf-8 cascade path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report: Value =
        serde_json::from_slice(&fs::read(&cascade).expect("cascade report")).expect("cascade json");
    assert!(
        report["rows"].as_array().into_iter().flatten().any(|row| {
            row["outcome"] == "unresolved"
                && row["reasons"].to_string().contains("unreadable stylesheet")
                && row["reasons"]
                    .to_string()
                    .contains("https://external.invalid/unreadable.css")
        }),
        "{}",
        serde_json::to_string_pretty(&report).unwrap_or_default()
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let group = find_element_by_tag(&root, "g").expect("executed svg g");
    assert!(
        style_entries(group, "fontSize")
            .into_iter()
            .all(|entry| entry["value"]["kind"] == "unresolved"),
        "{}",
        serde_json::to_string_pretty(group).unwrap_or_default()
    );
}

fn add_map_time_build_cascade(root: &Path, font_size: f64) {
    let model_path = root.join("model/source-model.json");
    let mut model: Value =
        serde_json::from_slice(&fs::read(&model_path).expect("source model")).expect("model json");
    let location =
        serde_json::json!({"file":"dist/assets/build.css","line":1,"column":1,"start":0,"end":1});
    let rule = serde_json::json!({
        "id":"r000001","selector":".runtime-order-target",
        "selectorAst":{"compounds":[{"classes":["runtime-order-target"]}]},
        "specificity":[0,1,0],"sourceOrder":1,"important":false,
        "declarations":[{"cssProperty":"font-size","important":false,
            "longhands":[{"cssProperty":"font-size","value":{"kind":"length","value":font_size,"unit":"px"}}],
            "from":{"syntax":"stylesheet","text":"font-size:build","location":location}}]
    });
    model["builtCssCascade"] = serde_json::json!({
        "version":1,"layers":[],"rules":[rule],
        "candidateSets":[],"matchLimits":[]
    });
    fs::write(model_path, serde_json::to_vec(&model).expect("model json"))
        .expect("source model with build cascade");
}

#[test]
fn initial_only_stylesheets_participate_in_the_execution_cascade() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), &runtime_target_script(""));
    insert_head_fixture_markup(
        directory.path(),
        r#"<style>.runtime-order-target { font-size: 23px; }</style>"#,
    );
    let out = directory.path().join("initial-only.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(runtime_order_font_size(&out), Some(23.0));
}

#[test]
fn prepended_runtime_stylesheet_orders_before_build_css() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
const style = document.createElement('style');
style.textContent = '.runtime-order-target { font-size: 11px; }';
document.head.insertBefore(style, document.head.firstChild);
"#,
        ),
    );
    fs::write(
        directory.path().join("project/dist/assets/build.css"),
        ".runtime-order-target { font-size: 20px; }",
    )
    .expect("build css");
    add_map_time_build_cascade(directory.path(), 20.0);
    insert_head_fixture_markup(
        directory.path(),
        r#"<link rel="stylesheet" href="/assets/build.css">"#,
    );
    let out = directory.path().join("prepended-runtime.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(runtime_order_font_size(&out), Some(20.0));
}

#[test]
fn appended_runtime_stylesheet_orders_after_build_css() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
const style = document.createElement('style');
style.textContent = '.runtime-order-target { font-size: 20px; }';
document.head.appendChild(style);
"#,
        ),
    );
    fs::write(
        directory.path().join("project/dist/assets/build.css"),
        ".runtime-order-target { font-size: 11px; }",
    )
    .expect("build css");
    add_map_time_build_cascade(directory.path(), 11.0);
    insert_head_fixture_markup(
        directory.path(),
        r#"<link rel="stylesheet" href="/assets/build.css">"#,
    );
    let out = directory.path().join("appended-runtime.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(runtime_order_font_size(&out), Some(20.0));
}

#[test]
fn cssom_modified_initial_style_participates_as_a_runtime_sheet() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
const sheet = document.querySelector('style').sheet;
sheet.deleteRule(0);
sheet.insertRule('.runtime-order-target { font-size: 17px; }', 0);
"#,
        ),
    );
    insert_head_fixture_markup(
        directory.path(),
        r#"<style>.runtime-order-target { font-size: 10px; }</style>"#,
    );
    let out = directory.path().join("modified-initial.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(runtime_order_font_size(&out), Some(17.0));
}

#[test]
fn unreadable_initial_stylesheet_degrades_cascade_winners_to_unresolved() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
const style = document.createElement('style');
style.textContent = '.runtime-order-target { font-size: 12px; }';
document.head.appendChild(style);
"#,
        ),
    );
    insert_head_fixture_markup(
        directory.path(),
        r#"<link rel="stylesheet" href="https://external.invalid/initial-font.css">"#,
    );
    let out = directory.path().join("unreadable-initial.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let target = find_element_by_tag(&root, "span").expect("executed span");
    assert!(
        style_entries(target, "fontSize")
            .into_iter()
            .all(|entry| entry["value"]["kind"] == "unresolved"),
        "{}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
}

#[test]
fn html_entry_execution_uses_only_the_settled_documents_referenced_sheets() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_html_entry_execution_fixture(directory.path(), &html_entry_target_script(""));
    let out = directory.path().join("html-entry-cascade.json");
    let (response, stderr) = run_html_entry_expand(directory.path(), &out);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let target = html_entry_target(&out);
    let margin_top = style_entries(&target, "marginTop")
        .into_iter()
        .find_map(style_length_px);
    assert_eq!(
        margin_top,
        Some(18.0),
        "the built sheet supplies 12px, the runtime-inserted sheet overrides it with 18px, and the unreferenced lazy 99px sheet must not apply: {}",
        serde_json::to_string_pretty(&target).unwrap_or_default()
    );
    let padding_top = style_entries(&target, "paddingTop")
        .into_iter()
        .find_map(style_length_px);
    assert_eq!(
        padding_top,
        Some(7.0),
        "executed inline style attributes must keep their CSS declarations: {}",
        serde_json::to_string_pretty(&target).unwrap_or_default()
    );
}

#[test]
fn executed_model_records_the_served_root_for_root_relative_stylesheet_hrefs() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_html_entry_execution_fixture(directory.path(), &html_entry_target_script(""));
    let out = directory.path().join("html-entry-executed-document.json");
    let (response, stderr) = run_html_entry_expand(directory.path(), &out);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded model")).expect("model json");
    let served = directory
        .path()
        .join("html-entry-project/dist")
        .canonicalize()
        .expect("served root");
    let executed = &model["executedDocument"];
    assert_eq!(
        executed["servedRoot"].as_str(),
        url::Url::from_directory_path(&served)
            .ok()
            .as_ref()
            .map(url::Url::as_str),
        "{executed}"
    );
    let document_url = url::Url::parse(executed["url"].as_str().unwrap_or_default())
        .expect("executed document URL");
    let root = expanded_root(&out, "index.html#document");
    let mut hrefs = Vec::new();
    collect_link_hrefs(&root, &mut hrefs);
    assert!(
        hrefs.iter().any(|href| href == "/assets/app.css"),
        "the executed link keeps the document's root-relative href: {hrefs:?}"
    );
    for href in &hrefs {
        let resource = document_url.join(href).expect("href resolves");
        assert_eq!(resource.origin(), document_url.origin(), "{href}");
        let file = url::Url::parse(executed["servedRoot"].as_str().unwrap_or_default())
            .and_then(|root| root.join(resource.path().trim_start_matches('/')))
            .ok()
            .and_then(|file| file.to_file_path().ok())
            .expect("served file path");
        assert!(
            file.is_file(),
            "{href} maps to an existing served file {file:?}"
        );
    }
}

fn collect_link_hrefs(node: &Value, out: &mut Vec<String>) {
    if node["tag"] == "link"
        && let Some(href) = node["props"]["href"]["value"].as_str()
    {
        out.push(href.to_owned());
    }
    for child in node["children"].as_array().into_iter().flatten() {
        collect_link_hrefs(child, out);
    }
}

#[test]
fn html_entry_execution_unreadable_sheet_keeps_cascade_values_unresolved() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_html_entry_execution_fixture(
        directory.path(),
        &html_entry_target_script(
            r#"
const missing = document.createElement('link');
missing.rel = 'stylesheet';
missing.href = '/assets/missing.css';
document.head.appendChild(missing);
"#,
        ),
    );
    let out = directory.path().join("html-entry-unreadable-cascade.json");
    let (response, stderr) = run_html_entry_expand(directory.path(), &out);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let target = html_entry_target(&out);
    let entries = style_entries(&target, "marginTop");
    assert!(
        !entries.is_empty(),
        "the proven sheet still leaves cascade evidence: {}",
        serde_json::to_string_pretty(&target).unwrap_or_default()
    );
    assert!(
        entries
            .into_iter()
            .all(|entry| entry["value"]["kind"] == "unresolved"),
        "an active unreadable sheet must not let a possibly overridden value become fact: {}",
        serde_json::to_string_pretty(&target).unwrap_or_default()
    );
}
