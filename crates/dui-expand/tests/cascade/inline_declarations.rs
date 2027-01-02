//! Declarations of inline style objects and strings.

use crate::support::cases::{compiled_variable_case, expand, inline_custom_width_case};
use crate::support::model::{
    class, close_static_document, direct_declaration, element, location, model,
};
use crate::support::rules::{
    custom_rule, rule, unbounded_unknown_sheet, var_width_rule, width_rule, with_unknown_sheets,
};
use crate::support::values::{assert_border_width_px, grid_style_value, target, width};
use dui_core::source_model as sm;
use serde_json::{Value, json};

#[test]
fn inferred_rows_resolve_root_colour_variables_and_utility_colour() {
    let border_custom = custom_rule(
        "r-border",
        "shell",
        1,
        false,
        None,
        "--border",
        json!({"kind":"color","value":"#ffffff17"}),
    );
    let foreground_custom = custom_rule(
        "r-foreground",
        "shell",
        2,
        false,
        None,
        "--foreground",
        json!({"kind":"color","value":"#eeeef0"}),
    );
    let mut base_button = rule(
        "r-base",
        "test",
        json!({"compounds":[{"tag":"button"}]}),
        ([0, 0, 1], Some("base"), 3, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"keyword","value":"inherit"}})],
        json!(null),
    );
    base_button["selector"] = json!("button");
    let mut utility_color = rule(
        "r-color",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], Some("utilities"), 4, false),
        "color",
        vec![
            json!({"cssProperty":"color","value":{"kind":"unresolved","text":"var(--foreground)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    utility_color["selector"] = json!(".card");
    let mut utility_border = rule(
        "r-border-use",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], Some("utilities"), 5, false),
        "border-color",
        vec![
            json!({"cssProperty":"border-color","value":{"kind":"unresolved","text":"var(--border)","reason":"CSS custom property depends on the element cascade environment"}}),
            json!({"cssProperty":"border-top-color","value":{"kind":"unresolved","text":"var(--border)","reason":"CSS custom property depends on the element cascade environment"}}),
            json!({"cssProperty":"border-right-color","value":{"kind":"unresolved","text":"var(--border)","reason":"CSS custom property depends on the element cascade environment"}}),
            json!({"cssProperty":"border-bottom-color","value":{"kind":"unresolved","text":"var(--border)","reason":"CSS custom property depends on the element cascade environment"}}),
            json!({"cssProperty":"border-left-color","value":{"kind":"unresolved","text":"var(--border)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    utility_border["selector"] = json!(".card");
    let style = vec![
        direct_declaration(
            "color",
            json!({"kind":"keyword","value":"inherit"}),
            "color:inherit;",
        ),
        direct_declaration(
            "borderTopColor",
            json!({"kind":"unresolved","text":"var(--border)","reason":"Cannot determine style value from built CSS"}),
            "border-color:var(--border);",
        ),
    ];
    let target_node = element("target@0", "button", "card", vec![], style);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![
            base_button,
            border_custom,
            utility_border,
            utility_color,
            foreground_custom,
        ],
        vec![
            json!({"name":"base","order":0}),
            json!({"name":"utilities","order":1}),
        ],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let color = target
        .style
        .iter()
        .find(|d| d.property == sm::StyleProperty::Color);
    let border = target
        .style
        .iter()
        .find(|d| d.property == sm::StyleProperty::BorderTopColor);
    assert!(
        matches!(color.map(|d| &d.value), Some(sm::StyleValue::Color { value, .. }) if value == "#eeeef0"),
        "{target:#?}"
    );
    assert!(
        matches!(border.map(|d| &d.value), Some(sm::StyleValue::Color { value, .. }) if value == "#ffffff17"),
        "{target:#?}"
    );
}

#[test]
fn place_items_shorthand_participates_in_the_alignment_cascade() {
    let place_items = rule(
        "r-place-items",
        ".place-items-center",
        json!({"compounds":[class(&["place-items-center"])]}),
        ([0, 1, 0], None, 1, false),
        "place-items",
        vec![
            json!({"cssProperty":"align-items","value":{"kind":"keyword","value":"center"}}),
            json!({"cssProperty":"justify-items","value":{"kind":"keyword","value":"center"}}),
        ],
        json!(null),
    );
    let style = vec![
        direct_declaration(
            "display",
            json!({"kind":"keyword","value":"grid"}),
            "display:grid",
        ),
        direct_declaration(
            "alignItems",
            json!({"kind":"unresolved","text":"place-items:center","reason":"Cannot determine style value from built CSS"}),
            "place-items:center",
        ),
    ];
    let target_node = element("target@0", "main", "place-items-center", vec![], style);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, vec![place_items], vec![]), Some(800.0));
    let target = target(&expanded.model);
    let align_items = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::AlignItems)
        .expect("place-items must not be proved absent when it matches");
    assert!(
        matches!(&align_items.value, sm::StyleValue::Keyword { value } if value == "center"),
        "{target:#?}"
    );
    let justify_items = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::JustifyItems)
        .expect("place-items completes justify-items when it matches");
    assert!(
        matches!(&justify_items.value, sm::StyleValue::Keyword { value } if value == "center"),
        "{target:#?}"
    );
    assert_eq!(expanded.report.built_css_cascade.decided_winner, 2);
    assert_eq!(expanded.report.built_css_cascade.decided_absent, 0);
}

#[test]
fn inline_object_custom_property_participates_without_a_stylesheet_rule() {
    let width_rule = var_width_rule("r1", 1, "var(--x, 8px)");
    let (_, target) = inline_custom_width_case(vec![width_rule], "12px");
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );
}

#[test]
fn inline_object_custom_property_follows_normal_and_important_cascade_order() {
    let normal_custom = custom_rule(
        "r1",
        "card",
        1,
        false,
        None,
        "--x",
        json!({"kind":"length","value":6.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = inline_custom_width_case(vec![normal_custom, width_rule], "12px");
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );

    let important_custom = custom_rule(
        "r1",
        "card",
        1,
        true,
        None,
        "--x",
        json!({"kind":"length","value":6.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = inline_custom_width_case(vec![important_custom, width_rule], "12px");
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 6.0),
        "{target:#?}"
    );
}

#[test]
fn legacy_axis_gap_scalar_is_canonicalized_to_the_axis_longhand() {
    let shared_location = json!({"file":"src/test.tsx","line":2,"column":1,"start":2,"end":3});
    let row_gap = json!({
        "kind":"length","value":8,"unit":"px"
    });
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            json!({"property":"gap","value":row_gap,"from":{"syntax":"stylesheet","text":"row-gap:8px","location":shared_location}}),
            json!({"property":"rowGap","value":row_gap,"from":{"syntax":"stylesheet","text":"row-gap:8px","location":shared_location}}),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let expanded = expand(&model(root, vec![width], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        !target
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::Gap),
        "row-gap must not claim the uniform gap scalar: {target:#?}"
    );
    assert!(
        target
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::RowGap),
        "the axis longhand remains represented: {target:#?}"
    );
}

#[test]
fn runtime_border_width_keyword_computes_with_the_runtime_border_style() {
    let mut target_node = element("target@0", "span", "", vec![], vec![]);
    target_node["props"]["style"] = json!({
        "kind":"object","properties":{
            "borderWidth":{"kind":"literal","value":"thick"},
            "borderStyle":{"kind":"literal","value":"solid"}
        }
    });
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let expanded = expand(&model(root, vec![width], vec![]), Some(800.0));
    let target = target(&expanded.model);
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 5.0);
    }
}

#[test]
fn runtime_inline_border_shorthand_applies_omitted_style_resets() {
    let mut target_node = element(
        "target@0",
        "span",
        "",
        vec![],
        vec![json!({
            "property":"borderStyle",
            "value":{"kind":"keyword","value":"solid"},
            "from":{"syntax":"stylesheet","text":"border:0 solid;","location":location()},
        })],
    );
    target_node["props"]["style"] = json!({
        "kind":"object","properties":{"border":{"kind":"literal","value":"medium"}}
    });
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let expanded = expand(&model(root, vec![width], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::BorderStyle
                && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "none")
                && declaration.from.syntax == sm::StyleSyntax::Inline
        }),
        "border: medium resets the omitted border-style longhand to none: {target:#?}"
    );
    for property in [
        sm::StyleProperty::BorderWidth,
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderRightWidth,
        sm::StyleProperty::BorderBottomWidth,
        sm::StyleProperty::BorderLeftWidth,
    ] {
        assert_border_width_px(&target, property, 0.0);
    }
}

