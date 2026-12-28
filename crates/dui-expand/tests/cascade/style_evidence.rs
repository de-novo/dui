//! Values that lose their proof when a document's stylesheets are incomplete.

use crate::support::cases::expand;
use crate::support::model::{class, declaration, element, location, model};
use crate::support::rules::width_rule;
use crate::support::values::{target, width};
use dui_core::source_model as sm;
use serde_json::{Value, json};

#[test]
fn html_document_evidence_enables_the_user_agent_cascade() {
    let target_node = element("target@0", "button", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let mut source = model(root, vec![dummy], vec![]);
    source.document_style = serde_json::from_value(json!({
        "mountAncestors":[
            {"tag":"html","closed":true,"classes":[],"attributes":{},"location":location()},
            {"tag":"body","closed":true,"classes":[],"attributes":{},"location":location()}
        ]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let text_align = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(text_align, Some(sm::StyleValue::Keyword { value }) if value == "center"),
        "HTML document evidence must include the UA cascade independent of extractor naming: {target:#?}"
    );
}

#[test]
fn missing_style_evidence_degrades_user_agent_values() {
    let target_node = element("target@0", "button", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![], vec![]);
    source.built_css_cascade = None;
    source.screens = serde_json::from_value(json!([{
        "id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":location()
    }]))
    .expect("screens");
    source.document_style = serde_json::from_value(json!({
        "styleEvidence":[{
            "screen":"route:/",
            "observed":["class-attribute","stylesheet-link"]
        }]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let text_align = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(text_align, Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "style evidence missing"),
        "a class-bearing model without cascade evidence must not present the UA default as fact: {target:#?}"
    );
    assert!(
        expanded.report.built_css_cascade.style_evidence_missing > 0,
        "{:#?}",
        expanded.report.built_css_cascade
    );
}

#[test]
fn an_empty_rules_observation_requires_an_executed_document_and_sheet_evidence() {
    let root = element("root@0", "section", "shell", vec![], vec![]);
    let mut source = style_evidence_model(
        root,
        vec![],
        json!({"href":"/assets/app.css","file":"dist/assets/app.css","cascadeFile":"dist/assets/app.css"}),
    );
    source
        .built_css_cascade
        .as_mut()
        .expect("table")
        .candidate_sets
        .clear();
    let missing = |model: &sm::SourceModel| {
        expand(model, Some(800.0))
            .report
            .built_css_cascade
            .style_evidence_missing
            > 0
    };
    let evidence = &mut source
        .document_style
        .as_mut()
        .expect("document")
        .style_evidence[0];
    evidence.observed.extend([
        sm::StyleEvidenceKind::UnprovenScript,
        sm::StyleEvidenceKind::NoAuthorStyleRules,
    ]);
    assert!(
        missing(&source),
        "a static document cannot prove an empty live table"
    );

    source.executed_document = serde_json::from_value(json!({
        "url":"https://dui.local/", "servedRoot":"file:///dist/"
    }))
    .expect("execution");
    assert!(
        !missing(&source),
        "the empty file is present in this execution"
    );
    for kind in [
        sm::StyleEvidenceKind::IncompleteDocument,
        sm::StyleEvidenceKind::StylesheetImport,
    ] {
        let mut partial = source.clone();
        partial
            .document_style
            .as_mut()
            .expect("document")
            .style_evidence[0]
            .observed
            .push(kind);
        assert!(missing(&partial), "{kind:?}");
    }
    let mut missing_table = source.clone();
    missing_table.built_css_cascade = None;
    assert!(missing(&missing_table));
    source
        .files
        .retain(|file| file.path != "dist/assets/app.css");
    assert!(
        missing(&source),
        "a positive observation cannot replace the recorded file"
    );
}

#[test]
fn only_the_observed_route_can_use_the_empty_inventory_of_a_shared_component() {
    let root = element("root@0", "section", "shell", vec![], vec![]);
    let mut source = model(root, vec![], vec![]);
    source
        .built_css_cascade
        .as_mut()
        .expect("table")
        .candidate_sets
        .clear();
    source.screens = serde_json::from_value(json!([
        {"id":"home","name":"home","route":"/","component":"root","origin":"syntax","location":location()},
        {"id":"orders","name":"orders","route":"/orders","component":"root","origin":"syntax","location":location()}
    ])).expect("shared component");
    source.document_style = serde_json::from_value(json!({
        "styleEvidence":[
            {"screen":"home","observed":["unproven-script","no-author-style-rules"]},
            {"screen":"orders","observed":["unproven-script","stylesheet-link"],
             "readableStylesheets":[{"file":"missing.css","href":"/missing.css"}]}
        ]
    }))
    .expect("screen sources");
    for (url, missing) in [
        ("https://dui.local/?source=home", false),
        ("https://dui.local/orders", true),
        ("https://dui.local/#/orders", true),
        ("https://dui.local/other", true),
    ] {
        source.executed_document = serde_json::from_value(json!({
            "url":url,"servedRoot":"file:///dist/"
        }))
        .expect("execution");
        let expanded = expand(&source, Some(800.0));
        assert_eq!(
            expanded.report.built_css_cascade.style_evidence_missing > 0,
            missing,
            "{url}"
        );
    }
}

fn stylesheet_rule_with_file(id: &str, order: u32, file: &str) -> Value {
    let mut rule = width_rule(id, json!({"compounds":[class(&["card"])]}), order, 42.0);
    rule["declarations"][0]["from"]["location"]["file"] = json!(file);
    rule
}

fn style_evidence_model(root: Value, rules: Vec<Value>, readable: Value) -> sm::SourceModel {
    let mut source = model(root, rules, vec![]);
    source.screens = serde_json::from_value(json!([{
        "id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":location()
    }]))
    .expect("screens");
    source.document_style = serde_json::from_value(json!({
        "styleEvidence":[{
            "screen":"route:/",
            "observed":["stylesheet-link"],
            "readableStylesheets":[readable]
        }]
    }))
    .expect("document style");
    for (path, language) in [
        ("browserless-runtime-stylesheet/0001-style.css", "css"),
        ("dist/assets/app.css", "css"),
        ("index.html", "html"),
    ] {
        source.files.push(sm::SourceFile {
            path: path.into(),
            language: match language {
                "css" => sm::Language::Css,
                "html" => sm::Language::Html,
                _ => unreachable!(),
            },
            sha256: "0000000000000000000000000000000000000000000000000000000000000000".into(),
            imports: vec![],
        });
    }
    source
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    source
}

#[test]
fn missing_linked_build_sheet_degrades_runtime_sheet_and_user_agent_values() {
    let target_node = element("target@0", "button", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let runtime_rule = stylesheet_rule_with_file(
        "runtime1",
        1,
        "browserless-runtime-stylesheet/0001-style.css",
    );
    let source = style_evidence_model(
        root,
        vec![runtime_rule],
        json!({"href":"/assets/app.css","file":"dist/assets/app.css"}),
    );
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let text_align = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(text_align, Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "style evidence missing"),
        "a missing linked build sheet must not leave UA facts decided: {target:#?}"
    );
    assert!(
        target.style.iter().all(|declaration| {
            declaration.when.is_some()
                || matches!(&declaration.value, sm::StyleValue::Unresolved { reason, .. } if reason == "style evidence missing")
        }),
        "the unknown sheet can override runtime author winners too: {target:#?}"
    );
    assert!(
        expanded.report.built_css_cascade.style_evidence_missing > 0,
        "{:#?}",
        expanded.report.built_css_cascade
    );
}

#[test]
fn represented_linked_sheet_leaves_cascade_values_unchanged() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let represented = stylesheet_rule_with_file("r1", 1, "dist/assets/app.css");
    let source = style_evidence_model(
        root,
        vec![represented],
        json!({"href":"/assets/app.css","file":"dist/assets/app.css"}),
    );
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "an exactly represented sheet must not degrade its cascade: {target:#?}"
    );
    assert_eq!(expanded.report.built_css_cascade.style_evidence_missing, 0);
}

#[test]
fn runtime_cascade_file_matches_an_inline_sheet_despite_html_offsets() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let represented =
        stylesheet_rule_with_file("r1", 1, "browserless-runtime-stylesheet/0001-style.css");
    let source = style_evidence_model(
        root,
        vec![represented],
        json!({
            "file":"index.html",
            "cascadeFile":"browserless-runtime-stylesheet/0001-style.css",
            "sourceStart":500,
            "sourceEnd":620
        }),
    );
    let expanded = expand(&source, Some(800.0));
    assert_eq!(expanded.report.built_css_cascade.style_evidence_missing, 0);
}

#[test]
fn runtime_sheet_without_style_rules_is_represented_by_its_cascade_file() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let represented =
        stylesheet_rule_with_file("r1", 1, "browserless-runtime-stylesheet/0001-style.css");
    let mut source = style_evidence_model(
        root,
        vec![represented],
        json!({"href":"/assets/fonts.css","file":"dist/assets/fonts.css","cascadeFile":"browserless-runtime-stylesheet/0002-link.css"}),
    );
    source.files.push(sm::SourceFile {
        path: "browserless-runtime-stylesheet/0002-link.css".into(),
        language: sm::Language::Css,
        sha256: "2222222222222222222222222222222222222222222222222222222222222222".into(),
        imports: vec![],
    });
    source
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "a sheet the cascade was built from contributes nothing when it has no style rules: {target:#?}"
    );
    assert_eq!(expanded.report.built_css_cascade.style_evidence_missing, 0);
}

