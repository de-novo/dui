//! Additive built-CSS cascade table and unresolved-declaration references.
use dui_core::source_model::{self as m, Node, StyleProperty as P, StyleValue as V};
use dui_lang_typescript::extract_with_css;
use std::fs;
use std::path::Path;

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
    fs::write(file, text).expect(path);
}

fn fixture(root: &Path, css: &str) -> m::SourceModel {
    write(
        root,
        "src/App.tsx",
        "export default function Screen() { return <div className=\"card\" />; }\n",
    );
    write(root, "built.css", css);
    extract_with_css(root, Path::new("src/App.tsx"), Some(Path::new("built.css"))).expect("extract")
}

fn screen_root(model: &m::SourceModel) -> &m::Element {
    let screen = model
        .components
        .iter()
        .find(|component| component.name == "Screen")
        .expect("screen");
    let Node::Element(root) = &screen.root else {
        panic!("element root")
    };
    root
}

#[test]
fn unresolved_cascade_references_sound_candidate_rule_ids_once() {
    let model = fixture(
        tempfile::tempdir().expect("temp").path(),
        ".card { color: red; }\n.shell .card { color: blue; }\n",
    );
    let root = screen_root(&model);
    let declaration = root
        .style
        .iter()
        .find(|declaration| declaration.property == P::Color)
        .expect("color");
    let V::Unresolved { reason, .. } = &declaration.value else {
        panic!("unresolved cascade: {declaration:?}")
    };
    assert_eq!(reason, "Cannot prove the winning built CSS cascade");
    let reference = declaration.cascade.as_ref().expect("cascade reference");
    assert_eq!(reference.css_property, "color");
    let table = model.built_css_cascade.as_ref().expect("cascade table");
    assert_eq!(table.version, 1);
    assert_eq!(table.rules.len(), 2, "{table:#?}");
    assert_eq!(reference.candidate_rule_ids.len(), 2);
    for id in &reference.candidate_rule_ids {
        assert!(
            table.rules.iter().any(|rule| &rule.id == id),
            "missing {id}"
        );
    }
    assert!(
        reference
            .incompleteness
            .contains(&m::BuiltCssCascadeIncompleteness::OuterAncestor)
    );
    // The challenger `.shell .card` could match through outer ancestry. Soundness means it is present.
    let ids: Vec<_> = reference
        .candidate_rule_ids
        .iter()
        .map(|id| {
            table
                .rules
                .iter()
                .find(|rule| &rule.id == id)
                .expect("rule")
                .selector
                .as_str()
        })
        .collect();
    assert!(ids.contains(&".shell .card"), "{ids:?}");
}

#[test]
fn impossible_subject_class_is_filtered_but_possible_contextual_rule_is_kept() {
    let model = fixture(
        tempfile::tempdir().expect("temp").path(),
        ".other { color: black; }\n.card { color: red; }\n.shell .card { color: blue; }\n",
    );
    let root = screen_root(&model);
    let declaration = root
        .style
        .iter()
        .find(|declaration| declaration.property == P::Color)
        .expect("color");
    let reference = declaration.cascade.as_ref().expect("cascade reference");
    let table = model.built_css_cascade.as_ref().expect("table");
    let selectors: Vec<_> = reference
        .candidate_rule_ids
        .iter()
        .map(|id| {
            table
                .rules
                .iter()
                .find(|rule| &rule.id == id)
                .expect("rule")
                .selector
                .as_str()
        })
        .collect();
    assert!(
        !selectors.contains(&".other"),
        "impossible own-compound class leaked: {selectors:?}"
    );
    assert!(
        selectors.contains(&".shell .card"),
        "possible outer-ancestor challenger missing: {selectors:?}"
    );
}

#[test]
fn media_and_shorthand_metadata_are_additive_and_valid() {
    let model = fixture(
        tempfile::tempdir().expect("temp").path(),
        "@media (min-width: 700px) and (prefers-color-scheme: dark) { .card { border: 1px solid var(--line); } }\n.shell .card { border-width: 2px; }\n",
    );
    let table = model.built_css_cascade.as_ref().expect("table");
    let media_rule = table
        .rules
        .iter()
        .find(|rule| rule.selector == ".card")
        .expect("media rule");
    assert_eq!(media_rule.when.len(), 1);
    assert_eq!(
        media_rule.when[0].min_width.as_ref().expect("min").value,
        700.
    );
    assert_eq!(media_rule.when[0].color_scheme, Some(m::ColorScheme::Dark));
    let border = &media_rule.declarations[0];
    assert_eq!(border.css_property, "border");
    assert!(
        border
            .longhands
            .iter()
            .any(|longhand| longhand.css_property == "border-top-width")
    );
    assert!(border.longhands.iter().any(
        |longhand| matches!(&longhand.value, V::Unresolved { text, .. } if text == "var(--line)")
    ));
    assert!(model.built_css_cascade.is_some());
}
