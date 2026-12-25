//! Inherited values and the explicit `inherit` keyword.

use crate::support::cases::expand;
use crate::support::model::{
    class, close_static_document, declaration, direct_declaration, element, grid_target, location,
    model, model_components, nested_target,
};
use crate::support::rules::{
    grid_rule, parsed_class_css_rule, rule, unbounded_unknown_sheet, width_rule,
    with_unknown_sheets,
};
use crate::support::values::{assert_border_width_px, assert_keyword, style_value, target};
use dui_core::source_model as sm;
use serde_json::{Value, json};

#[test]
fn proven_inherited_typography_is_materialized_on_children() {
    let child = element("target@0", "span", "child", vec![], vec![]);
    let mut middle = element("middle@0", "div", "middle", vec![child], vec![]);
    middle["style"] = json!([direct_declaration(
        "fontSize",
        json!({"kind":"length","value":20.0,"unit":"px"}),
        "font-size:20px;",
    )]);
    let root = element("root@0", "section", "shell", vec![middle], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(middle) = &root.children[0] else {
        panic!("middle")
    };
    let sm::Node::Element(child) = &middle.children[0] else {
        panic!("child")
    };
    assert!(
        child.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::FontSize
                && matches!(&declaration.value, sm::StyleValue::Length { value, .. } if *value == 20.0)
        }),
        "the child must receive the parent's proven computed font size: {child:#?}"
    );
}

fn svg_font_size_case(font_size: &str, rules: Vec<Value>) -> sm::Element {
    let mut group = element("group@0", "g", "tick", vec![], vec![]);
    group["props"]["fontSize"] = json!({"kind":"literal","value":font_size});
    let image = element("image@0", "svg", "chart", vec![group], vec![]);
    let mut root = element("root@0", "section", "shell", vec![image], vec![]);
    root["style"] = json!([direct_declaration(
        "fontSize",
        json!({"kind":"length","value":0.75,"unit":"rem"}),
        "font-size:0.75rem;",
    )]);
    let mut all_rules = vec![width_rule(
        "r-unused",
        json!({"compounds":[class(&["unused"])]}),
        1,
        42.0,
    )];
    all_rules.extend(rules);
    let expanded = expand(&model(root, all_rules, vec![]), Some(800.0));
    nested_target(&expanded.model, &[0, 0])
}

fn font_size(element: &sm::Element) -> Option<&sm::StyleValue> {
    element
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontSize)
        .map(|declaration| &declaration.value)
}

#[test]
fn svg_presentation_attribute_beats_inherited_font_size() {
    let group = svg_font_size_case("10", vec![]);
    assert!(
        matches!(font_size(&group), Some(sm::StyleValue::Length { value, unit }) if *value == 10.0 && *unit == sm::LengthUnit::Px),
        "the presentation attribute must become a 10px author declaration rather than inherit 0.75rem: {group:#?}"
    );
}

#[test]
fn author_font_size_rule_beats_svg_presentation_attribute() {
    let author = rule(
        "r1",
        "g",
        json!({"compounds":[{"tag":"g"}]}),
        ([0, 0, 1], None, 1, false),
        "font-size",
        vec![json!({"cssProperty":"font-size","value":{"kind":"length","value":12.0,"unit":"px"}})],
        json!(null),
    );
    let group = svg_font_size_case("10", vec![author]);
    assert!(
        matches!(font_size(&group), Some(sm::StyleValue::Length { value, unit }) if *value == 12.0 && *unit == sm::LengthUnit::Px),
        "any author-origin rule must beat the lower precedence presentation attribute: {group:#?}"
    );
}

#[test]
fn untypable_svg_presentation_attribute_is_unresolved_not_inherited() {
    let group = svg_font_size_case("bogus", vec![]);
    assert!(
        matches!(font_size(&group), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "Cannot type SVG presentation attribute value"),
        "the invalid attribute must block inheritance with an unresolved winner: {group:#?}"
    );
}

