//! Transforms and the individual transform properties.

use crate::support::cases::{expand, inline_panel};
use crate::support::model::{class, element, keyframe_var_panel, model, nested_target};
use crate::support::rules::{
    custom_rule, keyframe_var_source, registered_property, rule, width_rule,
};
use crate::support::values::{style_value, target, transform};
use dui_core::source_model as sm;
use serde_json::{Value, json};

#[test]
fn independent_translate_property_is_completed_as_a_transform() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let translate_rule = rule(
        "r-translate",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "translate",
        vec![
            json!({"cssProperty":"translate","value":{"kind":"unresolved","text":"var(--x) var(--y)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let mut source = model(root, vec![translate_rule], vec![]);
    source
        .built_css_cascade
        .as_mut()
        .expect("cascade")
        .registered_properties = vec![
        registered_property("--x", "*", false, Some("0")),
        registered_property("--y", "*", false, Some("-50%")),
    ];
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let transform = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Transform);
    assert!(
        matches!(transform.map(|declaration| &declaration.value), Some(sm::StyleValue::Transforms { operations }) if operations.len() == 1),
        "{target:#?}"
    );
}

fn scale_rule(id: &str, order: u32, x: f64, y: f64) -> Value {
    rule(
        id,
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, order, false),
        "scale",
        vec![
            json!({"cssProperty":"scale","value":{"kind":"transforms","operations":[{"scale":{"x":x,"y":y}}]}}),
        ],
        json!(null),
    )
}

#[test]
fn independent_scale_property_is_completed_as_a_transform() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![scale_rule("r-scale", 1, 2.0, 3.0)], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!("scale must complete as a transform: {target:#?}")
    };
    let [sm::TransformOperation::Scale(scale)] = operations.as_slice() else {
        panic!("expected one scale operation: {operations:?}")
    };
    assert_eq!(scale.scale.x, 2.0);
    assert_eq!(scale.scale.y, 3.0);
}

#[test]
fn scale_and_translate_compose_in_specified_order() {
    // CSS Transforms 2 §4: the independent properties compose as the written order
    // `translate rotate scale <transform list>`, so the translation is outermost and the
    // point is scaled before it is shifted. The model's paint-time order is the reverse.
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let translate_rule = rule(
        "r-translate",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "translate",
        vec![
            json!({"cssProperty":"translate","value":{"kind":"transforms","operations":[{"translate":{"x":{"value":10.0,"unit":"px"},"y":{"value":0.0,"unit":"px"}}}]}}),
        ],
        json!(null),
    );
    let expanded = expand(
        &model(
            root,
            vec![scale_rule("r-scale", 1, 2.0, 2.0), translate_rule],
            vec![],
        ),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!("scale and translate must compose: {target:#?}")
    };
    let [
        sm::TransformOperation::Scale(_),
        sm::TransformOperation::Translate(translate),
    ] = operations.as_slice()
    else {
        panic!("paint order must scale first and translate last: {operations:?}")
    };
    assert_eq!(translate.translate.x.value, 10.0);
}

#[test]
fn transform_list_composes_before_independent_scale() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let transform_rule = rule(
        "r-transform",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "transform",
        vec![
            json!({"cssProperty":"transform","value":{"kind":"transforms","operations":[{"translate":{"x":{"value":5.0,"unit":"px"},"y":{"value":0.0,"unit":"px"}}}]}}),
        ],
        json!(null),
    );
    let expanded = expand(
        &model(
            root,
            vec![scale_rule("r-scale", 1, 2.0, 2.0), transform_rule],
            vec![],
        ),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!("transform list and scale must compose: {target:#?}")
    };
    let [
        sm::TransformOperation::Translate(_),
        sm::TransformOperation::Scale(_),
    ] = operations.as_slice()
    else {
        panic!("the transform list paints before the independent scale: {operations:?}")
    };
}

#[test]
fn unrepresentable_3d_rotate_keeps_the_composed_transform_unresolved() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let rotate_rule = rule(
        "r-rotate",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "rotate",
        vec![json!({
            "cssProperty":"rotate",
            "value":{"kind":"unresolved","text":"x 45deg","reason":"Cannot determine style value locally from built CSS"}
        })],
        json!(null),
    );
    let expanded = expand(
        &model(
            root,
            vec![rotate_rule, scale_rule("r-scale", 1, 2.0, 2.0)],
            vec![],
        ),
        Some(800.0),
    );
    let target = target(&expanded.model);
    assert!(
        matches!(transform(&target), Some(sm::StyleValue::Unresolved { text, .. }) if text == "x 45deg"),
        "an unrepresentable 3D rotate cannot be dropped from the composition: {target:#?}"
    );
}

