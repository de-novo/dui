//! Selector matching: languages, namespaces and pseudo-classes.

use crate::cascade::build_tree::mark_svg_namespace;
use crate::cascade::document_facts::add_static_synthetic;
use crate::cascade::element_tree::{ElementRecord, ElementTree};
use crate::cascade::evidence::{ClassEvidence, Tri};
use crate::cascade::identity::rule_selector_identity;
use crate::cascade::presentation::svg_presentation_attribute_applies;
use crate::cascade::selectors::matching::{element_namespace_state, match_complex};
use crate::cascade::selectors::state::attr_state;

#[test]
fn static_mount_attributes_are_closed_facts_for_selector_matching() {
    let mut attributes = std::collections::BTreeMap::new();
    attributes.insert("lang".to_owned(), "en".to_owned());
    let fact = dui_core::source_model::DocumentElementFacts {
        tag: "html".into(),
        closed: true,
        classes: vec![],
        attributes,
        location: dui_core::source_model::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 40,
        },
    };
    let mut elements = Vec::new();
    let html = add_static_synthetic(&mut elements, &fact, None);
    let dark_theme = dui_core::source_model::CssAttributeSelector {
        name: "data-theme".into(),
        operator: Some(dui_core::source_model::CssAttributeOperator::Equals),
        value: Some("dark".into()),
        case_insensitive: false,
    };
    let english = dui_core::source_model::CssAttributeSelector {
        name: "lang".into(),
        operator: Some(dui_core::source_model::CssAttributeOperator::Equals),
        value: Some("en".into()),
        case_insensitive: false,
    };
    assert_eq!(attr_state(&elements[html], &dark_theme), Tri::No);
    assert_eq!(attr_state(&elements[html], &english), Tri::Yes);
}

pub(super) fn namespace_test_record(tag: &str, parent: Option<usize>) -> ElementRecord {
    ElementRecord {
        tag: tag.into(),
        opaque_component: false,
        classes: ClassEvidence::Closed(std::collections::BTreeSet::new()),
        attrs: std::collections::BTreeMap::new(),
        unknown_attrs: std::collections::BTreeSet::new(),
        attrs_open: false,
        dynamic_class: false,
        parent,
        children: Vec::new(),
        positional_unknown: false,
        children_unknown: false,
        rendered: Tri::Yes,
        inline_display: false,
        inline_style_possible: true,
        inline_axis_possible: true,
        inline_animation_possible: true,
        inline_logical_size_possible: true,
        inline_container_type_possible: true,
        inline_container_name_possible: true,
        inline_custom_properties: std::collections::BTreeMap::new(),
        inline_animation_declarations: Vec::new(),
        empty: Tri::Yes,
        strong_text: None,
        inline_direction: crate::cascade::directionality::InlineAxis::Absent,
        inline_writing_mode: crate::cascade::directionality::InlineAxis::Absent,
        svg_namespace: false,
        location: None,
        presentation_rule: None,
    }
}

