//! Built stylesheet declarations that reach the expanded style.

use super::support::{
    built_css_rule, built_css_source, component, custom_property_rule, element,
    empty_built_css_cascade, expand, expand_with_built_css_rules, find_element, length_parts,
    model, root_component, style_declaration, style_value, text,
};
use dui_core::source_model as sm;
use serde_json::json;
use std::collections::BTreeMap;

fn transform_origin_rule(id: &str, order: u32, value: &str) -> sm::BuiltCssRule {
    let (selector_ast, specificity, match_limits) = dui_css::parse_selector("div");
    let text = format!("transform-origin: {value}");
    sm::BuiltCssRule {
        id: id.into(),
        selector: "div".into(),
        selector_ast,
        specificity,
        layer: None,
        source_order: order,
        important: false,
        when: Vec::new(),
        containers: Vec::new(),
        match_limits: match_limits.into_iter().collect(),
        declarations: vec![dui_css::expand_declaration(
            "transform-origin",
            value,
            false,
            built_css_source(&text),
        )],
    }
}

#[test]
fn built_word_break_inherits_and_unknown_values_stay_unresolved() {
    for value in ["break-all", "normal", "keep-all", "auto-phrase", "manual"] {
        let mut source = model(vec![component(
            "root",
            element("root@0", "div", vec![element("root@1", "span", vec![])]),
            vec![],
        )]);
        source.extractor.name = "dui-lang-html".into();
        let rule = custom_property_rule("break", 1, "word-break", value);
        source.built_css_cascade = Some(sm::BuiltCssCascade {
            candidate_sets: vec![sm::BuiltCssCandidateSet {
                id: "expanded-element-candidates".into(),
                rule_ids: vec![rule.id.clone()],
            }],
            rules: vec![rule],
            ..empty_built_css_cascade()
        });
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let root = &root_component(&expanded.model).root;
        let child = find_element(root, "span").expect("child");
        let inherited = style_value(child, sm::StyleProperty::WordBreak);
        if value == "manual" {
            assert!(matches!(inherited, sm::StyleValue::Unresolved { .. }));
        } else {
            assert!(
                matches!(inherited, sm::StyleValue::Keyword { value: actual } if actual == value)
            );
        }
    }
}

#[test]
fn built_length_math_winner_stays_a_typed_expression() {
    let expanded = expand_with_built_css_rules(vec![built_css_rule(
        "width-math",
        0,
        "width",
        "min(16rem, calc((100vw - 100%) / 2 - 10px))",
    )]);
    let root = &root_component(&expanded.model).root;
    let root = find_element(root, "div").expect("root element");
    let value = style_value(root, sm::StyleProperty::Width);
    let sm::StyleValue::LengthExpression { expression } = value else {
        panic!("expected typed width expression: {value:?}");
    };
    assert!(matches!(expression, sm::LengthExpressionNode::Min { .. }));
}

#[test]
fn transform_origin_cascade_winner_projects_both_model_axes() {
    let expanded = expand_with_built_css_rules(vec![
        transform_origin_rule("r0", 0, "left top"),
        transform_origin_rule("r1", 1, "25% 10px"),
    ]);
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    assert_eq!(
        length_parts(style_value(root, sm::StyleProperty::TransformOriginX)),
        (25.0, sm::LengthUnit::Percent)
    );
    assert_eq!(
        length_parts(style_value(root, sm::StyleProperty::TransformOriginY)),
        (10.0, sm::LengthUnit::Px)
    );
}

#[test]
fn transform_origin_cascade_projects_keyword_and_three_value_forms() {
    let expanded =
        expand_with_built_css_rules(vec![transform_origin_rule("r-origin", 0, "right 20% 5px")]);
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    assert_eq!(
        length_parts(style_value(root, sm::StyleProperty::TransformOriginX)),
        (100.0, sm::LengthUnit::Percent)
    );
    assert_eq!(
        length_parts(style_value(root, sm::StyleProperty::TransformOriginY)),
        (20.0, sm::LengthUnit::Percent)
    );
}

#[test]
fn transform_origin_custom_property_substitution_projects_both_axes() {
    let expanded = expand_with_built_css_rules(vec![
        custom_property_rule("r0", 0, "--origin", "right 20%"),
        transform_origin_rule("r1", 1, "var(--origin)"),
    ]);
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    assert_eq!(
        length_parts(style_value(root, sm::StyleProperty::TransformOriginX)),
        (100.0, sm::LengthUnit::Percent)
    );
    assert_eq!(
        length_parts(style_value(root, sm::StyleProperty::TransformOriginY)),
        (20.0, sm::LengthUnit::Percent)
    );
}

#[test]
fn transform_origin_calc_projects_as_a_typed_length_expression() {
    let expanded = expand_with_built_css_rules(vec![transform_origin_rule(
        "r-origin",
        0,
        "calc(100% - 10px)",
    )]);
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    let sm::StyleValue::LengthExpression { expression } =
        style_value(root, sm::StyleProperty::TransformOriginX)
    else {
        panic!("TransformOriginX must be a typed length expression")
    };
    let sm::LengthExpressionNode::Sum { terms } = expression else {
        panic!("the calc sum must be preserved")
    };
    assert_eq!(terms.len(), 2, "the 100% term and the negated 10px term");
    assert!(
        matches!(
            terms[0],
            sm::LengthExpressionNode::Dimension {
                value: 100.0,
                unit: sm::LengthUnit::Percent
            }
        ),
        "the first term is the 100% dimension"
    );
}

