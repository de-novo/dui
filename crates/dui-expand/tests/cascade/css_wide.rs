//! `initial`, `inherit`, `unset`, `revert` and `revert-layer`.

use crate::support::cases::expand;
use crate::support::model::{
    class, close_static_document, element, grid_target, location, model, nested_target,
};
use crate::support::rules::{parsed_class_css_rule, parsed_css_rule, rule};
use crate::support::values::{
    assert_border_width_px, assert_keyword, grid_style_value, keyword_auto, style_value, target,
    width,
};
use dui_core::source_model as sm;
use serde_json::{Value, json};

#[test]
fn css_wide_unset_on_non_inherited_width_uses_the_initial_value() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let unset = rule(
        "r-unset",
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"keyword","value":"unset"}})],
        json!(null),
    );
    let expanded = expand(&model(root, vec![unset], vec![]), Some(800.0));
    let target = target(&expanded.model);
    // CSS Cascade 5 §4.3: for non-inherited width, `unset` is the initial value;
    // CSS Sizing 4 §4.1 gives width's initial value as `auto`.
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Keyword { value }) if value == "auto"),
        "width:unset must compute to width's initial auto keyword: {target:#?}"
    );
}

fn parsed_rule_with_layer(
    id: &str,
    order: u32,
    class_name: &str,
    css_property: &str,
    raw: &str,
    layer: Option<&str>,
) -> Value {
    let mut rule = parsed_class_css_rule(id, order, class_name, css_property, raw);
    if let Some(layer) = layer {
        rule["layer"] = json!(layer);
    }
    rule
}

fn css_wide_keyword_case(
    keyword: &str,
    keyword_css_property: &str,
    lower_css_property: &str,
    lower_raw: &str,
    parent_css_property: &str,
    parent_raw: &str,
    layered_keyword: bool,
) -> sm::Element {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let parent = element("parent@0", "div", "parent", vec![target_node], vec![]);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let rules = vec![
        parsed_class_css_rule("r1-parent", 1, "parent", parent_css_property, parent_raw),
        parsed_rule_with_layer(
            "r2-lower",
            2,
            "card",
            lower_css_property,
            lower_raw,
            Some("base"),
        ),
        parsed_rule_with_layer(
            "r3-keyword",
            3,
            "card",
            keyword_css_property,
            keyword,
            layered_keyword.then_some("reset"),
        ),
    ];
    let layers = vec![
        json!({"name":"base","order":0}),
        json!({"name":"reset","order":1}),
    ];
    let mut source = model(root, rules, layers);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    nested_target(&expanded.model, &[0, 0])
}

#[test]
fn css_wide_keywords_follow_spec_defaults_on_inherited_and_non_inherited_longhands() {
    for layered in [false, true] {
        for (keyword, expected) in [
            ("initial", "visible"),
            ("inherit", "hidden"),
            ("unset", "hidden"),
            ("revert", "hidden"),
            ("revert-layer", "visible"),
        ] {
            let target = css_wide_keyword_case(
                keyword,
                "visibility",
                "visibility",
                "visible",
                "visibility",
                "hidden",
                layered,
            );
            assert_keyword(&target, sm::StyleProperty::Visibility, expected);
        }
        for keyword in ["initial", "inherit", "unset", "revert", "revert-layer"] {
            let target =
                css_wide_keyword_case(keyword, "width", "width", "20px", "width", "40px", layered);
            if keyword == "inherit" {
                assert!(
                    matches!(
                        style_value(&target, sm::StyleProperty::Width),
                        Some(sm::StyleValue::Length { value, .. }) if *value == 40.0
                    ),
                    "width:inherit must copy the proven parent value with layered={layered}: {target:#?}"
                );
            } else if keyword == "revert-layer" {
                assert!(
                    matches!(
                        style_value(&target, sm::StyleProperty::Width),
                        Some(sm::StyleValue::Length { value, .. }) if *value == 20.0
                    ),
                    "width:revert-layer must use the lower layer with layered={layered}: {target:#?}"
                );
            } else {
                assert_keyword(&target, sm::StyleProperty::Width, "auto");
            }
        }
    }
}