#[test]
fn inline_grid_object_does_not_create_an_auto_fit_minimum_for_explicit_tracks() {
    use sm::StyleProperty as P;
    for (raw, typed) in [
        ("2rem repeat(3, minmax(0px,1fr))", true),
        ("2rem repeat(3, minmax(0px,1fr)) !important", false),
        ("var(--missing)", false),
    ] {
        let mut node = element("target@0", "div", "", vec![], vec![]);
        node["props"]["style"] = json!({
            "kind":"object","properties":{"gridTemplateColumns":{"kind":"literal","value":raw}}
        });
        let root = element("root@0", "section", "shell", vec![node], vec![]);
        let width = width_rule("r1", json!({"compounds":[class(&["shell"])]}), 1, 300.0);
        let expanded = expand(&model(root, vec![width], vec![]), Some(800.0));
        let el = target(&expanded.model);
        let tracks = grid_style_value(&el, P::GridTemplateColumns);
        if typed {
            assert!(
                matches!(tracks, Some(sm::StyleValue::Tracks{tracks}) if tracks.len()==4),
                "{tracks:?}"
            );
            assert!(grid_style_value(&el, P::GridColumnMinimum).is_none());
        } else {
            assert!(
                matches!(tracks, Some(sm::StyleValue::Unresolved { .. })),
                "{raw} {tracks:?}"
            );
            assert!(matches!(
                grid_style_value(&el, P::GridColumnMinimum),
                Some(sm::StyleValue::Unresolved { .. })
            ));
        }
    }
}

