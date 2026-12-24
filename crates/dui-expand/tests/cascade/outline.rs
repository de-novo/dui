//! Outlines and the focus ring.

use crate::support::cases::expand;
use crate::support::model::{element, location, model, model_components};
use crate::support::rules::custom_rule;
use crate::support::values::{px, target};
use dui_core::source_model as sm;
use serde_json::json;

fn outline_target(css: &str) -> sm::Element {
    let sheet =
        dui_css::StylesheetFile::parse("styles/app.css", css.into()).expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let ring = element("ring@0", "div", "ring", vec![], vec![]);
    let root = element("root@0", "main", "", vec![ring], vec![]);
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
    let sm::Node::Element(exp_ring) = &exp_root.children[0] else {
        panic!("ring");
    };
    exp_ring.clone()
}

fn outline_value(target: &sm::Element, property: sm::StyleProperty) -> Option<sm::StyleValue> {
    target
        .style
        .iter()
        .find(|declaration| declaration.property == property)
        .map(|declaration| declaration.value.clone())
}

#[test]
fn stylesheet_outline_longhands_are_modeled_not_unmodeled() {
    let ring = outline_target(
        ".ring { outline-width: 2px; outline-style: dashed; outline-color: #112233; outline-offset: -2px; }",
    );
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineWidth)),
        Some(2.0),
        "{ring:#?}"
    );
    assert!(
        matches!(
            outline_value(&ring, sm::StyleProperty::OutlineStyle),
            Some(sm::StyleValue::Keyword { value }) if value == "dashed"
        ),
        "{ring:#?}"
    );
    assert!(
        matches!(
            outline_value(&ring, sm::StyleProperty::OutlineColor),
            Some(sm::StyleValue::Color { ref value, .. }) if value == "#112233"
        ),
        "{ring:#?}"
    );
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineOffset)),
        Some(-2.0),
        "negative offsets are signed lengths: {ring:#?}"
    );
    assert!(
        ring.unmodeled_style
            .iter()
            .all(|entry| !entry.css_property.starts_with("outline")),
        "modeled outline properties must not be recorded as unmodeled: {ring:#?}"
    );
}

#[test]
fn outline_shorthand_decomposes_and_resolves_auto_color_to_currentcolor() {
    let ring = outline_target(".ring { outline: 1px solid red; outline-offset: 2px; }");
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineWidth)),
        Some(1.0),
        "{ring:#?}"
    );
    assert!(
        matches!(
            outline_value(&ring, sm::StyleProperty::OutlineColor),
            Some(sm::StyleValue::Color { ref value, .. }) if value == "#ff0000"
        ),
        "{ring:#?}"
    );
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineOffset)),
        Some(2.0),
        "{ring:#?}"
    );

    // CSS Basic User Interface 4 §4.4: with a concrete non-auto style, the omitted
    // color's initial `auto` computes to currentColor.
    let current = outline_target(".ring { outline: 2px solid; color: #336699; }");
    assert!(
        matches!(
            outline_value(&current, sm::StyleProperty::OutlineColor),
            Some(sm::StyleValue::Color { ref value, .. }) if value == "#336699"
        ),
        "auto must resolve to the element color: {current:#?}"
    );
    assert_eq!(
        px(outline_value(&current, sm::StyleProperty::OutlineWidth)),
        Some(2.0),
        "{current:#?}"
    );
}

#[test]
fn outline_width_keywords_compute_to_reference_lengths() {
    for (keyword, expected) in [("thin", 1.0), ("medium", 3.0), ("thick", 5.0)] {
        let ring = outline_target(&format!(".ring {{ outline: {keyword} solid red; }}"));
        assert_eq!(
            px(outline_value(&ring, sm::StyleProperty::OutlineWidth)),
            Some(expected),
            "{keyword}: {ring:#?}"
        );
    }
    // The shorthand reset of an omitted width is the initial medium, which computes
    // to the same reference length.
    let ring = outline_target(".ring { outline: dashed red; }");
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineWidth)),
        Some(3.0),
        "{ring:#?}"
    );
}