#[test]
fn css_wide_keywords_follow_spec_defaults_on_inherited_and_non_inherited_shorthands() {
    for layered in [false, true] {
        for keyword in ["initial", "inherit", "unset", "revert", "revert-layer"] {
            let target = css_wide_keyword_case(
                keyword,
                "font",
                "font-weight",
                "700",
                "font-weight",
                "600",
                layered,
            );
            let expected = match keyword {
                "inherit" | "unset" | "revert" => 600.0,
                "revert-layer" => 700.0,
                _ => 400.0,
            };
            assert!(
                matches!(
                    style_value(&target, sm::StyleProperty::FontWeight),
                    Some(sm::StyleValue::Number { value }) if *value == expected
                ),
                "font:{keyword} must resolve font-weight to {expected} with layered={layered}: {target:#?}"
            );
        }
        for (keyword, expected) in [
            ("initial", "#00000000"),
            ("inherit", "#ff0000"),
            ("unset", "#00000000"),
            ("revert", "#00000000"),
            ("revert-layer", "#0000ff"),
        ] {
            let target = css_wide_keyword_case(
                keyword,
                "background",
                "background-color",
                "blue",
                "background-color",
                "red",
                layered,
            );
            assert!(
                matches!(
                    style_value(&target, sm::StyleProperty::Background),
                    Some(sm::StyleValue::Color { value, .. }) if value == expected
                ),
                "background:{keyword} must resolve background-color to {expected} with layered={layered}: {target:#?}"
            );
        }
    }
}

fn composite_background_keyword_case(keyword: &str, layered_keyword: bool) -> sm::Element {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let parent = element("parent@0", "div", "parent", vec![target_node], vec![]);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let radial = "radial-gradient(#ff0000ff 1px, #00000000 1px)";
    let linear = "linear-gradient(#0000ffff 1px, #00000000 1px)";
    let rules = vec![
        parsed_class_css_rule("r01-parent-image", 1, "parent", "background-image", radial),
        parsed_class_css_rule(
            "r02-parent-clip",
            2,
            "parent",
            "background-clip",
            "padding-box",
        ),
        parsed_rule_with_layer(
            "r03-lower-image",
            3,
            "card",
            "background-image",
            linear,
            Some("base"),
        ),
        parsed_rule_with_layer(
            "r04-lower-clip",
            4,
            "card",
            "background-clip",
            "content-box",
            Some("base"),
        ),
        parsed_rule_with_layer(
            "r05-keyword",
            5,
            "card",
            "background",
            keyword,
            layered_keyword.then_some("reset"),
        ),
    ];
    let layers = vec![
        json!({"name":"base","order":0}),
        json!({"name":"reset","order":1}),
    ];
    let mut source = model(root, rules, layers);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    nested_target(&expanded.model, &[0, 0])
}

#[test]
fn css_wide_keywords_on_background_shorthand_resolve_composite_fill_and_clip() {
    for layered in [false, true] {
        for keyword in ["initial", "inherit", "unset", "revert", "revert-layer"] {
            let target = composite_background_keyword_case(keyword, layered);
            let layers = style_value(&target, sm::StyleProperty::FillLayers);
            match keyword {
                "inherit" => {
                    assert!(
                        matches!(
                            layers,
                            Some(sm::StyleValue::FillLayers { layers })
                                if matches!(layers.as_slice(), [sm::FillLayer { paint: sm::FillPaint::RadialGradient { .. }, .. }])
                        ),
                        "background:inherit must copy the parent composite fill with layered={layered}: {target:#?}"
                    );
                    assert_keyword(&target, sm::StyleProperty::BackgroundClip, "padding-box");
                    assert!(
                        style_value(&target, sm::StyleProperty::TileWidth).is_none(),
                        "inherited auto background-size has no scalar tile width: {target:#?}"
                    );
                }
                "revert-layer" => {
                    assert!(
                        matches!(
                            layers,
                            Some(sm::StyleValue::FillLayers { layers })
                                if matches!(layers.as_slice(), [sm::FillLayer { paint: sm::FillPaint::LinearGradient { .. }, .. }])
                        ),
                        "background:revert-layer must use the lower-layer composite fill with layered={layered}: {target:#?}"
                    );
                    assert_keyword(&target, sm::StyleProperty::BackgroundClip, "content-box");
                }
                _ => {
                    assert!(
                        matches!(
                            layers,
                            Some(sm::StyleValue::FillLayers { layers }) if layers.is_empty()
                        ),
                        "background:{keyword} must use the initial empty fill list with layered={layered}: {target:#?}"
                    );
                    assert_keyword(&target, sm::StyleProperty::BackgroundClip, "border-box");
                }
            }
        }
    }
}

fn border_width_keyword_case(keyword: &str, layered_keyword: bool) -> sm::Element {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let parent = element("parent@0", "div", "parent", vec![target_node], vec![]);
    let root = element("root@0", "section", "shell", vec![parent], vec![]);
    let rules = vec![
        parsed_class_css_rule("r01-parent-style", 1, "parent", "border-style", "solid"),
        parsed_class_css_rule("r02-parent-width", 2, "parent", "border-width", "4px"),
        parsed_class_css_rule("r03-card-style", 3, "card", "border-style", "solid"),
        parsed_rule_with_layer(
            "r04-lower-width",
            4,
            "card",
            "border-width",
            "2px",
            Some("base"),
        ),
        parsed_rule_with_layer(
            "r05-keyword",
            5,
            "card",
            "border-width",
            keyword,
            layered_keyword.then_some("reset"),
        ),
    ];
    let layers = vec![
        json!({"name":"base","order":0}),
        json!({"name":"reset","order":1}),
    ];
    let mut source = model(root, rules, layers);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    nested_target(&expanded.model, &[0, 0])
}

