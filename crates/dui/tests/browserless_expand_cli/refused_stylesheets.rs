//! Linked resources that are not CSS.

use crate::expanded::{expanded_root, find_element_by_tag, style_entries, style_length_px};
use crate::fixture::{
    run_expand, run_static_expand, write_fixture, write_static_heading_fixture_with_head,
};
use crate::runtime_fixture::{
    insert_head_fixture_markup, runtime_order_font_size, runtime_target_prop, runtime_target_script,
};
use dui_core::source_model::SourceModel;
use dui_layout::{BoxNode, DeterministicTextMeasurer, LayoutInput, layout_model};
use serde_json::Value;
use std::{fs, path::Path};

/// Links a font file as a stylesheet between two CSS sheets, plus a runtime link to the
/// same file whose `load`/`error` event the app records on the target.
fn write_non_css_stylesheet_fixture(root: &Path, standards_mode: bool) {
    write_fixture(
        root,
        &runtime_target_script(
            r#"
const probe = document.createElement('link');
probe.rel = 'stylesheet';
probe.href = '/assets/face.ttf';
probe.addEventListener('load', () => target.setAttribute('data-link-event', 'load'));
probe.addEventListener('error', () => target.setAttribute('data-link-event', 'error'));
document.head.appendChild(probe);
"#,
        ),
    );
    let assets = root.join("project/dist/assets");
    fs::write(
        assets.join("first.css"),
        ".runtime-order-target { font-size: 11px; }",
    )
    .expect("first css");
    fs::write(
        assets.join("second.css"),
        ".runtime-order-target { font-size: 17px; }",
    )
    .expect("second css");
    // Readable as CSS if a document applied it: it would win as the last sheet.
    fs::write(
        assets.join("face.ttf"),
        ".runtime-order-target { font-size: 29px; }",
    )
    .expect("font file");
    insert_head_fixture_markup(
        root,
        r#"<link rel="stylesheet" href="/assets/first.css"><link rel="stylesheet" href="/assets/second.css"><link rel="stylesheet" href="/assets/face.ttf">"#,
    );
    if !standards_mode {
        let html_path = root.join("project/dist/index.html");
        let html = fs::read_to_string(&html_path).expect("fixture html");
        fs::write(&html_path, html.replacen("<!doctype html>", "", 1)).expect("quirks html");
    }
}

#[test]
fn non_css_resource_linked_as_stylesheet_is_refused_in_a_standards_document() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_non_css_stylesheet_fixture(directory.path(), true);
    let out = directory.path().join("refused-sheet.json");
    let cascade = directory.path().join("refused-cascade.json");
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
    // The refused sheet contributes no rules; the other sheets' winner resolves.
    assert_eq!(runtime_order_font_size(&out), Some(17.0));
    assert_eq!(
        runtime_target_prop(&out, "data-link-event").as_deref(),
        Some("error"),
        "a refused stylesheet link fires error, as in a browser"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(&cascade).expect("cascade report")).expect("cascade json");
    let rows = report["rows"].to_string();
    assert!(
        !rows.contains("unreadable stylesheet") && !rows.contains("style evidence missing"),
        "a refused sheet is a failed load, not an unknown sheet: {}",
        serde_json::to_string_pretty(&report).unwrap_or_default()
    );
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded output")).expect("expanded json");
    let failed: Vec<&str> = model["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|diagnostic| diagnostic["code"] == "stylesheet-load-failed")
        .filter_map(|diagnostic| diagnostic["message"].as_str())
        .collect();
    assert!(
        !failed.is_empty()
            && failed
                .iter()
                .all(|message| message.contains("/assets/face.ttf") && message.contains("font/ttf")),
        "the failed load names the href and the served content type: {failed:?}"
    );
    let evidence = model["documentStyle"]["styleEvidence"].to_string();
    assert!(
        !evidence.contains("face.ttf"),
        "a refused sheet is neither readable nor incomplete style evidence: {evidence}"
    );
}

#[test]
fn non_css_resource_linked_as_stylesheet_applies_in_a_quirks_document() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_non_css_stylesheet_fixture(directory.path(), false);
    let out = directory.path().join("quirks-sheet.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    // A quirks-mode document applies a same-origin non-CSS response as a stylesheet.
    assert_eq!(runtime_order_font_size(&out), Some(29.0));
    assert_eq!(
        runtime_target_prop(&out, "data-link-event").as_deref(),
        Some("load")
    );
}