#[test]
fn translate_percent_composes_with_scale_and_rotate_in_spec_order() {
    // CSS Transforms 2 §2: written order is translate rotate scale <transform-list>;
    // model paint-time order is the reverse: transform-list, scale, rotate, translate.
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let translate_rule = rule(
        "r-translate",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "translate",
        vec![json!({
            "cssProperty":"translate",
            "value":{"kind":"transforms","operations":[
                {"translate":{"x":{"value":-50.0,"unit":"percent"},"y":{"value":-50.0,"unit":"percent"}}}
            ]}
        })],
        json!(null),
    );
    let rotate_rule = rule(
        "r-rotate",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 3, false),
        "rotate",
        vec![json!({
            "cssProperty":"rotate",
            "value":{"kind":"transforms","operations":[{"rotate":{"degrees":0.0}}]}
        })],
        json!(null),
    );
    let expanded = expand(
        &model(
            root,
            vec![
                rotate_rule,
                scale_rule("r-scale", 2, 1.0, 1.0),
                translate_rule,
            ],
            vec![],
        ),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!(
            "translate, scale, and 2D rotate must compose without dropping translate: {target:#?}"
        )
    };
    let [
        sm::TransformOperation::Scale(scale),
        sm::TransformOperation::Rotate(rotate),
        sm::TransformOperation::Translate(translate),
    ] = operations.as_slice()
    else {
        panic!("expected paint-time order [scale, rotate, translate]: {operations:?}")
    };
    assert_eq!((scale.scale.x, scale.scale.y), (1.0, 1.0));
    assert_eq!(rotate.rotate.degrees, 0.0);
    assert_eq!(translate.translate.x.value, -50.0);
    assert_eq!(translate.translate.x.unit, sm::LengthUnit::Percent);
    assert_eq!(translate.translate.y.value, -50.0);
    assert_eq!(translate.translate.y.unit, sm::LengthUnit::Percent);
}

#[test]
fn inert_rotate_none_does_not_block_scale_composition() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let rotate_rule = rule(
        "r-rotate",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "rotate",
        vec![json!({"cssProperty":"rotate","value":{"kind":"keyword","value":"none"}})],
        json!(null),
    );
    let expanded = expand(
        &model(
            root,
            vec![rotate_rule.clone(), scale_rule("r-scale", 1, 2.0, 2.0)],
            vec![],
        ),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!("rotate:none is no rotation, so scale must compose: {target:#?}")
    };
    assert_eq!(operations.len(), 1, "{operations:?}");
}

#[test]
fn winning_scale_none_computes_the_initial_absent_transform() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let none_scale = rule(
        "r-scale",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "scale",
        vec![json!({"cssProperty":"scale","value":{"kind":"keyword","value":"none"}})],
        json!(null),
    );
    let expanded = expand(&model(root, vec![none_scale], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        !target
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::Transform),
        "scale:none is no transform at all: {target:#?}"
    );
}