#[test]
fn css_wide_keywords_on_border_width_resolve_the_uniform_border_composite() {
    for layered in [false, true] {
        for (keyword, expected) in [
            ("initial", 3.0),
            ("inherit", 4.0),
            ("unset", 3.0),
            ("revert", 3.0),
            ("revert-layer", 2.0),
        ] {
            let target = border_width_keyword_case(keyword, layered);
            for property in [
                sm::StyleProperty::BorderWidth,
                sm::StyleProperty::BorderTopWidth,
                sm::StyleProperty::BorderRightWidth,
                sm::StyleProperty::BorderBottomWidth,
                sm::StyleProperty::BorderLeftWidth,
            ] {
                assert_border_width_px(&target, property, expected);
            }
        }
    }
}

#[test]
fn important_revert_layer_removes_intervening_unlayered_author_rules() {
    let ast = json!({"compounds":[class(&["card"])]});
    let width_value = |width: f64| {
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":width,"unit":"px"}})]
    };
    let component = rule(
        "r1-component",
        ".card",
        ast.clone(),
        ([0, 1, 0], Some("components"), 1, false),
        "width",
        width_value(20.0),
        json!(null),
    );
    let unlayered = rule(
        "r2-unlayered",
        ".card",
        ast.clone(),
        ([0, 1, 0], None, 2, false),
        "width",
        width_value(40.0),
        json!(null),
    );
    let rollback = rule(
        "r3-rollback",
        ".card",
        ast,
        ([0, 1, 0], Some("utilities"), 3, true),
        "width",
        vec![json!({"cssProperty":"width","value":{"kind":"keyword","value":"revert-layer"}})],
        json!(null),
    );
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![component, unlayered, rollback],
        vec![
            json!({"name":"components","order":0}),
            json!({"name":"utilities","order":1}),
        ],
    );
    close_static_document(&mut source);
    let target = target(&expand(&source, Some(800.0)).model);
    assert!(
        matches!(
            style_value(&target, sm::StyleProperty::Width),
            Some(sm::StyleValue::Length { value, .. }) if *value == 20.0
        ),
        "important revert-layer must remove the utilities layer and intervening unlayered rules: {target:#?}"
    );
}

#[test]
fn css_wide_initial_on_grid_placement_shorthand_resolves_auto_lines() {
    let target = grid_target("grid-column", "initial");
    for property in [
        sm::StyleProperty::GridColumnStart,
        sm::StyleProperty::GridColumnEnd,
    ] {
        assert!(
            keyword_auto(grid_style_value(&target, property)),
            "grid-column: initial must resolve {property:?} to auto: {target:#?}"
        );
    }
    assert!(
        grid_style_value(&target, sm::StyleProperty::GridColumnSpan).is_none(),
        "auto grid placement has no span projection: {target:#?}"
    );
}

#[test]
fn css_wide_initial_on_background_shorthand_resolves_every_model_longhand() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![parsed_css_rule("r-background", 1, "background", "initial")],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(
            style_value(&target, sm::StyleProperty::Background),
            Some(sm::StyleValue::Color { value, .. }) if value == "#00000000"
        ),
        "background-color initial must be transparent: {target:#?}"
    );
    assert!(
        matches!(
            style_value(&target, sm::StyleProperty::FillLayers),
            Some(sm::StyleValue::FillLayers { layers }) if layers.is_empty()
        ),
        "background-image initial must be an empty fill list: {target:#?}"
    );
    assert_keyword(&target, sm::StyleProperty::BackgroundClip, "border-box");
    for property in [sm::StyleProperty::DotColor, sm::StyleProperty::DotRadius] {
        assert!(
            style_value(&target, property).is_none(),
            "{property:?} must be absent for an empty initial fill list: {target:#?}"
        );
    }
}

#[test]
fn css_wide_initial_on_a_longhand_and_transform_origin_use_spec_values() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![
            parsed_css_rule("r-background-color", 1, "background-color", "initial"),
            parsed_css_rule("r-transform-origin", 2, "transform-origin", "initial"),
        ],
        vec![],
    );
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(
            style_value(&target, sm::StyleProperty::Background),
            Some(sm::StyleValue::Color { value, .. }) if value == "#00000000"
        ),
        "background-color: initial must be transparent: {target:#?}"
    );
    for property in [
        sm::StyleProperty::TransformOriginX,
        sm::StyleProperty::TransformOriginY,
    ] {
        assert!(
            matches!(
                style_value(&target, property),
                Some(sm::StyleValue::Length {
                    value: 50.0,
                    unit: sm::LengthUnit::Percent,
                })
            ),
            "{property:?} must be the spec initial 50%: {target:#?}"
        );
    }
}