#[test]
fn html_user_agent_origin_covers_blocks_headings_lists_tables_and_hidden() {
    let mut hidden = element("root@hidden", "div", vec![]);
    hidden["props"] = json!({"hidden":{"kind":"literal","value":true}});
    let tree = element(
        "root@0",
        "div",
        vec![
            element("root@h1", "h1", vec![]),
            element("root@p", "p", vec![]),
            element("root@ul", "ul", vec![element("root@li", "li", vec![])]),
            element(
                "root@table",
                "table",
                vec![element(
                    "root@tbody",
                    "tbody",
                    vec![element(
                        "root@tr",
                        "tr",
                        vec![element("root@th", "th", vec![])],
                    )],
                )],
            ),
            hidden,
            element(
                "root@strong",
                "strong",
                vec![element("root@nested-strong", "strong", vec![])],
            ),
        ],
    );
    let mut source = model(vec![component("root", tree, vec![])]);
    source.extractor.name = "dui-lang-html".into();
    source.built_css_cascade = Some(empty_built_css_cascade());
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let root = &root_component(&expanded.model).root;
    for (tag, display) in [
        ("div", "block"),
        ("h1", "block"),
        ("p", "block"),
        ("ul", "block"),
        ("li", "list-item"),
        ("table", "table"),
        ("tbody", "table-row-group"),
        ("tr", "table-row"),
        ("th", "table-cell"),
    ] {
        let element = find_element(root, tag).expect(tag);
        assert!(
            matches!(style_value(element, sm::StyleProperty::Display), sm::StyleValue::Keyword { value } if value == display),
            "{tag} display"
        );
    }
    let h1 = find_element(root, "h1").expect("h1");
    assert!(
        matches!(style_value(h1, sm::StyleProperty::FontWeight), sm::StyleValue::Number { value } if *value == 700.0)
    );
    assert!(
        matches!(style_value(h1, sm::StyleProperty::FontSize), sm::StyleValue::Length { value, unit: sm::LengthUnit::Em } if *value == 2.0)
    );
    let p = find_element(root, "p").expect("p");
    assert!(
        matches!(style_value(p, sm::StyleProperty::MarginTop), sm::StyleValue::Length { value, unit: sm::LengthUnit::Em } if *value == 1.0)
    );
    let ul = find_element(root, "ul").expect("ul");
    assert!(
        matches!(style_value(ul, sm::StyleProperty::PaddingStart), sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if *value == 40.0)
    );
    let th = find_element(root, "th").expect("th");
    assert!(
        matches!(style_value(th, sm::StyleProperty::TextAlign), sm::StyleValue::Keyword { value } if value == "center")
    );
    let strong = find_element(root, "strong").expect("strong");
    assert!(
        matches!(style_value(strong, sm::StyleProperty::FontWeight), sm::StyleValue::Number { value } if *value == 700.0)
    );
    let Some(sm::Node::Element(nested_strong)) = strong.children.first() else {
        panic!("nested strong element")
    };
    assert!(
        matches!(style_value(nested_strong, sm::StyleProperty::FontWeight), sm::StyleValue::Number { value } if *value == 900.0)
    );
    let sm::Node::Element(root_element) = root else {
        panic!("root element")
    };
    let Some(sm::Node::Element(hidden_element)) = root_element.children.get(4) else {
        panic!("hidden element must remain the fifth child")
    };
    assert!(
        matches!(style_value(hidden_element, sm::StyleProperty::Display), sm::StyleValue::Keyword { value } if value == "none")
    );
}