#[test]
fn explicit_inherit_uses_the_proven_parent_value_for_a_non_inherited_property() {
    let parent_style = vec![direct_declaration(
        "borderRadius",
        json!({"kind":"length","value":0.0,"unit":"px"}),
        "border-radius:0;",
    )];
    let child_style = vec![direct_declaration(
        "borderRadius",
        json!({"kind":"keyword","value":"inherit"}),
        "border-radius:inherit;",
    )];
    let child = element("child@0", "canvas", "child", vec![], child_style);
    let parent = element("parent@0", "div", "parent", vec![child], parent_style);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(parent) = &root.children[0] else {
        panic!("parent")
    };
    let sm::Node::Element(child) = &parent.children[0] else {
        panic!("child")
    };
    let radius = child
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BorderRadius)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(radius, Some(sm::StyleValue::Length { value, .. }) if *value == 0.0),
        "border-radius is not inherited by default, but explicit inherit copies the parent computed value: {child:#?}"
    );
}

#[test]
fn explicit_inherit_uses_the_parent_computed_border_width() {
    let parent_style = vec![
        direct_declaration(
            "borderTopWidth",
            json!({"kind":"length","value":1.0,"unit":"px"}),
            "border-top-width:1px;",
        ),
        direct_declaration(
            "borderTopStyle",
            json!({"kind":"keyword","value":"none"}),
            "border-top-style:none;",
        ),
    ];
    let child_style = vec![direct_declaration(
        "borderTopWidth",
        json!({"kind":"keyword","value":"inherit"}),
        "border-top-width:inherit;",
    )];
    let child = element("child@0", "canvas", "child", vec![], child_style);
    let parent = element("parent@0", "div", "parent", vec![child], parent_style);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(parent) = &root.children[0] else {
        panic!("parent")
    };
    let sm::Node::Element(child) = &parent.children[0] else {
        panic!("child")
    };
    assert_border_width_px(child, sm::StyleProperty::BorderTopWidth, 0.0);
}

#[test]
fn explicit_inherit_uses_the_parent_computed_border_width_keyword() {
    let child = element("child@0", "canvas", "child", vec![], vec![]);
    let parent = element("parent@0", "div", "parent", vec![child], vec![]);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_class_css_rule("r-child-style", 3, "child", "border-style", "solid"),
            parsed_class_css_rule("r-child-width", 4, "child", "border-width", "inherit"),
            parsed_class_css_rule("r-parent-style", 2, "parent", "border-style", "solid"),
            parsed_class_css_rule("r-parent-width", 1, "parent", "border-width", "medium"),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(parent) = &root.children[0] else {
        panic!("parent")
    };
    let sm::Node::Element(child) = &parent.children[0] else {
        panic!("child")
    };
    for property in [
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(parent, property, 3.0);
        assert_border_width_px(child, property, 3.0);
    }
}

#[test]
fn css_wide_inherit_uses_the_proven_inherited_parent_value() {
    let body_rule = rule(
        "r1",
        "body",
        json!({"compounds":[{"tag":"body"}]}),
        ([0, 0, 1], None, 1, false),
        "font-weight",
        vec![json!({"cssProperty":"font-weight","value":{"kind":"number","value":400.0}})],
        json!(null),
    );
    let input_rule = rule(
        "r2",
        "input",
        json!({"compounds":[{"tag":"input"}]}),
        ([0, 0, 1], None, 2, false),
        "font",
        vec![json!({"cssProperty":"font-weight","value":{"kind":"keyword","value":"inherit"}})],
        json!(null),
    );
    let target_decl = declaration("fontWeight", "font-weight");
    let target_node = element("target@0", "input", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![body_rule, input_rule], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let weight = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontWeight)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(weight, Some(sm::StyleValue::Number { value }) if *value == 400.0),
        "font:inherit copies inherit to font-weight, which then uses the body's proven value: {target:#?}"
    );
}