#[test]
fn runtime_inline_camel_case_string_keeps_css_declaration_source() {
    let mut target_node = element("target@0", "span", "", vec![], vec![]);
    target_node["props"]["style"] = json!({
        "kind":"object","properties":{"marginTop":{"kind":"literal","value":"10px"}}
    });
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let width = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    let expanded = expand(&model(root, vec![width], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        target.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::MarginTop
                && matches!(&declaration.value, sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if *value == 10.0)
                && declaration.from.text == "margin-top: 10px;"
        }),
        "runtime marginTop keeps a CSS declaration as its inline provenance: {target:#?}"
    );
}

#[test]
fn inline_geometry_uses_proven_inherited_variables_and_preserves_source() {
    for (property, raw, expected) in [
        ("top", "var(--gap)", Some(12.0)),
        ("left", "var(--none, -3px)", Some(-3.0)),
        ("width", "var(--gap)", Some(12.0)),
        ("height", "var(--none, -3px)", None),
        ("top", "var(--missing)", None),
        ("top", "var(--none, red)", None),
    ] {
        let inline = json!({"property":property,"value":{"kind":"unresolved","text":raw,"reason":"CSS custom property depends on the element cascade environment"},
            "from":{"syntax":"inline","text":format!("{property}: {raw}"),"location":location()}});
        let child = element("target@0", "div", "card", vec![], vec![inline]);
        let root = element("root@0", "section", "parent", vec![child], vec![]);
        let rule = custom_rule(
            "r1",
            "parent",
            1,
            false,
            None,
            "--gap",
            json!({"kind":"length","unit":"px","value":12.0}),
        );
        let node = target(&expand(&model(root, vec![rule], vec![]), Some(800.)).model);
        let result = node
            .style
            .iter()
            .find(|d| d.from.syntax == sm::StyleSyntax::Inline)
            .expect("inline");
        assert!(result.from.text.contains(raw));
        match expected {
            Some(want) => assert!(
                matches!(result.value,sm::StyleValue::Length{value,..} if value==want),
                "{result:?}"
            ),
            None => assert!(
                matches!(result.value, sm::StyleValue::Unresolved { .. }),
                "{result:?}"
            ),
        }
    }
}

