//! Winning values that the model records without modelling them.

use crate::support::cases::{expand, expand_stylesheet};
use crate::support::model::{element, location, model_components};
use crate::support::values::style_of;
use dui_core::source_model as sm;
use serde_json::json;

#[test]
fn unmodeled_winning_property_records_and_degrades_while_interaction_only_does_not() {
    let sheet = dui_css::StylesheetFile::parse(
        "styles/app.css",
        ".interactive { cursor: pointer; pointer-events: none; user-select: none; will-change: transform; transition-duration: 150ms; } .painted { overflow-anchor: none; }".into(),
    )
    .expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let interactive = element("interactive@0", "button", "interactive", vec![], vec![]);
    let painted = element("painted@0", "div", "painted", vec![], vec![]);
    let root = element("root@0", "main", "", vec![interactive, painted], vec![]);
    let mut source = model_components(
        vec![json!({"id": "root", "name": "root", "location": location(), "root": root})],
        vec![],
        vec![],
    );
    source.files.push(sm::SourceFile {
        path: "styles/app.css".into(),
        language: sm::Language::Css,
        sha256: "0".repeat(64),
        imports: vec![],
    });
    source.files.sort_by(|a, b| a.path.cmp(&b.path));
    source.built_css_cascade = Some(cascade);

    let expanded = expand(&source, Some(1440.0));
    let sm::Node::Element(exp_root) = &expanded.model.components[0].root else {
        panic!("root");
    };
    let sm::Node::Element(exp_interactive) = &exp_root.children[0] else {
        panic!("interactive");
    };
    let sm::Node::Element(exp_painted) = &exp_root.children[1] else {
        panic!("painted");
    };

    assert!(
        exp_interactive
            .unmodeled_style
            .iter()
            .any(|u| u.css_property == "cursor" && !u.affects_paint && !u.affects_layout),
        "cursor must leave a typed non-degrading record: {exp_interactive:#?}"
    );
    assert!(
        exp_interactive
            .unmodeled_style
            .iter()
            .all(|u| !u.affects_paint && !u.affects_layout),
        "interaction-only properties must not mark paint/layout affected: {exp_interactive:#?}"
    );
    assert!(
        exp_interactive.unresolved_style.is_empty(),
        "interaction-only properties must not degrade the element: {exp_interactive:#?}"
    );

    assert!(
        exp_painted
            .unmodeled_style
            .iter()
            .any(|u| u.css_property == "overflow-anchor"
                && u.affects_paint
                && !u.affects_layout
                && u.location.file == "styles/app.css"),
        "overflow-anchor must leave a typed degrading record with source location: {exp_painted:#?}"
    );
    assert!(
        exp_painted
            .unresolved_style
            .iter()
            .any(|u| u.reason == "unmodeled property overflow-anchor"),
        "unmodeled paint/layout property must degrade unresolved_style: {exp_painted:#?}"
    );
    assert_eq!(
        expanded
            .report
            .built_css_cascade
            .elements_degraded_by_unmodeled,
        1
    );
}

#[test]
fn winners_with_an_existing_or_no_effect_leave_only_inert_evidence() {
    let css = "\
        .legible{text-rendering:optimizeLegibility}\
        .fast{text-rendering:optimizeSpeed}\
        .named{isolation:auto;view-transition-name:Hero}\
        .unnamed{view-transition-name:none}";
    let elements = expand_stylesheet(css, &["legible", "fast", "named", "unnamed"]);
    let inert = |element: &sm::Element| {
        element.unresolved_style.is_empty()
            && element
                .unmodeled_style
                .iter()
                .all(|entry| !entry.affects_paint && !entry.affects_layout)
    };
    assert_eq!(
        elements.iter().map(inert).collect::<Vec<_>>(),
        [true, false, true, true],
        "{elements:#?}"
    );
    let isolation = |element: &sm::Element| {
        style_of(element, sm::StyleProperty::Isolation).map(|value| format!("{value:?}"))
    };
    assert!(isolation(&elements[2]).is_some_and(|value| value.contains("isolate")));
    assert_eq!(isolation(&elements[3]), None);
}

#[test]
fn an_inherited_font_size_adjust_nothing_sets_is_its_initial_value() {
    let adjust = |css: &str| {
        let elements = expand_stylesheet(css, &["button"]);
        let button = &elements[0];
        let value = style_of(button, sm::StyleProperty::FontSizeAdjust).cloned();
        let reported = button
            .unmodeled_style
            .iter()
            .any(|entry| entry.css_property == "font-size-adjust");
        (value, reported)
    };
    let none = sm::StyleValue::Keyword {
        value: "none".into(),
    };
    for css in [
        ".button { font: inherit }",
        ".button { font: unset }",
        "main { font: 14px serif } .button { font: inherit }",
    ] {
        assert_eq!(adjust(css), (Some(none.clone()), false), "{css}");
    }
    // Another element may pass its own value on.
    let set = "main { font-size-adjust: 0.5 } .button { font: inherit }";
    assert_eq!(adjust(set), (None, true), "{set}");
}