fn write_static_non_css_stylesheet_fixture(root: &Path) {
    let project = root.join("static-project");
    fs::create_dir_all(project.join("assets")).expect("static assets");
    fs::write(
        project.join("index.html"),
        r#"<!doctype html><html><head><title>static stylesheet types</title><link rel="stylesheet" href="/assets/first.css"><link rel="stylesheet" href="/assets/second.css"><link rel="stylesheet" href="/assets/face.ttf"><link rel="stylesheet" href="/assets/empty.css"></head><body><main class="type-target">Static target</main></body></html>"#,
    )
    .expect("static document");
    fs::write(
        project.join("assets/first.css"),
        ".type-target { font-size: 11px; }",
    )
    .expect("first css");
    fs::write(
        project.join("assets/second.css"),
        ".type-target { font-size: 17px; }",
    )
    .expect("second css");
    fs::write(
        project.join("assets/face.ttf"),
        ".type-target { font-size: 29px; }",
    )
    .expect("font bytes");
    fs::write(project.join("assets/empty.css"), "").expect("empty css");
    let model = dui_lang_html::extract(&project, Path::new("index.html")).expect("html model");
    let model_dir = root.join("static-model");
    fs::create_dir_all(&model_dir).expect("static model dir");
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec(&model).expect("model json"),
    )
    .expect("static source model");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("static snapshot");
    fs::write(
        root.join("static-inputs.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {"slots": {}, "expressions": {}}}
        }))
        .expect("inputs json"),
    )
    .expect("static inputs");
}

#[test]
fn static_non_css_stylesheet_is_refused_and_zero_rule_sheet_changes_nothing() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_non_css_stylesheet_fixture(directory.path());
    let out = directory.path().join("static-refused-sheet.json");
    let report_path = directory.path().join("static-refused-cascade.json");
    let (response, stderr) = run_static_expand(
        directory.path(),
        &out,
        &[
            "--cascade-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let root = expanded_root(&out, "index.html#document");
    let target = find_element_by_tag(&root, "main").expect("static main");
    assert_eq!(
        style_entries(target, "fontSize")
            .into_iter()
            .find_map(style_length_px),
        Some(17.0),
        "the refused font response and the ruleless sheet contribute nothing, so the second CSS sheet wins: {}",
        serde_json::to_string_pretty(target).unwrap_or_default()
    );
    let model: Value =
        serde_json::from_slice(&fs::read(&out).expect("expanded model")).expect("model json");
    let failed: Vec<&str> = model["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|diagnostic| diagnostic["code"] == "stylesheet-load-failed")
        .filter_map(|diagnostic| diagnostic["message"].as_str())
        .collect();
    assert!(
        failed
            .iter()
            .any(|message| message.contains("/assets/face.ttf") && message.contains("font/ttf")),
        "the refused sheet names the href and served type: {failed:?}"
    );
    let evidence = model["documentStyle"]["styleEvidence"].to_string();
    assert!(
        !evidence.contains("face.ttf"),
        "a refused sheet is neither readable nor unreadable evidence: {evidence}"
    );
    let report: Value = serde_json::from_slice(&fs::read(&report_path).expect("cascade report"))
        .expect("cascade report json");
    assert_eq!(
        report["styleEvidenceMissing"].as_u64().unwrap_or(0),
        0,
        "{report}"
    );
}

/// The texts that a card of the model at `out` draws, from the top.
fn drawn_texts(out: &Path, width: f64, height: f64) -> String {
    fn collect(node: &BoxNode, texts: &mut Vec<String>) {
        texts.extend(node.text_lines.iter().map(|line| line.text.clone()));
        for child in &node.children {
            collect(child, texts);
        }
    }
    let bytes = fs::read(out).expect("expanded model");
    let model: SourceModel = serde_json::from_slice(&bytes).expect("model");
    let input = LayoutInput {
        component: "index.html#document".to_owned(),
        width,
        height,
        root_font_size: None,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    let tree = layout_model(&model, &input, &mut DeterministicTextMeasurer::default());
    let mut texts = Vec::new();
    collect(&tree.expect("layout").root, &mut texts);
    texts.join("|")
}

#[test]
fn a_page_beside_an_unreadable_sheet_does_not_draw_its_metadata() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_static_heading_fixture_with_head(
        root,
        "document.querySelector('#tab').textContent = 'Orders';",
        r#"<noscript>Turn scripts on</noscript><template>A row</template><script>let inline = 1;</script><script src="site.js"></script>"#,
        "",
        r#"<link rel="stylesheet" href="https://fonts.invalid/face.css"><style>.quiet { color: red }</style>"#,
    );
    let out = root.join("expanded.json");
    let (response, stderr) = run_static_expand(root, &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let tree = expanded_root(&out, "index.html#document");
    // The source of the elements stays, and so does the reason why their style is not known.
    for tag in ["head", "style", "script"] {
        let element = find_element_by_tag(&tree, tag).expect(tag);
        let display = style_entries(element, "display");
        assert!(
            display.iter().any(|entry| {
                entry["value"]["kind"] == "unresolved"
                    && entry["value"]["reason"]
                        .as_str()
                        .is_some_and(|reason| reason.starts_with("unreadable stylesheet"))
            }),
            "{tag}: {display:?}"
        );
    }
    assert!(tree.to_string().contains(".quiet { color: red }"));
    for (width, height) in [(390.0, 844.0), (1440.0, 920.0)] {
        assert_eq!(drawn_texts(&out, width, height), "Examples|Orders");
    }
}