#[test]
fn outline_auto_is_the_focus_ring_in_the_color_of_the_text() {
    let ring = outline_target(".ring { outline-style: auto; outline-width: 1px; }");
    assert!(
        matches!(
            outline_value(&ring, sm::StyleProperty::OutlineStyle),
            Some(sm::StyleValue::Keyword { ref value }) if value == "auto"
        ),
        "{ring:#?}"
    );
    // Measured in Chrome: the omitted color is that of the text.
    let shorthand = outline_target(".ring { outline: 2px auto; color: #336699; }");
    assert!(
        matches!(
            outline_value(&shorthand, sm::StyleProperty::OutlineColor),
            Some(sm::StyleValue::Color { ref value, .. }) if value == "#336699"
        ),
        "{shorthand:#?}"
    );
    assert_eq!(
        px(outline_value(&shorthand, sm::StyleProperty::OutlineWidth)),
        Some(2.0),
        "{shorthand:#?}"
    );
}

#[test]
fn an_element_that_may_get_attributes_later_has_no_focus_ring() {
    // HTML §6.6.7: only `autofocus` gives a loaded page a focus. A script that may add
    // attributes is no reason to doubt the outline of every element.
    let ring = element("ring@0", "button", "ring", vec![], vec![]);
    let root = element("root@0", "main", "", vec![ring], vec![]);
    let space = json!({"kind":"length","unit":"px","value":12.0});
    let rule = custom_rule("r1", "parent", 1, false, None, "--gap", space);
    let mut source = model(root, vec![rule], vec![]);
    let sm::Node::Element(root) = &mut source.components[0].root else {
        panic!("root");
    };
    root.prop_sources =
        vec![serde_json::from_value(json!({"kind":"opaque","text":"rest"})).expect("spread")];
    let ring = target(&expand(&source, Some(800.0)).model);
    let outline = outline_value(&ring, sm::StyleProperty::OutlineStyle);
    assert!(outline.is_none(), "{outline:?}");
}

#[test]
fn a_pseudo_class_of_another_browser_makes_its_rule_invalid() {
    // Selectors 4 §3.9. Chrome has no `:-moz-focusring`, so it ignores the rule.
    let ring = outline_target(".ring:-moz-focusring:where(:not(iframe)) { outline: auto; }");
    let outline = outline_value(&ring, sm::StyleProperty::OutlineStyle);
    assert!(outline.is_none(), "{outline:?}");
}

#[test]
fn outline_none_is_distinguished_from_unknown() {
    let ring = outline_target(".ring { outline: none; }");
    assert!(
        matches!(
            outline_value(&ring, sm::StyleProperty::OutlineStyle),
            Some(sm::StyleValue::Keyword { value }) if value == "none"
        ),
        "outline:none must be a modeled none, not an unknown: {ring:#?}"
    );
    // CSS Basic User Interface 4 removed the zero-width special case (csswg issue
    // 11494): the reference engine keeps the initial medium thickness, which computes
    // to its reference length even though nothing is painted.
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineWidth)),
        Some(3.0),
        "{ring:#?}"
    );
}

#[test]
fn outline_shorthand_never_writes_outline_offset() {
    let ring = outline_target(".ring { outline-offset: 4px; outline: 1px solid red; }");
    assert_eq!(
        px(outline_value(&ring, sm::StyleProperty::OutlineOffset)),
        Some(4.0),
        "the shorthand must not reset the offset: {ring:#?}"
    );
    let reversed = outline_target(".ring { outline: 1px solid red; outline-offset: -4px; }");
    assert_eq!(
        px(outline_value(&reversed, sm::StyleProperty::OutlineOffset)),
        Some(-4.0),
        "{reversed:#?}"
    );
}