#[test]
fn html_user_agent_form_controls_reset_inheritance_and_yield_to_author() {
    let mut button = element("root@button", "button", vec![]);
    button["props"] = json!({"type":{"kind":"literal","value":"button"}});
    let tree = element(
        "root@0",
        "div",
        vec![
            button,
            element("root@input", "input", vec![]),
            element(
                "root@select",
                "select",
                vec![element("root@option", "option", vec![])],
            ),
            element("root@textarea", "textarea", vec![]),
        ],
    );
    let mut styled = tree.clone();
    styled["style"] = json!([style_declaration(
        "lineHeight",
        json!({"kind":"length","value":24,"unit":"px"})
    )]);
    let mut source = model(vec![component("root", styled, vec![])]);
    source.extractor.name = "dui-lang-html".into();
    source.built_css_cascade = Some(empty_built_css_cascade());
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let root = &root_component(&expanded.model).root;
    for tag in ["button", "input", "select", "textarea"] {
        let element = find_element(root, tag).expect(tag);
        assert!(
            matches!(style_value(element, sm::StyleProperty::Display), sm::StyleValue::Keyword { value } if value == "inline-block"),
            "{tag} display"
        );
        assert!(
            matches!(style_value(element, sm::StyleProperty::LineHeight), sm::StyleValue::Keyword { value } if value == "normal"),
            "{tag} line-height"
        );
        assert!(
            matches!(style_value(element, sm::StyleProperty::FontSize), sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 13.3333).abs() < 0.001),
            "{tag} font size"
        );
        assert!(
            matches!(style_value(element, sm::StyleProperty::LetterSpacing), sm::StyleValue::Keyword { value } if value == "normal"),
            "{tag} letter spacing"
        );
        assert!(
            matches!(style_value(element, sm::StyleProperty::TextTransform), sm::StyleValue::Keyword { value } if value == "none"),
            "{tag} text transform"
        );
    }
    assert!(
        matches!(style_value(find_element(root, "button").expect("button"), sm::StyleProperty::FontFamily), sm::StyleValue::Keyword { value } if value == "Arial")
    );
    assert!(
        matches!(style_value(find_element(root, "textarea").expect("textarea"), sm::StyleProperty::FontFamily), sm::StyleValue::Keyword { value } if value == "monospace")
    );
    // Measured Chrome 158: a textarea computes `overflow-wrap: break-word` even under an
    // inherited `anywhere`; button, input and select keep the inherited `normal`.
    assert!(
        matches!(style_value(find_element(root, "textarea").expect("textarea"), sm::StyleProperty::OverflowWrap), sm::StyleValue::Keyword { value } if value == "break-word")
    );
    let option = find_element(root, "option").expect("option");
    assert!(
        matches!(style_value(option, sm::StyleProperty::Display), sm::StyleValue::Keyword { value } if value == "block")
    );
    assert!(
        matches!(style_value(option, sm::StyleProperty::PaddingBottom), sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if *value == 1.0)
    );

    let mut authored_button = element("root@button", "button", vec![]);
    authored_button["style"] = json!([style_declaration(
        "lineHeight",
        json!({"kind":"number","value":1.2})
    )]);
    let authored_tree = element("root@0", "div", vec![authored_button]);
    let mut authored = model(vec![component("root", authored_tree, vec![])]);
    authored.extractor.name = "dui-lang-html".into();
    authored.built_css_cascade = Some(empty_built_css_cascade());
    let expanded = expand(&authored, BTreeMap::new()).expect("expansion");
    let button = find_element(&root_component(&expanded.model).root, "button").expect("button");
    assert!(
        matches!(style_value(button, sm::StyleProperty::LineHeight), sm::StyleValue::Number { value } if *value == 1.2)
    );

    let mut hidden_input = element("root@hidden-input", "input", vec![]);
    hidden_input["props"] = json!({"type":{"kind":"literal","value":"hidden"}});
    hidden_input["style"] = json!([style_declaration(
        "display",
        json!({"kind":"keyword","value":"block"})
    )]);
    let hidden_tree = element("root@0", "div", vec![hidden_input]);
    let mut hidden_model = model(vec![component("root", hidden_tree, vec![])]);
    hidden_model.extractor.name = "dui-lang-html".into();
    hidden_model.built_css_cascade = Some(empty_built_css_cascade());
    let expanded = expand(&hidden_model, BTreeMap::new()).expect("expansion");
    let input = find_element(&root_component(&expanded.model).root, "input").expect("input");
    let displays: Vec<_> = input
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::Display)
        .collect();
    assert!(
        displays.len() >= 2,
        "inline display and UA-important display must both stay explicit"
    );
    assert!(
        matches!(displays.last().map(|declaration| &declaration.value), Some(sm::StyleValue::Keyword { value }) if value == "none")
    );

    let bare_tree = element(
        "root@0",
        "div",
        vec![element("root@button", "button", vec![])],
    );
    let mut bare = model(vec![component("root", bare_tree, vec![])]);
    bare.extractor.name = "dui-lang-typescript".into();
    let expanded = expand(&bare, BTreeMap::new()).expect("expansion without author CSS");
    let root = &root_component(&expanded.model).root;
    assert!(
        matches!(style_value(find_element(root, "div").expect("div"), sm::StyleProperty::Display), sm::StyleValue::Keyword { value } if value == "block")
    );
    assert!(
        matches!(style_value(find_element(root, "button").expect("button"), sm::StyleProperty::LineHeight), sm::StyleValue::Keyword { value } if value == "normal")
    );
    assert!(
        expanded
            .model
            .files
            .iter()
            .any(|file| file.path == dui_css::ua::HTML_USER_AGENT_PATH)
    );
}

#[test]
fn a_page_with_only_text_keeps_its_language() {
    for children in [
        vec![],
        vec![text(
            "text@0",
            vec![json!({"kind":"literal","value":"hello"})],
        )],
    ] {
        let mut page = element("html@0", "html", vec![element("body@0", "body", children)]);
        page["props"] = json!({"lang":{"kind":"literal","value":"en"}});
        let mut source = model(vec![component("root", page, vec![])]);
        source.extractor.name = "dui-lang-html".into();
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        sm::validate(&expanded.model).expect("every place is in a file of the model");
    }
}