#[test]
fn content_language_uses_nearest_closed_ancestor_and_nested_selectors() {
    let mut tree = ElementTree {
        elements: vec![
            namespace_test_record("html", None),
            namespace_test_record("body", Some(0)),
            namespace_test_record("p", Some(1)),
        ],
        by_id: Default::default(),
        table_identity: crate::cascade::identity::next_table_identity(),
        evaluation_scope: crate::cascade::identity::next_evaluation_scope(),
        subject_index: None,
        autofocus: Default::default(),
        container_inline_sizes: std::collections::BTreeMap::new(),
        font_minimums: None,
        scrollbar: None,
        execution_quiet_ms: None,
        scroll_markers: Default::default(),
    };
    let check = |tree: &ElementTree, index, selector: &str, expected| {
        let (ast, _, _) = dui_css::parse_selector(selector);
        assert_eq!(
            match_complex(
                &ast,
                rule_selector_identity(crate::cascade::identity::next_table_identity(), index),
                tree,
                index,
                0
            ),
            expected,
            "{selector}"
        );
    };
    check(&tree, 2, ":lang(ko)", Tri::Maybe);
    tree.elements[0].attrs.insert("lang".into(), "ko-KR".into());
    check(&tree, 0, ":root:where(:lang(en))", Tri::No);
    check(&tree, 0, ":root:where(:lang(KO))", Tri::Yes);
    check(&tree, 2, "p:lang(ko)", Tri::Yes);
    check(&tree, 2, "p:not(:lang(ko))", Tri::No);
    tree.elements[1]
        .attrs
        .insert("lang".into(), "de-Latn-DE".into());
    check(&tree, 2, ":lang(de-DE)", Tri::Yes);
    check(&tree, 2, ":lang(ko, 'de')", Tri::Yes);
    check(&tree, 2, ":lang(ko)", Tri::No);
    tree.elements[1].attrs.insert("lang".into(), String::new());
    check(&tree, 2, ":lang(ko)", Tri::No);
    check(&tree, 2, r#":lang("")"#, Tri::Yes);
    tree.elements[1].attrs.clear();
    tree.elements[1].attrs_open = true;
    check(&tree, 2, ":lang(ko)", Tri::Maybe);
    tree.elements[2].attrs.insert("lang".into(), "en".into());
    check(&tree, 2, ":lang(en)", Tri::Yes);
    tree.elements[2].unknown_attrs.insert("lang".into());
    check(&tree, 2, ":lang(en)", Tri::Maybe);
    tree.elements[2].unknown_attrs.clear();
    tree.elements[2]
        .attrs
        .insert("xml:lang".into(), "de".into());
    check(&tree, 2, ":lang(en)", Tri::Maybe);
    tree.elements[2].attrs.remove("xml:lang");
    tree.elements[2].attrs.insert("lang".into(), "en_US".into());
    check(&tree, 2, ":lang(en)", Tri::Maybe);
}

#[test]
fn browserless_autofill_pseudo_classes_do_not_match() {
    let tree = ElementTree {
        elements: vec![namespace_test_record("input", None)],
        by_id: Default::default(),
        table_identity: crate::cascade::identity::next_table_identity(),
        evaluation_scope: crate::cascade::identity::next_evaluation_scope(),
        subject_index: None,
        autofocus: Default::default(),
        container_inline_sizes: std::collections::BTreeMap::new(),
        font_minimums: None,
        scrollbar: None,
        execution_quiet_ms: None,
        scroll_markers: Default::default(),
    };
    for (selector, expected) in [
        ("input:autofill", Tri::No),
        ("input:-webkit-autofill", Tri::No),
        ("input:-internal-autofill-selected", Tri::Maybe),
    ] {
        let (ast, _, _) = dui_css::parse_selector(selector);
        assert_eq!(
            match_complex(
                &ast,
                rule_selector_identity(crate::cascade::identity::next_table_identity(), 0),
                &tree,
                0,
                0
            ),
            expected,
            "{selector}"
        );
    }
}

#[test]
fn content_language_range_stops_at_extension_boundaries_and_rejects_unknown_tokens() {
    for (tag, range, result) in [
        ("en-US", "en", Some(true)),
        ("en-US", "eng", Some(false)),
        ("de-Latn-DE", r#""*-DE""#, Some(true)),
        ("de-x-DE", "de-DE", Some(false)),
        ("de-CH", r#""de-*-CH""#, Some(true)),
        ("und", r#""*""#, Some(true)),
        ("", r#""*""#, Some(false)),
        ("", "''", Some(true)),
        ("en", "en-", None),
        ("en", "en,fr", None),
        ("en", "", None),
        ("en", "*", None),
        ("en", "'en", None),
        ("en", "en--US", None),
        ("en", r#"\65 n"#, None),
    ] {
        assert_eq!(
            crate::cascade::selectors::language::language_range_matches(tag, range),
            result,
            "{tag} {range}"
        );
    }
    let file =
        dui_css::StylesheetFile::parse("page.css", ":root:where(:lang(ko)){color:red}".into())
            .expect("CSS");
    let table = dui_css::parse_file(&file).model;
    let attrs = crate::cascade::fingerprint::cascade_relevant_attribute_names(&table);
    assert!(attrs.contains("lang") && attrs.contains("xml:lang"));
}

#[test]
fn canonical_foreign_object_case_returns_children_to_the_html_namespace() {
    let mut elements = vec![
        namespace_test_record("svg", None),
        namespace_test_record("foreignObject", Some(0)),
        namespace_test_record("div", Some(1)),
    ];
    elements[0].children = vec![1];
    elements[1].children = vec![2];
    mark_svg_namespace(&mut elements);
    assert!(elements[0].svg_namespace);
    assert!(elements[1].svg_namespace);
    assert!(!elements[2].svg_namespace);
    let tree = ElementTree {
        subject_index: None,
        autofocus: Default::default(),
        elements,
        by_id: std::collections::BTreeMap::new(),
        table_identity: 0,
        evaluation_scope: 0,
        container_inline_sizes: std::collections::BTreeMap::new(),
        font_minimums: None,
        scrollbar: None,
        execution_quiet_ms: None,
        scroll_markers: Default::default(),
    };
    assert_eq!(
        element_namespace_state(
            &tree,
            2,
            crate::cascade::selectors::matching::HTML_NAMESPACE
        ),
        Tri::Yes
    );
}

#[test]
fn canonical_svg_tag_case_keeps_presentation_attribute_rules() {
    assert!(svg_presentation_attribute_applies(
        "linearGradient",
        "gradientTransform",
        "transform"
    ));
    assert!(!svg_presentation_attribute_applies(
        "linearGradient",
        "transform",
        "transform"
    ));
    assert!(svg_presentation_attribute_applies(
        "foreignObject",
        "width",
        "width"
    ));
}
