//! Text decoration lines, colours and thickness.

use crate::support::cases::{expand, expand_stylesheet_with_media, expand_with_media};
use crate::support::model::{
    class, close_static_document, declaration, direct_declaration, element, model,
};
use crate::support::rules::{rule, width_rule};
use crate::support::values::{assert_keyword, style_of, style_value, target};
use dui_core::source_model as sm;
use dui_expand::MediaEnvironment;
use serde_json::json;

#[test]
fn text_decoration_inherit_uses_the_parent_computed_value() {
    let parent_rule = rule(
        "r1",
        ".shell",
        json!({"compounds":[class(&["shell"])]}),
        ([0, 1, 0], None, 1, false),
        "text-decoration-line",
        vec![
            json!({"cssProperty":"text-decoration-line","value":{"kind":"keyword","value":"underline"}}),
        ],
        json!(null),
    );
    let inherit_rule = rule(
        "r2",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "text-decoration",
        vec![
            json!({"cssProperty":"text-decoration-line","value":{"kind":"keyword","value":"inherit"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "a",
        "card",
        vec![],
        vec![declaration("textDecorationLine", "text-decoration-line")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![parent_rule, inherit_rule], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let line = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::TextDecorationLine);
    assert!(
        matches!(line.map(|declaration| &declaration.value), Some(sm::StyleValue::Keyword { value }) if value == "underline"),
        "{target:#?}"
    );
}

#[test]
fn text_decoration_longhands_expand_to_model_values() {
    let shorthand_rule = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "text-decoration",
        vec![
            json!({"cssProperty":"text-decoration-line","value":{"kind":"keyword","value":"underline overline"}}),
            json!({"cssProperty":"text-decoration-style","value":{"kind":"keyword","value":"wavy"}}),
            json!({"cssProperty":"text-decoration-color","value":{"kind":"color","value":"#ff0000"}}),
            json!({"cssProperty":"text-decoration-thickness","value":{"kind":"length","value":2.0,"unit":"px"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "span",
        "card",
        vec![],
        vec![
            declaration("textDecorationLine", "text-decoration-line"),
            declaration("textDecorationStyle", "text-decoration-style"),
            declaration("textDecorationColor", "text-decoration-color"),
            declaration("textDecorationThickness", "text-decoration-thickness"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, vec![shorthand_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert_keyword(
        &target,
        sm::StyleProperty::TextDecorationLine,
        "underline overline",
    );
    assert_keyword(&target, sm::StyleProperty::TextDecorationStyle, "wavy");
    assert!(
        matches!(style_value(&target, sm::StyleProperty::TextDecorationColor), Some(sm::StyleValue::Color { value, .. }) if value == "#ff0000"),
        "decoration color expands: {target:#?}"
    );
    assert!(
        matches!(style_value(&target, sm::StyleProperty::TextDecorationThickness), Some(sm::StyleValue::Length { value, unit }) if *value == 2.0 && *unit == sm::LengthUnit::Px),
        "decoration thickness expands: {target:#?}"
    );
}

#[test]
fn text_decoration_currentcolor_uses_the_element_computed_color() {
    let color_rule = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#112233"}})],
        json!(null),
    );
    let decoration_rule = rule(
        "r2",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "text-decoration",
        vec![
            json!({"cssProperty":"text-decoration-line","value":{"kind":"keyword","value":"underline"}}),
            json!({"cssProperty":"text-decoration-color","value":{"kind":"keyword","value":"currentcolor"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "span",
        "card",
        vec![],
        vec![
            declaration("color", "color"),
            declaration("textDecorationColor", "text-decoration-color"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![color_rule, decoration_rule], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    assert!(
        matches!(style_value(&target, sm::StyleProperty::TextDecorationColor), Some(sm::StyleValue::Color { value, .. }) if value == "#112233"),
        "currentcolor resolves against the element color: {target:#?}"
    );
}

#[test]
fn text_decoration_system_color_uses_the_measured_scheme_color() {
    let decoration_rule = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "text-decoration",
        vec![
            json!({"cssProperty":"text-decoration-color","value":{"kind":"keyword","value":"canvastext"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "span",
        "card",
        vec![],
        vec![declaration("textDecorationColor", "text-decoration-color")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![decoration_rule], vec![]);
    close_static_document(&mut source);
    let expanded = expand_with_media(
        &source,
        Some(800.0),
        false,
        MediaEnvironment {
            prefers_color_scheme: Some(sm::ColorScheme::Light),
            ..MediaEnvironment::default()
        },
    );
    let target = target(&expanded.model);
    assert!(
        matches!(style_value(&target, sm::StyleProperty::TextDecorationColor), Some(sm::StyleValue::Color { value, .. }) if value == "#000000"),
        "a system color resolves through the measured light profile: {target:#?}"
    );
}

#[test]
fn text_decoration_shorthand_system_color_survives_compiled_css() {
    let elements = expand_stylesheet_with_media(
        ".system{text-decoration:underline CanvasText}",
        &["system"],
        MediaEnvironment {
            prefers_color_scheme: Some(sm::ColorScheme::Light),
            ..MediaEnvironment::default()
        },
    );
    let target = &elements[0];
    assert!(
        matches!(style_of(target, sm::StyleProperty::TextDecorationColor), Some(sm::StyleValue::Color { value, .. }) if value == "#000000"),
        "the shorthand keyword must survive compiled CSS and resolve in the light scheme: {target:#?}"
    );
    assert!(
        matches!(style_of(target, sm::StyleProperty::TextDecorationLine), Some(sm::StyleValue::Keyword { value }) if value == "underline"),
        "the shorthand line longhand must survive with the color: {target:#?}"
    );
}

#[test]
fn inherited_underline_values_materialize_on_children_and_percentages_stay_relative() {
    let parent_rules = [
        rule(
            "r1",
            ".shell",
            json!({"compounds":[class(&["shell"])]}),
            ([0, 1, 0], None, 1, false),
            "font-size",
            vec![
                json!({"cssProperty":"font-size","value":{"kind":"length","value":20.0,"unit":"px"}}),
            ],
            json!(null),
        ),
        rule(
            "r2",
            ".shell",
            json!({"compounds":[class(&["shell"])]}),
            ([0, 1, 0], None, 2, false),
            "text-underline-offset",
            vec![
                json!({"cssProperty":"text-underline-offset","value":{"kind":"length","value":50.0,"unit":"percent"}}),
            ],
            json!(null),
        ),
        rule(
            "r3",
            ".shell",
            json!({"compounds":[class(&["shell"])]}),
            ([0, 1, 0], None, 3, false),
            "text-underline-position",
            vec![
                json!({"cssProperty":"text-underline-position","value":{"kind":"keyword","value":"under right"}}),
            ],
            json!(null),
        ),
        rule(
            "r4",
            ".shell",
            json!({"compounds":[class(&["shell"])]}),
            ([0, 1, 0], None, 4, false),
            "text-decoration-skip-ink",
            vec![
                json!({"cssProperty":"text-decoration-skip-ink","value":{"kind":"keyword","value":"all"}}),
            ],
            json!(null),
        ),
    ];
    let target_node = element("target@0", "span", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, parent_rules.to_vec(), vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(style_value(&target, sm::StyleProperty::TextUnderlineOffset), Some(sm::StyleValue::Length { value, unit }) if *value == 50.0 && *unit == sm::LengthUnit::Percent),
        "an inherited underline-offset percentage stays relative: {target:#?}"
    );
    assert_keyword(
        &target,
        sm::StyleProperty::TextUnderlinePosition,
        "under right",
    );
    assert_keyword(&target, sm::StyleProperty::TextDecorationSkipInk, "all");
}

#[test]
fn initial_thickness_computes_to_auto() {
    let thickness_rule = rule(
        "r1",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "text-decoration-thickness",
        vec![
            json!({"cssProperty":"text-decoration-thickness","value":{"kind":"keyword","value":"initial"}}),
        ],
        json!(null),
    );
    let target_node = element(
        "target@0",
        "span",
        "card",
        vec![],
        vec![declaration(
            "textDecorationThickness",
            "text-decoration-thickness",
        )],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, vec![thickness_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert_keyword(&target, sm::StyleProperty::TextDecorationThickness, "auto");
    assert_eq!(expanded.report.refinement_values_removed, 0);
}

#[test]
fn legacy_unresolved_decoration_is_not_reparsed_from_text() {
    let old = direct_declaration(
        "textDecorationThickness",
        json!({"kind":"unresolved", "text":"from-font", "reason":"font metrics unavailable",
               "refinement":{"kind":"keyword","value":"from-font"}}),
        "text-decoration-thickness:from-font;",
    );
    let node = element("target@0", "span", "card", vec![], vec![old]);
    let root = element("root@0", "section", "shell", vec![node], vec![]);
    let mut source = model(root, vec![], vec![]);
    source.built_css_cascade = None;
    let expanded = expand(&source, Some(800.0));
    assert!(matches!(
        style_value(&target(&expanded.model), sm::StyleProperty::TextDecorationThickness),
        Some(sm::StyleValue::Unresolved { refinement: None, text, .. }) if text == "from-font"
    ));
    assert_eq!(expanded.report.refinement_values_removed, 1);
}

#[test]
fn explicit_inherited_decoration_thickness_freezes_the_parent_font_relative_length() {
    let child_style = vec![
        direct_declaration(
            "fontSize",
            json!({"kind":"length","value":10.0,"unit":"px"}),
            "font-size:10px;",
        ),
        direct_declaration(
            "textDecorationThickness",
            json!({"kind":"keyword","value":"inherit"}),
            "text-decoration-thickness:inherit;",
        ),
    ];
    let child = element("child@0", "span", "child", vec![], child_style);
    let parent_style = vec![
        direct_declaration(
            "fontSize",
            json!({"kind":"length","value":20.0,"unit":"px"}),
            "font-size:20px;",
        ),
        direct_declaration(
            "textDecorationThickness",
            json!({"kind":"length","value":0.1,"unit":"em"}),
            "text-decoration-thickness:.1em;",
        ),
    ];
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
    assert!(
        matches!(style_value(child, sm::StyleProperty::TextDecorationThickness), Some(sm::StyleValue::Length { value, unit }) if *value == 2.0 && *unit == sm::LengthUnit::Px),
        "explicit inherit must use the parent's computed 2px thickness rather than scaling .1em again on the child: {child:#?}"
    );
}

#[test]
fn explicit_inherited_decoration_thickness_percentage_stays_relative() {
    let child_style = vec![direct_declaration(
        "textDecorationThickness",
        json!({"kind":"keyword","value":"inherit"}),
        "text-decoration-thickness:inherit;",
    )];
    let child = element("child@0", "span", "child", vec![], child_style);
    let parent_style = vec![
        direct_declaration(
            "fontSize",
            json!({"kind":"length","value":20.0,"unit":"px"}),
            "font-size:20px;",
        ),
        direct_declaration(
            "textDecorationThickness",
            json!({"kind":"length","value":12.5,"unit":"percent"}),
            "text-decoration-thickness:12.5%;",
        ),
    ];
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
    assert!(
        matches!(style_value(child, sm::StyleProperty::TextDecorationThickness), Some(sm::StyleValue::Length { value, unit }) if *value == 12.5 && *unit == sm::LengthUnit::Percent),
        "a percentage thickness inherits as a relative value rather than freezing against the parent font: {child:#?}"
    );
}

#[test]
fn compiled_thickness_keywords_follow_the_winning_declaration() {
    use crate::support::cases::expand_stylesheet;
    use sm::StyleProperty::TextDecorationThickness as thickness;
    let sheet = "
        main { text-decoration-thickness:from-font }
        .plain { text-decoration-line:underline }
        .long { text-decoration:underline; text-decoration-thickness:FROM-FONT }
        .short { text-decoration-thickness:auto; text-decoration:underline from-font }
        .reset { text-decoration-thickness:from-font; text-decoration:underline }
        .none { text-decoration-thickness:from-font; text-decoration:none }
        .win { text-decoration-thickness:from-font!important; text-decoration:underline }
        .var { text-decoration-thickness:var(--width,from-font) }
        .explicit { text-decoration-thickness:inherit }
        .unset { text-decoration-thickness:unset }
        .auto { text-decoration-thickness:9px; text-decoration-thickness:auto }
        .bad { text-decoration-thickness:from-font; text-decoration-thickness:bogus }";
    let elements = expand_stylesheet(
        sheet,
        &[
            "plain", "long", "short", "reset", "none", "win", "var", "explicit", "unset", "auto",
            "bad",
        ],
    );
    assert!(style_value(&elements[0], thickness).is_none());
    for i in [1, 2, 5, 6, 7, 10] {
        assert_keyword(&elements[i], thickness, "from-font");
    }
    for i in [3, 4, 8, 9] {
        assert_keyword(&elements[i], thickness, "auto");
    }
}

#[test]
fn decoration_insets_keep_both_edges_of_the_winning_compiled_declaration() {
    use sm::StyleProperty::{TextDecorationInsetEnd as End, TextDecorationInsetStart as Start};
    let elements = crate::support::cases::expand_stylesheet(
        ".pair { text-decoration-inset: 8px; }
         .pair { text-decoration-inset: -7px 30%; }
         .one { text-decoration-inset: 3px; }
         .automatic { text-decoration-inset: auto; }
         .bounded { text-decoration-inset: 0px clamp(1px, 3px, 6px); }",
        &["pair", "one", "automatic", "bounded", "absent"],
    );
    let edges = |i: usize| {
        let find = |property| {
            let mut matches = elements[i].style.iter().filter(|d| d.property == property);
            let d = matches.next().expect("missing inset edge");
            assert!(matches.next().is_none());
            assert_eq!(d.from.syntax, sm::StyleSyntax::Stylesheet);
            assert_eq!(d.from.location.file, "styles/app.css");
            d
        };
        let (start, end) = (find(Start), find(End));
        assert_eq!(start.from, end.from);
        assert!(
            !elements[i]
                .unmodeled_style
                .iter()
                .any(|e| e.css_property == "text-decoration-inset")
        );
        (&start.value, &end.value)
    };
    let (left, right) = edges(0);
    assert!(matches!(
        left,
        sm::StyleValue::Length {
            value: -7.0,
            unit: sm::LengthUnit::Px
        }
    ));
    assert!(matches!(
        right,
        sm::StyleValue::Length {
            value: 30.0,
            unit: sm::LengthUnit::Percent
        }
    ));
    let (a, b) = edges(1);
    assert_eq!(a, b);
    assert!(matches!(
        a,
        sm::StyleValue::Length {
            value: 3.0,
            unit: sm::LengthUnit::Px
        }
    ));
    let (a, b) = edges(2);
    assert_eq!(a, b);
    assert!(matches!(a,sm::StyleValue::Keyword{value} if value=="auto"));
    assert!(matches!(edges(3).1, sm::StyleValue::Clamp { .. }));
    assert!(
        !elements[4]
            .style
            .iter()
            .any(|d| matches!(d.property, Start | End))
    );
}