#[test]
fn inherited_keyword_stops_at_an_unproven_intermediate_value() {
    let body_rule = rule(
        "r1",
        "body",
        json!({"compounds":[{"tag":"body"}]}),
        ([0, 0, 1], None, 1, false),
        "font-weight",
        vec![json!({"cssProperty":"font-weight","value":{"kind":"number","value":400.0}})],
        json!(null),
    );
    let middle_style = vec![direct_declaration(
        "fontWeight",
        json!({"kind":"unresolved","text":"var(--weight)","reason":"test uncertainty"}),
        "font-weight:var(--weight);",
    )];
    let child_style = vec![direct_declaration(
        "fontWeight",
        json!({"kind":"keyword","value":"inherit"}),
        "font-weight:inherit;",
    )];
    let child = element("child@0", "span", "child", vec![], child_style);
    let middle = element("middle@0", "div", "middle", vec![child], middle_style);
    let root = element("root@0", "section", "shell", vec![middle], vec![]);
    let expanded = expand(&model(root, vec![body_rule], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(middle) = &root.children[0] else {
        panic!("middle")
    };
    let sm::Node::Element(child) = &middle.children[0] else {
        panic!("child")
    };
    let weight = child
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontWeight)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(weight, Some(sm::StyleValue::Unresolved { .. })),
        "the unproven intermediate font weight makes the inherited value unresolved: {child:#?}"
    );
}

#[test]
fn inherited_keyword_uses_a_proven_intermediate_value() {
    let middle_style = vec![direct_declaration(
        "fontWeight",
        json!({"kind":"number","value":500.0}),
        "font-weight:500;",
    )];
    let child_style = vec![direct_declaration(
        "fontWeight",
        json!({"kind":"keyword","value":"inherit"}),
        "font-weight:inherit;",
    )];
    let child = element("child@0", "span", "child", vec![], child_style);
    let middle = element("middle@0", "div", "middle", vec![child], middle_style);
    let root = element("root@0", "section", "shell", vec![middle], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root")
    };
    let sm::Node::Element(middle) = &root.children[0] else {
        panic!("middle")
    };
    let sm::Node::Element(child) = &middle.children[0] else {
        panic!("child")
    };
    let weight = child
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontWeight)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(weight, Some(sm::StyleValue::Number { value }) if *value == 500.0),
        "the child inherits the intermediate element's proven weight: {child:#?}"
    );
}

#[test]
fn inherited_keyword_walks_absent_intermediate_values_to_the_initial_value() {
    let child_style = vec![
        direct_declaration(
            "fontWeight",
            json!({"kind":"keyword","value":"inherit"}),
            "font-weight:inherit;",
        ),
        direct_declaration(
            "letterSpacing",
            json!({"kind":"keyword","value":"inherit"}),
            "letter-spacing:inherit;",
        ),
    ];
    let child = element("child@0", "span", "child", vec![], child_style);
    let middle = element("middle@0", "div", "middle", vec![child], vec![]);
    let root = element("root@0", "section", "shell", vec![middle], vec![]);
    let dummy = width_rule("r1", json!({"compounds":[class(&["unused"])]}), 1, 1.0);
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let child = nested_target(&expanded.model, &[0, 0]);
    for (property, expected) in [
        (sm::StyleProperty::FontWeight, "400"),
        (sm::StyleProperty::LetterSpacing, "normal"),
    ] {
        let value = child
            .style
            .iter()
            .find(|declaration| declaration.property == property)
            .map(|declaration| &declaration.value);
        let proven = match (value, expected) {
            (Some(sm::StyleValue::Number { value }), "400") => *value == 400.0,
            (Some(sm::StyleValue::Keyword { value }), "normal") => value == "normal",
            _ => false,
        };
        assert!(
            proven,
            "{property:?} must inherit through absent intermediate declarations up to the root initial value: {child:#?}"
        );
    }
}