#[test]
fn revert_rolls_back_to_user_agent_then_default_and_revert_layer_to_lower_layer() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut display_source = model(
        root.clone(),
        vec![parsed_css_rule("r-display", 1, "display", "revert")],
        vec![],
    );
    close_static_document(&mut display_source);
    let display_target = target(&expand(&display_source, Some(800.0)).model);
    assert_keyword(&display_target, sm::StyleProperty::Display, "block");

    let mut sizing_source = model(
        root,
        vec![parsed_css_rule("r-box-sizing", 1, "box-sizing", "revert")],
        vec![],
    );
    close_static_document(&mut sizing_source);
    let sizing_target = target(&expand(&sizing_source, Some(800.0)).model);
    assert_keyword(&sizing_target, sm::StyleProperty::BoxSizing, "content-box");

    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let ast = json!({"compounds":[class(&["card"])]});
    let width_value = |width: f64| {
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":width,"unit":"px"}})]
    };
    let mut rollback = parsed_css_rule("r-rollback", 2, "width", "revert-layer");
    rollback["layer"] = json!("reset");
    let base = rule(
        "r-base",
        ".card",
        ast,
        ([0, 1, 0], Some("base"), 1, false),
        "width",
        width_value(20.0),
        json!(null),
    );
    let mut layer_source = model(
        root,
        vec![base, rollback],
        vec![
            json!({"name":"base","order":0}),
            json!({"name":"reset","order":1}),
        ],
    );
    close_static_document(&mut layer_source);
    let layer_target = target(&expand(&layer_source, Some(800.0)).model);
    assert!(
        matches!(
            style_value(&layer_target, sm::StyleProperty::Width),
            Some(sm::StyleValue::Length { value, .. }) if *value == 20.0
        ),
        "revert-layer must roll back to the lower base layer: {layer_target:#?}"
    );
}

fn masked_entry(css_property: &str, raw: &str, model_property: &str) -> Value {
    let from = sm::StyleSource {
        syntax: sm::StyleSyntax::Stylesheet,
        text: format!("{css_property}:{raw};"),
        location: serde_json::from_value(location()).expect("location"),
    };
    let declaration = dui_css::expand_declaration(css_property, raw, false, from.clone());
    let longhand = declaration.longhands.first().expect("longhand").clone();
    json!({
        "property": model_property,
        "value": serde_json::to_value(&longhand.value).expect("value json"),
        "from": {"syntax":"stylesheet","text":from.text,"location":location()},
    })
}

#[test]
fn masked_css_wide_keyword_entries_reenter_the_cascade_decision() {
    // Property-specific extraction masks `initial` on flex longhands into unresolved text
    // ("Unsupported flex layout value"). The element-attached entry must still re-enter the
    // cascade decision and resolve the keyword against spec initial values before mapping.
    let style = vec![
        masked_entry("flex-wrap", "initial", "wrap"),
        masked_entry("flex-direction", "initial", "direction"),
    ];
    let target_node = element("target@0", "div", "card", vec![], style);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let rules = vec![
        parsed_css_rule("r-direction", 1, "flex-direction", "initial"),
        parsed_css_rule("r-wrap", 2, "flex-wrap", "initial"),
    ];
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert_keyword(&target, sm::StyleProperty::Wrap, "nowrap");
    assert_keyword(&target, sm::StyleProperty::Direction, "row");
}

#[test]
fn pass_through_css_wide_keyword_entries_resolve_before_mapping() {
    // Some properties pass a css-wide keyword through extraction as a concrete keyword.
    // That element-attached evidence must resolve before mapping rather than leaking the
    // keyword into the model; `font-family: initial` is user-agent-dependent, so it stays
    // unresolved with the precise dependency reason.
    let style = vec![masked_entry("font-family", "initial", "fontFamily")];
    let target_node = element("target@0", "div", "card", vec![], style);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let rules = vec![parsed_css_rule("r-font", 1, "font-family", "initial")];
    let mut source = model(root, rules, vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    match style_value(&target, sm::StyleProperty::FontFamily) {
        Some(sm::StyleValue::Keyword { value }) if value == "initial" => {
            panic!("font-family initial must never leak into the model: {target:#?}")
        }
        Some(sm::StyleValue::Unresolved { reason, .. }) => {
            assert!(
                reason.contains("user-agent"),
                "font-family initial stays unresolved with the user-agent dependency reason: {reason}"
            );
        }
        other => panic!("unexpected font-family outcome: {other:?}"),
    }
}