fn inline_variable_case(
    property: &str,
    raw: &str,
    important: bool,
    extra: Vec<Value>,
    unknown: bool,
) -> sm::Element {
    let inline = json!({"property":property,"value":{"kind":"unresolved","text":raw,"reason":"CSS custom property depends on the element cascade environment"},
        "important":important,"from":{"syntax":"inline","text":format!("{property}: {raw}"),"location":location()}});
    let child = element("target@0", "a", "card", vec![], vec![inline]);
    let root = element("root@0", "section", "parent", vec![child], vec![]);
    let mut rules = vec![
        custom_rule(
            "r1",
            "parent",
            1,
            false,
            None,
            "--weight",
            json!({"kind":"number","value":500.0}),
        ),
        custom_rule(
            "r2",
            "parent",
            2,
            false,
            None,
            "--face",
            json!({"kind":"keyword","value":"Example Sans, serif"}),
        ),
        custom_rule(
            "r3",
            "parent",
            3,
            false,
            None,
            "--ink",
            json!({"kind":"color","value":"#123456"}),
        ),
    ];
    rules.extend(extra);
    let mut source = model(root, rules, vec![]);
    if unknown {
        source = with_unknown_sheets(source, unbounded_unknown_sheet());
    }
    target(&expand(&source, Some(800.)).model)
}

#[test]
fn inline_text_variables_follow_inheritance_fallback_and_importance() {
    for (property, raw, expected) in [
        (
            "fontWeight",
            "var(--weight)",
            json!({"kind":"number","value":500.0}),
        ),
        (
            "fontWeight",
            "var(--none, var(--weight))",
            json!({"kind":"number","value":500.0}),
        ),
        (
            "fontWeight",
            "var(--none, bold)",
            json!({"kind":"number","value":700.0}),
        ),
        (
            "fontFamily",
            "var(--face)",
            json!({"kind":"keyword","value":"\"Example Sans\", serif"}),
        ),
        (
            "color",
            "var(--ink)",
            json!({"kind":"color","value":"#123456"}),
        ),
    ] {
        let node = inline_variable_case(property, raw, false, vec![], false);
        let d = node
            .style
            .iter()
            .find(|d| d.from.syntax == sm::StyleSyntax::Inline)
            .expect("inline evidence");
        assert!(d.from.text.contains(raw));
        assert_eq!(
            d.value,
            serde_json::from_value::<sm::StyleValue>(expected).expect("expected value"),
            "{raw}"
        );
    }
    for (important, want) in [(false, 700.), (true, 500.)] {
        let competing = rule(
            "r4",
            ".card",
            json!({"compounds":[class(&["card"])]}),
            ([0, 1, 0], None, 4, true),
            "font-weight",
            vec![],
            json!({"kind":"number","value":700.}),
        );
        let node = inline_variable_case(
            "fontWeight",
            "var(--weight)",
            important,
            vec![competing],
            false,
        );
        let winner = node
            .style
            .iter()
            .rev()
            .find(|d| d.property == sm::StyleProperty::FontWeight)
            .expect("weight");
        assert!(
            matches!(winner.value,sm::StyleValue::Number{value} if value==want),
            "{important}: {:?}",
            node.style
        );
    }
}

#[test]
fn a_quoted_family_name_keeps_the_literal_variable_text() {
    let raw = "'var(--face)'";
    let node = inline_variable_case("fontFamily", raw, false, vec![], false);
    assert!(node.style.iter().any(|d| {
        d.from.syntax == sm::StyleSyntax::Inline
            && d.property == sm::StyleProperty::FontFamily
            && matches!(&d.value, sm::StyleValue::Keyword { value } if value == raw)
    }));
}