#[test]
fn visibility_is_inherited_and_child_visible_overrides_hidden_ancestor() {
    let sheet = dui_css::StylesheetFile::parse(
        "styles/app.css",
        ".panel { visibility: hidden; } .panel .badge { visibility: visible; } main { container-type: inline-size; } @container (min-width: 100px) { .uncertain { visibility: hidden; } } .code { tab-size: 4; }".into(),
    )
    .expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let leaf_hidden = element("leaf-hidden@0", "span", "note", vec![], vec![]);
    let badge_visible = element("badge@0", "span", "badge", vec![], vec![]);
    let panel = element(
        "panel@0",
        "div",
        "panel",
        vec![leaf_hidden, badge_visible],
        vec![],
    );
    let uncertain_child = element("uncertain-child@0", "span", "", vec![], vec![]);
    let uncertain = element(
        "uncertain@0",
        "div",
        "uncertain",
        vec![uncertain_child],
        vec![],
    );
    let code_inner = element("code-inner@0", "code", "", vec![], vec![]);
    let code_pre = element("code-pre@0", "pre", "code", vec![code_inner], vec![]);
    let root = element(
        "root@0",
        "main",
        "",
        vec![panel, uncertain, code_pre],
        vec![],
    );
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
    let sm::Node::Element(exp_panel) = &exp_root.children[0] else {
        panic!("panel");
    };
    let sm::Node::Element(exp_leaf) = &exp_panel.children[0] else {
        panic!("leaf");
    };
    let sm::Node::Element(exp_badge) = &exp_panel.children[1] else {
        panic!("badge");
    };
    let sm::Node::Element(exp_uncertain) = &exp_root.children[1] else {
        panic!("uncertain");
    };
    let sm::Node::Element(exp_uncertain_child) = &exp_uncertain.children[0] else {
        panic!("uncertain child");
    };
    let sm::Node::Element(exp_pre) = &exp_root.children[2] else {
        panic!("pre");
    };
    let sm::Node::Element(exp_code) = &exp_pre.children[0] else {
        panic!("code");
    };

    let vis = |el: &sm::Element| {
        el.style
            .iter()
            .find(|d| d.property == sm::StyleProperty::Visibility)
            .map(|d| d.value.clone())
    };
    assert_eq!(
        vis(exp_panel),
        Some(sm::StyleValue::Keyword {
            value: "hidden".into()
        })
    );
    assert_eq!(
        vis(exp_leaf),
        Some(sm::StyleValue::Keyword {
            value: "hidden".into()
        }),
        "child without visibility must inherit hidden from ancestor"
    );
    assert_eq!(
        vis(exp_badge),
        Some(sm::StyleValue::Keyword {
            value: "visible".into()
        }),
        "child with explicit visibility: visible must override hidden ancestor"
    );
    assert!(
        matches!(vis(exp_uncertain), Some(sm::StyleValue::Unresolved { .. })),
        "unresolvable visibility must remain unresolved: {exp_uncertain:#?}"
    );
    assert!(
        matches!(
            vis(exp_uncertain_child),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "child of unresolved visibility must remain unresolved rather than defaulting to visible: {exp_uncertain_child:#?}"
    );
    let tab_size = |el: &sm::Element| {
        el.style
            .iter()
            .find(|d| d.property == sm::StyleProperty::TabSize)
            .map(|d| d.value.clone())
    };
    assert_eq!(
        tab_size(exp_pre),
        Some(sm::StyleValue::Number { value: 4.0 })
    );
    assert_eq!(
        tab_size(exp_code),
        Some(sm::StyleValue::Number { value: 4.0 }),
        "tab-size must inherit into code child"
    );
}

#[test]
fn inherited_box_lengths_require_proven_parent_absence_or_computed_value() {
    use sm::StyleProperty as P;
    let scenario =
        |tag: &str, css: &str, prop: P, specified: Option<&str>, web: bool, unknown: bool| {
            let inner = element("target@0", "div", "card", vec![], vec![]);
            let parent = element("root@0", tag, "shell", vec![inner], vec![]);
            let mut rules = vec![grid_rule("c", 1, css, "inherit")];
            if let Some(value) = specified {
                let mut rule = grid_rule("p", 2, css, value);
                rule["selector"] = json!(".shell");
                rule["selectorAst"] = json!({"compounds":[class(&["shell"])]});
                rules.push(rule);
            }
            let mut source = model(parent, rules, vec![]);
            if web {
                source.extractor.name = "dui-lang-html".to_owned();
                close_static_document(&mut source);
            }
            if unknown {
                source = with_unknown_sheets(source, unbounded_unknown_sheet());
            }
            let child = target(&expand(&source, Some(800.)).model);
            style_value(&child, prop).cloned()
        };
    for (css, prop) in [("width", P::Width), ("height", P::Height)] {
        let resolve = |raw| scenario("div", css, prop, raw, true, false);
        assert_eq!(
            resolve(None),
            Some(sm::StyleValue::Keyword {
                value: "auto".into()
            }),
            "{css}"
        );
        assert_eq!(
            resolve(Some("2em")),
            Some(sm::StyleValue::Length {
                value: 32.,
                unit: sm::LengthUnit::Px
            })
        );
        assert_eq!(
            resolve(Some("50%")),
            Some(sm::StyleValue::Length {
                value: 50.,
                unit: sm::LengthUnit::Percent
            })
        );
        for value in [
            resolve(Some("2ch")),
            scenario("div", css, prop, None, true, true),
            scenario("div", css, prop, None, false, false),
        ] {
            assert!(
                matches!(value, Some(sm::StyleValue::Unresolved { .. })),
                "{css}: {value:?}"
            );
        }
    }
    for (css, prop) in [
        ("margin-bottom", P::MarginBottom),
        ("margin-top", P::MarginTop),
        ("margin-left", P::MarginStart),
        ("margin-right", P::MarginEnd),
        ("padding-top", P::PaddingTop),
        ("padding-bottom", P::PaddingBottom),
        ("padding-left", P::PaddingStart),
        ("padding-right", P::PaddingEnd),
    ] {
        let value = scenario("div", css, prop, None, true, false);
        assert!(
            matches!(
                value,
                Some(sm::StyleValue::Length {
                    value: 0.,
                    unit: sm::LengthUnit::Px
                })
            ),
            "{css}: {value:?}"
        );
    }
    for (tag, raw, web, unknown, expected) in [
        ("div", Some("13px"), true, false, Some(13.)),
        ("body", None, true, false, Some(8.)),
        ("div", Some("2em"), true, false, Some(32.)),
        ("div", Some("2ch"), true, false, None),
        ("div", None, true, true, None),
        ("div", None, false, false, None),
        ("p", None, true, false, Some(16.)),
    ] {
        let value = scenario(tag, "margin-bottom", P::MarginBottom, raw, web, unknown);
        match (&value, expected) {
            (
                Some(sm::StyleValue::Length {
                    value,
                    unit: sm::LengthUnit::Px,
                }),
                Some(px),
            ) => assert_eq!(*value, px),
            (Some(sm::StyleValue::Unresolved { .. }), None) => {}
            _ => panic!("{tag} {raw:?} web={web} unknown={unknown}: {value:?}"),
        }
    }
}

#[test]
fn inherited_spacing_uses_the_parent_font_and_keeps_conditional_spacing_unknown() {
    let parent_rule = |id, order, css, raw| {
        let mut rule = grid_rule(id, order, css, raw);
        rule["selector"] = json!(".shell");
        rule["selectorAst"] = json!({"compounds":[class(&["shell"])]});
        rule
    };
    for conditional in [false, true] {
        let child = element("target@0", "div", "card", vec![], vec![]);
        let parent = element("root@0", "section", "shell", vec![child], vec![]);
        let mut padding = parent_rule("r1", 1, "padding-bottom", "1.5em");
        if conditional {
            padding["when"] =
                json!([{"query":"(prefers-color-scheme: dark)","colorScheme":"dark"}]);
        }
        let mut source = model(
            parent,
            vec![
                padding,
                parent_rule("r2", 2, "font-size", "20px"),
                grid_rule("r3", 3, "font-size", "10px"),
                grid_rule("r4", 4, "padding-bottom", "inherit"),
            ],
            vec![],
        );
        source.extractor.name = "dui-lang-html".to_owned();
        close_static_document(&mut source);
        let child = target(&expand(&source, Some(800.)).model);
        let result = style_value(&child, sm::StyleProperty::PaddingBottom);
        if conditional {
            assert!(
                matches!(result, Some(sm::StyleValue::Unresolved { .. })),
                "{result:?}"
            );
        } else {
            assert!(
                matches!(
                    result,
                    Some(sm::StyleValue::Length {
                        value: 30.,
                        unit: sm::LengthUnit::Px
                    })
                ),
                "{result:?}"
            );
        }
    }
}

#[test]
fn box_resets_require_an_explicit_winning_initial_or_unset() {
    use sm::StyleProperty as P;
    for reset in ["initial", "unset"] {
        for (css, property, expected) in [
            ("box-sizing", P::BoxSizing, "content-box"),
            ("max-width", P::MaxWidth, "none"),
            ("max-height", P::MaxHeight, "none"),
        ] {
            assert_keyword(&grid_target(css, reset), property, expected);
        }
        for (css, property) in [
            ("margin-block-start", P::MarginTop),
            ("margin-block-end", P::MarginBottom),
            ("padding-block-start", P::PaddingTop),
            ("padding-block-end", P::PaddingBottom),
            ("margin-inline-start", P::MarginStart),
            ("margin-inline-end", P::MarginEnd),
            ("padding-inline-start", P::PaddingStart),
            ("padding-inline-end", P::PaddingEnd),
            ("margin-left", P::MarginStart),
            ("margin-right", P::MarginEnd),
            ("margin-top", P::MarginTop),
            ("margin-bottom", P::MarginBottom),
            ("padding-left", P::PaddingStart),
            ("padding-right", P::PaddingEnd),
            ("padding-top", P::PaddingTop),
            ("padding-bottom", P::PaddingBottom),
        ] {
            let target = grid_target(css, reset);
            let value = style_value(&target, property);
            assert!(
                matches!(
                    value,
                    Some(sm::StyleValue::Length {
                        value: 0.,
                        unit: sm::LengthUnit::Px
                    })
                ),
                "{css}: {reset} -> {value:?}"
            );
        }
    }
    for rollback in ["revert", "revert-layer", "inherit"] {
        let target = grid_target("box-sizing", rollback);
        assert_keyword(&target, P::BoxSizing, "content-box");
    }
    assert!(style_value(&grid_target("width", "20px"), P::BoxSizing).is_none());
}

#[test]
fn document_root_proven_font_family_resolves_explicit_inherit() {
    let inherit_rule = rule(
        "r1",
        ".btn",
        json!({"compounds":[class(&["btn"])]}),
        ([0, 1, 0], None, 1, false),
        "font-family",
        vec![json!({"cssProperty":"font-family","value":{"kind":"keyword","value":"inherit"}})],
        json!(null),
    );
    let target_decl = declaration("fontFamily", "font-family");
    let button = element("button@0", "div", "btn", vec![], vec![target_decl]);
    let root = element("root@0", "div", "shell", vec![button], vec![]);
    let mut source = model(root, vec![inherit_rule], vec![]);
    source.document_style = serde_json::from_value(json!({
        "root": {
            "style": [{
                "property":"fontFamily",
                "value":{"kind":"keyword","value":"Inter,\"sans-serif\""},
                "from":{"syntax":"stylesheet","text":"font-family:Inter","location":location()},
            }],
        },
    }))
    .expect("document style");
    // Extraction proves the document shell elements, so their class evidence is closed
    // and no component-local class selector can speculatively match them.
    let mut body_node = element("body@0", "body", "", vec![], vec![]);
    body_node["location"] = json!({"file":"src/test.tsx","line":3,"column":1,"start":20,"end":30});
    let mut html_node = element("html@0", "html", "", vec![body_node], vec![]);
    html_node["location"] = json!({"file":"src/test.tsx","line":2,"column":1,"start":10,"end":40});
    let document: sm::Component = serde_json::from_value(json!({
        "id":"document","name":"document","location":location(),
        "root":html_node,
    }))
    .expect("document component");
    source.components.push(document);
    let expanded = expand(&source, Some(800.0));
    let button = nested_target(&expanded.model, &[0]);
    let value = button
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontFamily)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(value, Some(sm::StyleValue::Keyword { value }) if value.starts_with("Inter")),
        "the explicit inherit must resolve to the document-root proven font family: {button:#?}"
    );
}