#[test]
fn readable_sheet_without_a_built_cascade_file_stays_missing_evidence() {
    let target_node = element("target@0", "button", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let runtime_rule = stylesheet_rule_with_file(
        "runtime1",
        1,
        "browserless-runtime-stylesheet/0001-style.css",
    );
    // The cascade file is named, but no model file holds the text it would be built from.
    let source = style_evidence_model(
        root,
        vec![runtime_rule],
        json!({"href":"/assets/app.css","file":"dist/assets/app.css","cascadeFile":"browserless-runtime-stylesheet/0007-link.css"}),
    );
    let expanded = expand(&source, Some(800.0));
    assert!(
        expanded.report.built_css_cascade.style_evidence_missing > 0,
        "{:#?}",
        expanded.report.built_css_cascade
    );
}

#[test]
fn content_identical_project_file_alias_counts_as_represented() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let represented = stylesheet_rule_with_file("r1", 1, "dist/assets/app.css");
    let mut source = style_evidence_model(
        root,
        vec![represented],
        json!({"href":"/assets/app.css","file":"assets/app.css"}),
    );
    source.files.push(sm::SourceFile {
        path: "assets/app.css".into(),
        language: sm::Language::Css,
        sha256: "1111111111111111111111111111111111111111111111111111111111111111".into(),
        imports: vec![],
    });
    for file in &mut source.files {
        if file.path == "dist/assets/app.css" {
            file.sha256 = "1111111111111111111111111111111111111111111111111111111111111111".into();
        }
    }
    source
        .files
        .sort_by(|left, right| left.path.cmp(&right.path));
    let expanded = expand(&source, Some(800.0));
    assert_eq!(expanded.report.built_css_cascade.style_evidence_missing, 0);
}