#[test]
fn inline_text_variables_do_not_guess_invalid_or_incomplete_values() {
    for (property, raw, unknown) in [
        ("fontWeight", "var(--missing)", false),
        ("fontWeight", "var(--weight)", true),
        ("fontWeight", "var(--none, 1001)", false),
        ("fontWeight", "var(--none, 0)", false),
        ("fontWeight", "var(--none, 5)00", false),
        ("fontWeight", "var(--none, var(--x, 5)00)", false),
        ("fontWeight", "var(--face)", false),
        ("fontFamily", "var(--weight)", false),
        ("fontFamily", "var(--none, inherit)", false),
        ("color", "var(--none, currentColor)", false),
        ("color", "var(--weight)", false),
    ] {
        let node = inline_variable_case(property, raw, false, vec![], unknown);
        assert!(
            !node
                .style
                .iter()
                .any(|d| d.from.syntax == sm::StyleSyntax::Inline
                    && !matches!(d.value, sm::StyleValue::Unresolved { .. })),
            "{raw}: {:?}",
            node.style
        );
    }
}

#[test]
fn inline_background_color_requires_a_proven_variable_and_winning_longhand() {
    for (name, rules, expected) in [
        (
            "background-color",
            ".card{background-color:#ffffff}",
            Some("#123456"),
        ),
        (
            "background-color",
            ".card{background-color:#abcdef!important}",
            Some("#abcdef"),
        ),
        ("background-color", ".card{--ink:2px}", None),
        ("background-color", ".card{--ink:var(--missing)}", None),
        ("background-color", ".card{--ink:var(--ink)}", None),
        ("background-color", ".card{animation:change 1s}", None),
        (
            "background-color",
            "@supports (display:unlisted){.card{background-color:#abcdef!important}}",
            None,
        ),
        ("background", "", None),
    ] {
        let css = format!(
            "@keyframes change{{to{{background-color:#ffffff}}}}.root{{--base:#123456}}.panel{{--ink:var(--base)}}{rules}"
        );
        let inline = json!({"property":"background","value":{"kind":"unresolved","text":"var(--ink)","reason":"CSS custom property depends on the element cascade environment"},
            "from":{"syntax":"inline","text":format!("{name}: var(--ink);"),"location":location()}});
        let card = compiled_variable_case(&css, false, vec![inline]);
        let winner = card
            .style
            .iter()
            .rfind(|d| d.property == sm::StyleProperty::Background && d.when.is_none())
            .expect("background");
        match &winner.value {
            sm::StyleValue::Color { value, .. } => {
                assert_eq!(Some(value.as_str()), expected, "{name} {rules}")
            }
            sm::StyleValue::Unresolved { .. } => assert_eq!(expected, None, "{name} {rules}"),
            other => panic!("unexpected {other:?}"),
        }
    }
}

#[test]
fn inline_filter_colors_use_the_element_custom_property_environment() {
    use sm::StyleProperty as P;
    for (css, property) in [
        ("flood-color", P::FilterFloodColor),
        ("lighting-color", P::FilterLightingColor),
    ] {
        for (sheet, text, expected) in [
            (".root{--ink:#123456}", "var(--ink)", Some("#123456")),
            (
                ".root{--ink:#123456}.panel{--ink:#abcdef}",
                "var(--ink)",
                Some("#abcdef"),
            ),
            (".root{--other:red}", "var(--ink, #123456)", Some("#123456")),
            (".root{--other:red}", "var(--ink)", None),
        ] {
            let inline = json!({"property":property,"value":{"kind":"unresolved","text":text,
                "reason":"CSS custom property depends on the element cascade environment"},
                "from":{"syntax":"inline","text":format!("{css}: {text};"),"location":location()}});
            let card = compiled_variable_case(sheet, false, vec![inline]);
            let winner = card
                .style
                .iter()
                .rfind(|d| d.property == property)
                .expect("filter color");
            match &winner.value {
                sm::StyleValue::Color { value, .. } => assert_eq!(Some(value.as_str()), expected),
                sm::StyleValue::Unresolved { .. } => assert_eq!(expected, None),
                other => panic!("unexpected {other:?}"),
            }
        }
    }
}