#[test]
fn explicit_inherit_stays_unresolved_without_document_root_evidence() {
    let inherit_rule = rule(
        "r1",
        ".btn",
        json!({"compounds":[class(&["btn"])]}),
        ([0, 1, 0], None, 1, false),
        "font-family",
        vec![json!({"cssProperty":"font-family","value":{"kind":"keyword","value":"inherit"}})],
        json!(null),
    );
    let target_decl = declaration("fontFamily", "font-family");
    let button = element("button@0", "div", "btn", vec![], vec![target_decl]);
    let root = element("root@0", "div", "shell", vec![button], vec![]);
    let source = model(root, vec![inherit_rule], vec![]);
    let expanded = expand(&source, Some(800.0));
    let button = nested_target(&expanded.model, &[0]);
    let value = button
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FontFamily)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(value, Some(sm::StyleValue::Unresolved { .. })),
        "without any proven parent or document value, inherit must stay unresolved: {button:#?}"
    );
}

/// An inherited copy of a vector style records that it is inherited, so a drawing can leave
/// it to the instance a `use` makes (SVG 2 §5.6.2). The color of a drawing's elements is one
/// of them, since `currentcolor` paints take it, and such a paint says so. The color of
/// other elements stays unmarked.
#[test]
fn inherited_vector_styles_record_their_inheritance() {
    let inline = |property: &str, value: Value| {
        json!({"property": property, "value": value,
               "from": {"syntax": "inline", "text": property, "location": location()}})
    };
    let stroke = inline(
        "strokePaint",
        json!({"kind": "keyword", "value": "currentcolor"}),
    );
    let path = element("path", "path", "", vec![], vec![stroke]);
    let drawing = element(
        "svg",
        "svg",
        "",
        vec![path],
        vec![inline(
            "fillPaint",
            json!({"kind": "keyword", "value": "none"}),
        )],
    );
    let block = element("block", "div", "", vec![], vec![]);
    let root = element(
        "root",
        "div",
        "",
        vec![drawing, block],
        vec![inline(
            "color",
            json!({"kind": "color", "value": "#ff0000"}),
        )],
    );
    let unrelated = width_rule("r1", json!({"compounds":[class(&["unrelated"])]}), 1, 10.0);
    let expanded = expand(&model(root, vec![unrelated], vec![]), Some(390.0));
    let of = |path: &[usize], property| {
        nested_target(&expanded.model, path)
            .style
            .iter()
            .find(|declaration| declaration.property == property)
            .map(|declaration| (declaration.provenance, declaration.value.clone()))
            .expect("declaration")
    };
    let red = sm::StyleValue::Color {
        value: "#ff0000".into(),
        css: None,
    };
    use sm::{StyleDeclarationProvenance as From, StyleProperty as P};
    assert_eq!(of(&[0, 0], P::FillPaint).0, Some(From::Inherited));
    assert_eq!(of(&[0, 0], P::Color), (Some(From::Inherited), red.clone()));
    assert_eq!(
        of(&[0, 0], P::StrokePaint),
        (Some(From::CurrentColor), red.clone())
    );
    assert_eq!(of(&[1], P::Color), (None, red));
}