#[test]
fn substituted_translate_components_evaluate_math_functions() {
    let calc = "calc(calc(1 / 2 * 100%) * -1)";
    let custom_x = custom_rule(
        "r000001",
        "card",
        1,
        false,
        None,
        "--tw-translate-x",
        json!({"kind":"unresolved","text":calc,"reason":"test raw custom property"}),
    );
    let custom_y = custom_rule(
        "r000002",
        "card",
        2,
        false,
        None,
        "--tw-translate-y",
        json!({"kind":"unresolved","text":calc,"reason":"test raw custom property"}),
    );
    let translate_rule = rule(
        "r000003",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 3, false),
        "translate",
        vec![
            json!({"cssProperty":"translate","value":{"kind":"unresolved","text":"var(--tw-translate-x) var(--tw-translate-y)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let target_node = element("target@0", "svg", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![custom_x, custom_y, translate_rule], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!("expected a proven transform: {target:#?}")
    };
    let [sm::TransformOperation::Translate(translate)] = operations.as_slice() else {
        panic!("expected one translate operation: {operations:?}")
    };
    for axis in [&translate.translate.x, &translate.translate.y] {
        assert_eq!(axis.value, -50.0, "{target:#?}");
        assert_eq!(axis.unit, sm::LengthUnit::Percent, "{target:#?}");
    }
}

#[test]
fn winning_transform_none_computes_the_initial_absent_transform() {
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let lower = rule(
        "r000001",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 1, false),
        "transform",
        vec![
            json!({"cssProperty":"transform","value":{"kind":"transforms","operations":[{"scale":{"x":2.0,"y":2.0}}]}}),
        ],
        json!(null),
    );
    let none = rule(
        "r000002",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "transform",
        vec![
            json!({"cssProperty":"transform","value":{"kind":"unresolved","text":"none","reason":"Unsupported CSS value"}}),
        ],
        json!(null),
    );
    let expanded = expand(&model(root, vec![lower, none], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(
        !target
            .style
            .iter()
            .any(|declaration| declaration.property == sm::StyleProperty::Transform),
        "{target:#?}"
    );
}

#[test]
fn transform_custom_property_environment_resolves_composed_utility_transform() {
    let universal_custom = |id: &str, order: u32, name: &str, value: Value| {
        rule(
            id,
            "*",
            json!({"compounds":[{"universal":true}]}),
            ([0, 0, 0], None, order, false),
            name,
            vec![json!({"cssProperty":name,"value":value})],
            json!(null),
        )
    };
    let rules = vec![
        universal_custom(
            "r-a",
            1,
            "--move-x",
            json!({"kind":"length","value":0.0,"unit":"px"}),
        ),
        universal_custom(
            "r-b",
            2,
            "--move-y",
            json!({"kind":"length","value":0.0,"unit":"px"}),
        ),
        universal_custom("r-c", 3, "--turn", json!({"kind":"keyword","value":"0deg"})),
        universal_custom(
            "r-d",
            4,
            "--slant-x",
            json!({"kind":"keyword","value":"0deg"}),
        ),
        universal_custom(
            "r-e",
            5,
            "--slant-y",
            json!({"kind":"keyword","value":"0deg"}),
        ),
        universal_custom("r-f", 6, "--scale-x", json!({"kind":"number","value":1.0})),
        universal_custom("r-g", 7, "--scale-y", json!({"kind":"number","value":1.0})),
        rule(
            "r-h",
            ".card",
            json!({"compounds":[class(&["card"])]}),
            ([0, 1, 0], None, 8, false),
            "transform",
            vec![
                json!({"cssProperty":"transform","value":{"kind":"unresolved","text":"translate(var(--move-x),var(--move-y)) rotate(var(--turn)) skew(var(--slant-x)) skewY(var(--slant-y)) scaleX(var(--scale-x)) scaleY(var(--scale-y))","reason":"CSS custom property depends on the element cascade environment"}}),
            ],
            json!(null),
        ),
    ];
    let target_node = element("target@0", "div", "card", vec![], vec![]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, rules, vec![]), Some(800.0));
    let target = target(&expanded.model);
    let Some(sm::StyleValue::Transforms { operations }) = transform(&target) else {
        panic!(
            "the proven per-element custom-property environment must resolve transform: {target:#?}"
        )
    };
    assert!(
        operations
            .iter()
            .any(|operation| matches!(operation, sm::TransformOperation::Translate(_))),
        "the resolved transform must keep its translate operation: {operations:#?}"
    );
}

#[test]
fn svg_transform_presentation_attribute_types_unitless_translations() {
    let mut group = element("group@0", "g", "tick", vec![], vec![]);
    group["props"]["transform"] = json!({"kind":"literal","value":"translate(0 -10)"});
    let image = element("image@0", "svg", "chart", vec![group], vec![]);
    let root = element("root@0", "section", "shell", vec![image], vec![]);
    let dummy = width_rule(
        "r-unused",
        json!({"compounds":[class(&["unused"])]}),
        1,
        42.0,
    );
    let expanded = expand(&model(root, vec![dummy], vec![]), Some(800.0));
    let group = nested_target(&expanded.model, &[0, 0]);
    let value = group
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Transform)
        .map(|declaration| &declaration.value);
    let Some(sm::StyleValue::Transforms { operations }) = value else {
        panic!("the unitless attribute translation must type as transform operations: {group:#?}");
    };
    let serialized = serde_json::to_value(operations).expect("serialize operations");
    assert!(
        serialized
            == json!([{"translate":{"x":{"value":0,"unit":"px"},"y":{"value":-10,"unit":"px"}}}]),
        "unitless numbers are user units in the SVG attribute grammar: {serialized}"
    );
}

#[test]
fn an_inline_transform_property_leaves_the_others_to_the_stylesheet() {
    // Chrome 161: each of the four properties cascades on its own. Paint order is the
    // reverse of `translate rotate scale transform`.
    let css = ".panel { transform: translate(7px, 3px); scale: 2 }";
    let important = ".panel { transform: translate(7px, 3px); scale: 3 !important }";
    let translate = |x: i32, y: i32| json!({"translate":{"x":{"value":x,"unit":"px"},"y":{"value":y,"unit":"px"}}});
    let scale = |value: i32| json!({"scale":{"x":value,"y":value}});
    for (css, inline, expected) in [
        (
            css,
            "rotate: 30deg",
            vec![translate(7, 3), scale(2), json!({"rotate":{"degrees":30}})],
        ),
        (css, "transform: none", vec![scale(2)]),
        (css, "scale: none", vec![translate(7, 3)]),
        (css, "transform: none; scale: none", vec![]),
        // Unitless lengths are invalid in CSS, so the rule applies.
        (
            css,
            "transform: translate(10, 20)",
            vec![translate(7, 3), scale(2)],
        ),
        (
            css,
            "transform: translateX(4px)",
            vec![translate(4, 0), scale(2)],
        ),
        (important, "scale: 1.5", vec![translate(7, 3), scale(3)]),
        (
            css,
            "transform: revert-layer",
            vec![translate(7, 3), scale(2)],
        ),
        (css, "transform: initial", vec![scale(2)]),
        ("", "transform: none", vec![]),
        (
            "",
            "transform: rotate(45deg)",
            vec![json!({"rotate":{"degrees":45}})],
        ),
        (
            "",
            "transform: translate(-50%, 10px)",
            vec![
                json!({"translate":{"x":{"value":-50,"unit":"percent"},"y":{"value":10,"unit":"px"}}}),
            ],
        ),
        ("", "translate: 5px 6px", vec![translate(5, 6)]),
    ] {
        for executed in [false, true] {
            let panel = inline_panel(css, inline, executed);
            let value = style_value(&panel, sm::StyleProperty::Transform)
                .map(|value| serde_json::to_value(value).expect("json"));
            let expected = (!expected.is_empty())
                .then(|| json!({"kind":"transforms","operations":expected.clone()}));
            assert_eq!(value, expected, "{css} | {inline} | {executed}");
            assert_eq!(
                panel
                    .style
                    .iter()
                    .filter(|d| d.property == sm::StyleProperty::Transform)
                    .count(),
                usize::from(expected.is_some())
            );
        }
    }
    // The style text of an executed element is CSS, so its importance counts.
    let panel = inline_panel(
        css,
        "transform: translateX(4px) !important; transform: translateX(9px); scale: none",
        true,
    );
    let Some(sm::StyleValue::Transforms { operations }) =
        style_value(&panel, sm::StyleProperty::Transform)
    else {
        panic!("{panel:#?}");
    };
    assert_eq!(
        serde_json::to_value(operations).expect("json"),
        json!([translate(4, 0)])
    );
    // A keyframe effect on the rule's part is not proven.
    let panel = inline_panel(
        "@keyframes k { to { transform: none } } \
         .panel { transform: translate(7px, 3px); animation: k 1s forwards }",
        "rotate: 30deg",
        true,
    );
    assert!(matches!(
        style_value(&panel, sm::StyleProperty::Transform),
        Some(sm::StyleValue::Unresolved { .. })
    ));
}

#[test]
fn an_invalid_svg_transform_attribute_is_no_declaration() {
    // Chrome 161: `translate(10px, 5px)` is not in the attribute grammar, and CSS syntax is
    // the only one of the property. The rule applies, or nothing does.
    let transform = |css: &str, attribute: &str| {
        let mut source = keyframe_var_source(css);
        let sm::Node::Element(root) = &mut source.components[0].root else {
            panic!("root");
        };
        let sm::Node::Element(panel) = &mut root.children[0] else {
            panic!("panel");
        };
        let mut shape = panel.clone();
        shape.id = "shape@0".into();
        shape.tag = "rect".into();
        shape.props.insert(
            "transform".into(),
            serde_json::from_value(json!({"kind":"literal","value":attribute})).expect("attribute"),
        );
        panel.tag = "svg".into();
        panel.props.remove("className");
        panel.children = vec![sm::Node::Element(shape)];
        let svg = keyframe_var_panel(&source);
        let sm::Node::Element(shape) = &svg.children[0] else {
            panic!("shape");
        };
        style_value(shape, sm::StyleProperty::Transform)
            .map(|value| serde_json::to_value(value).expect("json")["operations"].clone())
    };
    let translate = |x: i32, y: i32| json!([{"translate":{"x":{"value":x,"unit":"px"},"y":{"value":y,"unit":"px"}}}]);
    for invalid in ["translate(10px, 5px)", "rotate(45deg)", "bogus", "none"] {
        assert_eq!(transform("", invalid), None, "{invalid}");
        assert_eq!(
            transform(".panel { transform: translate(7px, 3px) }", invalid),
            Some(translate(7, 3)),
            "{invalid}"
        );
    }
    assert_eq!(transform("", "translate(10 5)"), Some(translate(10, 5)));
}

#[test]
fn a_keyframe_endpoint_with_depth_is_not_a_valid_model() {
    // A z offset needs the perspective of an ancestor, so it is no flat endpoint.
    let mut source = keyframe_var_source(
        "@keyframes k { from { transform: translate(1px, 2px) } to { transform: translate(3px, 4px) } }",
    );
    sm::validate(&source).expect("flat endpoints");
    let depth = Some(sm::Length {
        value: 5.0,
        unit: sm::LengthUnit::Px,
    });
    for start in [true, false] {
        let saved = source.clone();
        let frames = &mut source
            .built_css_cascade
            .as_mut()
            .expect("cascade")
            .keyframes[0];
        let axes = if start {
            &mut frames.unconditional_start_translation
        } else {
            &mut frames.unconditional_end_translation
        };
        axes.as_mut().expect("endpoint").z = depth.clone();
        assert!(sm::validate(&source).is_err(), "start: {start}");
        source = saved;
    }
}

fn compiled_transform(css: &str) -> Option<sm::StyleValue> {
    transform(&keyframe_var_panel(&keyframe_var_source(css))).cloned()
}

#[test]
fn transform_inherit_selects_only_the_requested_longhand_before_composition() {
    let parent = "main { translate: 12px 8%; rotate: 15deg; scale: 2; transform: scale(3) translateX(4px); transform-origin: 20px 12px }";
    let parts = [
        ("translate", "12px 8%"),
        ("rotate", "15deg"),
        ("scale", "2"),
        ("transform", "scale(3) translateX(4px)"),
    ];
    for (name, literal) in parts {
        let own = if name == "rotate" {
            "scale: 4"
        } else {
            "rotate: 35deg"
        };
        let panel = |value: &str| {
            let css =
                format!("{parent} .panel {{ {own}; transform-origin: 3px 9px; {name}: {value} }}");
            keyframe_var_panel(&keyframe_var_source(&css))
        };
        let inherited = panel("inherit");
        let concrete = panel(literal);
        assert!(matches!(
            transform(&concrete),
            Some(sm::StyleValue::Transforms { .. })
        ));
        assert_eq!(transform(&inherited), transform(&concrete), "{name}");
        assert_ne!(transform(&inherited), transform(&panel("none")), "{name}");
        for axis in [
            sm::StyleProperty::TransformOriginX,
            sm::StyleProperty::TransformOriginY,
        ] {
            assert!(style_value(&inherited, axis).is_some());
            assert_eq!(style_value(&inherited, axis), style_value(&concrete, axis));
        }
    }
    let all = |value: &str| compiled_transform(&format!("{parent} .panel {{ {value} }}"));
    assert_eq!(
        all("translate:inherit; rotate:inherit; scale:inherit; transform:inherit"),
        all("translate:12px 8%; rotate:15deg; scale:2; transform:scale(3) translateX(4px)")
    );
    assert_eq!(all(""), None);
}

#[test]
fn transform_chain_stops_at_a_reset_or_omission_and_resolves_variables_on_the_owner() {
    let source = |middle: &str| {
        let mut source = keyframe_var_source(&format!(
            "main {{ --shift: 17px; translate: var(--shift); scale: 2 }}
             section {{ --shift: 41px; rotate: 30deg; {middle} }}
             .panel {{ translate: inherit; transform: translateY(3px) }}"
        ));
        let sm::Node::Element(root) = &mut source.components[0].root else {
            panic!("main")
        };
        let section = element("section@0", "section", "middle", vec![], vec![]);
        let sm::Node::Element(mut middle) = serde_json::from_value(section).expect("section")
        else {
            panic!("section")
        };
        middle.children = std::mem::take(&mut root.children);
        root.children.push(sm::Node::Element(middle));
        let expanded = expand(&source, Some(800.0));
        transform(&nested_target(&expanded.model, &[0, 0])).cloned()
    };
    let own = compiled_transform(".panel { transform: translateY(3px) }");
    let literal = compiled_transform(".panel { translate: 17px; transform: translateY(3px) }");
    assert_ne!(own, literal);
    assert_eq!(source("translate: inherit"), literal);
    for reset in ["", "none", "initial", "unset", "revert"] {
        let middle = if reset.is_empty() {
            String::new()
        } else {
            format!("translate: {reset}")
        };
        assert_eq!(source(&middle), own, "{reset}");
    }
}

#[test]
fn transform_inheritance_uses_winners_in_the_right_environment() {
    let css =
        "main { translate: 4px; scale: 2 } @media (min-width: 700px) { main { translate: 9px } }
               main > .panel { translate: inherit } .panel { translate: 14px; scale: none }";
    let source = keyframe_var_source(css);
    for (width, px) in [(390., 4), (800., 9)] {
        let expanded = expand(&source, Some(width));
        assert_eq!(
            transform(&target(&expanded.model)).cloned(),
            compiled_transform(&format!(".panel {{ translate: {px}px }}"))
        );
    }
    let parent = "main { translate: 7px; rotate: 30deg }";
    for executed in [false, true] {
        let child = inline_panel(parent, "translate: inherit; scale: 2", executed);
        assert_eq!(
            transform(&child).cloned(),
            compiled_transform(".panel { translate: 7px; scale: 2 }")
        );
        let reset = inline_panel(
            &format!("{parent} .panel {{ translate: none !important }}"),
            "translate: inherit",
            executed,
        );
        assert_eq!(transform(&reset), None);
    }
    let unresolved =
        compiled_transform("main { translate: 1em } .panel { translate: inherit; rotate: 30deg }");
    assert!(
        matches!(unresolved, Some(sm::StyleValue::Unresolved { .. })),
        "{unresolved:?}"
    );
}

#[test]
fn transform_inherit_competes_with_parent_inline_input_per_property() {
    for (rule, expected) in [
        ("translate: 3px", "translate: 21px"),
        ("translate: 3px !important", "translate: 3px"),
        ("translate: none !important", ""),
    ] {
        let mut source = keyframe_var_source(&format!(
            "main {{ {rule}; rotate: 30deg }} .panel {{ translate: inherit; scale: 2 }}"
        ));
        let sm::Node::Element(root) = &mut source.components[0].root else {
            panic!("main")
        };
        root.props.insert(
            "style".into(),
            serde_json::from_value(json!({"kind":"object","properties":{
                "translate":{"kind":"literal","value":"21px"},
                "transform":{"kind":"literal","value":"scale(5)"}
            }}))
            .expect("style object"),
        );
        assert_eq!(
            transform(&keyframe_var_panel(&source)).cloned(),
            compiled_transform(&format!(".panel {{ scale: 2; {expected} }}")),
            "{rule}"
        );
    }
}

#[test]
fn transform_em_uses_the_declaring_font_and_preserves_reference_box_percentages() {
    let mut source = keyframe_var_source(
        "main { font: 20px/1 sans-serif; --step: 1.5em; translate: var(--step) 25%; transform: translate(-1em, 50%) }
         section { font-size: 40px; --step: 8em; translate: inherit; transform: inherit }
         article { font-size: 10px; translate: inherit; transform: inherit }
         .panel { font-size: 8px; translate: inherit; transform: inherit; rotate: 30deg }",
    );
    let sm::Node::Element(root) = &mut source.components[0].root else {
        panic!("main")
    };
    for tag in ["article", "section"] {
        let node = element(tag, tag, "ancestor", vec![], vec![]);
        let sm::Node::Element(mut ancestor) = serde_json::from_value(node).expect("ancestor")
        else {
            panic!("element")
        };
        ancestor.children = std::mem::take(&mut root.children);
        root.children.push(sm::Node::Element(ancestor));
    }
    let expanded = expand(&source, Some(800.0));
    let child = nested_target(&expanded.model, &[0, 0, 0]);
    let literal = compiled_transform(
        ".panel { translate: 30px 25%; transform: translate(-20px, 50%); rotate: 30deg }",
    );
    assert!(matches!(literal, Some(sm::StyleValue::Transforms { .. })));
    assert_eq!(transform(&child).cloned(), literal);
}

#[test]
fn transform_em_follows_font_winners_and_leaves_local_components_alone() {
    for (owner, px) in [
        ("font-size: 15pt", 20),
        ("font-size: 11px; font: 21px sans-serif", 21),
        ("font-size: 23px !important; font-size: 11px", 23),
        ("--size: 24px; font-size: var(--size)", 24),
        ("font-size: 0px", 0),
    ] {
        let css = format!(
            "main {{ {owner}; translate: 1em }} .panel {{ font-size: 50px; translate: inherit; transform: translateX(2em) }}"
        );
        let literal = compiled_transform(&format!(
            ".panel {{ translate: {px}px; transform: translateX(2em) }}"
        ));
        assert!(matches!(literal, Some(sm::StyleValue::Transforms { .. })));
        assert_eq!(compiled_transform(&css), literal, "{owner}");
    }
    assert_eq!(
        compiled_transform("main { font-size: 20px; translate: 1em } .panel { font-size: 40px }"),
        None
    );
    for owner in [
        "font-size: 4ch; translate: 1em",
        "font-size: 12px; translate: 2ex",
        "font-size: 12px; translate: 3cqw",
    ] {
        let value = compiled_transform(&format!(
            "main {{ {owner} }} .panel {{ font-size: 30px; translate: inherit }}"
        ));
        assert!(
            matches!(value, Some(sm::StyleValue::Unresolved { .. })),
            "{owner}: {value:?}"
        );
    }
}

#[test]
fn transform_em_uses_inline_font_competition_even_when_selectors_match_identically() {
    let mut source = keyframe_var_source(
        "section { font-size: 8px; translate: 2em } .panel { font-size: 50px; translate: inherit }",
    );
    let sm::Node::Element(root) = &mut source.components[0].root else {
        panic!("main")
    };
    let panels = [12,23].map(|px| {
        let mut section = element(&format!("section{px}"), "section", "ancestor", vec![
            element(&format!("panel{px}"), "div", "panel", vec![], vec![])
        ], vec![]);
        section["props"]["style"] = json!({"kind":"object","properties":{"fontSize":{"kind":"literal","value":format!("{px}px")}}});
        serde_json::from_value(section).expect("inline font")
    });
    root.children = panels.into();
    let expanded = expand(&source, Some(800.0));
    for (i, expected) in [24, 46].into_iter().enumerate() {
        let panel = nested_target(&expanded.model, &[i, 0]);
        assert_eq!(
            transform(&panel).cloned(),
            compiled_transform(&format!(".panel {{ translate: {expected}px }}"))
        );
    }
}

#[test]
fn transform_em_stays_unresolved_when_the_owner_font_winner_is_conditional() {
    let source = keyframe_var_source(
        "main { font-size: 18px; translate: 1em }
         @media (min-width: 600px) { main { font-size: 32px } }
         .panel { font-size: 50px; translate: inherit }",
    );
    let unknown = expand(&source, None);
    let panel = target(&unknown.model);
    assert!(
        matches!(transform(&panel), Some(sm::StyleValue::Unresolved { .. })),
        "{:?}",
        transform(&panel)
    );
    for (width, px) in [(390.0, 18), (1440.0, 32)] {
        let known = expand(&source, Some(width));
        assert_eq!(
            transform(&target(&known.model)).cloned(),
            compiled_transform(&format!(".panel {{translate: {px}px}}"))
        );
    }
}