#[test]
fn inline_stylesheet_range_must_overlap_the_cascade_source() {
    let target_node = element("target@0", "button", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let represented_other_inline_sheet = stylesheet_rule_with_file("r1", 1, "index.html");
    let source = style_evidence_model(
        root,
        vec![represented_other_inline_sheet],
        json!({"file":"index.html","sourceStart":500,"sourceEnd":620}),
    );
    let expanded = expand(&source, Some(800.0));
    assert!(
        expanded.report.built_css_cascade.style_evidence_missing > 0,
        "another rule from the HTML file must not prove this inline sheet: {:#?}",
        expanded.report.built_css_cascade
    );
}

#[test]
fn unreadable_document_stylesheet_is_incomplete_not_missing_evidence() {
    let target_node = element("target@0", "button", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![], vec![]);
    source.built_css_cascade = None;
    source.screens = serde_json::from_value(json!([{
        "id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":location()
    }]))
    .expect("screens");
    source.document_style = serde_json::from_value(json!({
        "styleEvidence":[{
            "screen":"route:/",
            "observed":["stylesheet-link"],
            "unreadableStylesheets":[{"href":"https://assets.example.test/site.css","reason":"external stylesheet rules are unavailable without fetching"}]
        }]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let text_align = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(text_align, Some(sm::StyleValue::Keyword { value }) if value == "center"),
        "explicit incomplete evidence must not be treated as silently missing evidence: {target:#?}"
    );
    assert_eq!(expanded.report.built_css_cascade.style_evidence_missing, 0);
}

#[test]
fn unreadable_document_stylesheet_keeps_decided_values_and_screen_marker() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let mut source = model(root, vec![width_rule], vec![]);
    source.screens = serde_json::from_value(json!([{
        "id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":location()
    }]))
    .expect("screens");
    source.document_style = serde_json::from_value(json!({
        "styleEvidence":[{
            "screen":"route:/",
            "observed":["stylesheet-link"],
            "unreadableStylesheets":[{"href":"https://fonts.example.test/sheet.css","reason":"external stylesheet rules are unavailable without fetching"}]
        }]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 42.0),
        "unreadable initial document sheets mark evidence incomplete but do not degrade decided values: {target:#?}"
    );
    let evidence = &expanded
        .model
        .document_style
        .as_ref()
        .expect("document")
        .style_evidence;
    assert_eq!(evidence.len(), 1);
    assert_eq!(evidence[0].screen, "route:/");
    assert_eq!(evidence[0].unreadable_stylesheets.len(), 1);
    assert_eq!(expanded.report.built_css_cascade.style_evidence_missing, 0);
}

#[test]
fn incomplete_document_degrades_user_agent_and_author_values_even_with_cascade_rules() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let represented = stylesheet_rule_with_file("r1", 1, "dist/assets/app.css");
    let mut source = style_evidence_model(
        root,
        vec![represented],
        json!({"href":"/assets/app.css","file":"dist/assets/app.css"}),
    );
    source
        .document_style
        .as_mut()
        .expect("document")
        .style_evidence[0]
        .observed
        .push(sm::StyleEvidenceKind::IncompleteDocument);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        target.style.iter().all(|declaration| {
            declaration.when.is_some()
                || matches!(&declaration.value, sm::StyleValue::Unresolved { reason, .. } if reason == "style evidence missing")
        }),
        "an incompletely parsed HTML document must not leave UA defaults or pre-failure author values decided: {target:#?}"
    );
    assert!(expanded.report.built_css_cascade.style_evidence_missing > 0);
}

#[test]
fn class_attribute_with_only_inline_style_and_no_cascade_marks_style_evidence_missing() {
    let inline_decl = json!({
        "property": "display",
        "value": {"kind": "keyword", "value": "none"},
        "from": {"syntax": "inline", "text": "display: none;", "location": location()}
    });
    let target_node = element("target@0", "button", "card", vec![], vec![inline_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![], vec![]);
    source.built_css_cascade = None;
    source.screens = serde_json::from_value(json!([{
        "id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":location()
    }]))
    .expect("screens");
    source.document_style = serde_json::from_value(json!({
        "styleEvidence":[{
            "screen":"route:/",
            "observed":["class-attribute","style-attribute"]
        }]
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let text_align = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextAlign)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(text_align, Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "style evidence missing"),
        "inline style on one element must not hide missing cascade evidence for class attributes: {target:#?}"
    );
    assert!(expanded.report.built_css_cascade.style_evidence_missing > 0);
}

#[test]
fn unproven_script_without_cascade_degrades_user_agent_values_but_keeps_cascade_when_present() {
    let target_node = element("target@0", "button", "", vec![], vec![]);
    let root = element("root@0", "section", "", vec![target_node], vec![]);
    let mut without_cascade = model(root.clone(), vec![], vec![]);
    without_cascade.built_css_cascade = None;
    without_cascade.screens = serde_json::from_value(json!([{
        "id":"route:/","name":"home","route":"/","component":"root","origin":"syntax","location":location()
    }]))
    .expect("screens");
    without_cascade.document_style = serde_json::from_value(json!({
        "styleEvidence":[{
            "screen":"route:/",
            "observed":["unproven-script"]
        }]
    }))
    .expect("document style");
    let expanded = expand(&without_cascade, Some(800.0));
    assert!(expanded.report.built_css_cascade.style_evidence_missing > 0);

    let represented = stylesheet_rule_with_file("r1", 1, "dist/assets/app.css");
    let mut with_cascade = style_evidence_model(
        root,
        vec![represented],
        json!({"href":"/assets/app.css","file":"dist/assets/app.css"}),
    );
    with_cascade
        .document_style
        .as_mut()
        .expect("document")
        .style_evidence[0]
        .observed
        .push(sm::StyleEvidenceKind::UnprovenScript);
    let expanded_with = expand(&with_cascade, Some(800.0));
    assert_eq!(
        expanded_with
            .report
            .built_css_cascade
            .style_evidence_missing,
        0
    );
}
