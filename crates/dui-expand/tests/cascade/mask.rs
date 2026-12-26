//! Masks, mask borders and their layers.

use crate::support::cases::{expand, inline_panel};
use crate::support::model::{class, declaration, element, location, model, model_with_keyframes};
use crate::support::rules::{built_css_rule, keyframes, rule};
use crate::support::values::{panel_value, target};
use dui_core::source_model as sm;
use serde_json::{Value, json};

fn composed_mask(rules: Vec<Value>) -> sm::StyleValue {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![declaration("maskLayers", "mask-image")],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(&model(root, rules, vec![]), Some(800.0));
    target(&expanded.model)
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::MaskLayers)
        .map(|declaration| declaration.value.clone())
        .expect("maskLayers")
}

#[test]
fn mask_geometry_survives_custom_property_substitution() {
    let once = sm::FillRepeat {
        x: sm::FillRepeatMode::NoRepeat,
        y: sm::FillRepeatMode::NoRepeat,
    };
    let twenty = sm::FillSize::Explicit {
        width: Some(sm::LengthSum::px(20.0)),
        height: None,
    };
    // A substituted shorthand keeps its repeat, position and size.
    let value = composed_mask(vec![
        built_css_rule("r1", 1, "--icon", "url(a.svg)"),
        built_css_rule("r2", 2, "mask", "var(--icon) no-repeat center / 20px"),
    ]);
    let sm::StyleValue::FillLayers { layers } = &value else {
        panic!("{value:#?}")
    };
    assert_eq!(layers[0].repeat, Some(once), "{layers:#?}");
    assert_eq!(layers[0].size, Some(twenty.clone()), "{layers:#?}");
    // A substituted longhand applies like a declared one.
    let value = composed_mask(vec![
        built_css_rule("r1", 1, "--s", "20px"),
        built_css_rule("r2", 2, "mask-image", "url(a.svg)"),
        built_css_rule("r3", 3, "mask-size", "var(--s)"),
    ]);
    let sm::StyleValue::FillLayers { layers } = &value else {
        panic!("{value:#?}")
    };
    assert_eq!(layers[0].size, Some(twenty), "{layers:#?}");
}

#[test]
fn inline_mask_longhands_combine_with_the_stylesheet_mask() {
    let inline = |text: &str| {
        let mut input = dui_css::mask::MaskInput::default();
        for piece in text.split(';') {
            if let Some((name, value)) = piece.split_once(':') {
                input.push(name.trim(), value.trim());
            }
        }
        let (value, _) = input.inline_value();
        json!({
            "property":"maskLayers",
            "value":serde_json::to_value(value).expect("value"),
            "from":{"syntax":"inline","text":text,"location":location()},
        })
    };
    let layer = |rules: Vec<Value>, inline_text: &str| {
        let target_node = element(
            "target@0",
            "div",
            "card",
            vec![],
            vec![declaration("maskLayers", "mask-image"), inline(inline_text)],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let expanded = expand(&model(root, rules, vec![]), Some(800.0));
        let values: Vec<_> = target(&expanded.model)
            .style
            .iter()
            .filter(|declaration| declaration.property == sm::StyleProperty::MaskLayers)
            .map(|declaration| declaration.value.clone())
            .collect();
        let Some(sm::StyleValue::FillLayers { layers }) = values.last() else {
            panic!("{values:#?}")
        };
        layers.clone()
    };
    // A sheet pair competes with each inline axis, and a sheet axis with an inline pair.
    let mut pair = built_css_rule("p", 1, "mask-position", "12px 23px");
    let mut axis = built_css_rule("x", 1, "-webkit-mask-position-x", "45px");
    for rule in [&mut pair, &mut axis] {
        rule["important"] = json!(true);
        rule["declarations"][0]["important"] = json!(true);
    }
    let layers = layer(
        vec![pair],
        "mask-image: url(x.svg); -webkit-mask-position-x: 60px",
    );
    assert_eq!(
        layers[0].position,
        dui_css::fill::parse_position("12px 23px")
    );
    let layers = layer(
        vec![axis],
        "mask-image: url(x.svg); mask-position: 60px 70px",
    );
    assert_eq!(
        layers[0].position,
        dui_css::fill::parse_position("45px 70px")
    );

    // The inline size applies to the stylesheet image instead of removing the mask.
    let layers = layer(
        vec![built_css_rule("r1", 1, "mask-image", "url(a.svg)")],
        "mask-size: 20px",
    );
    assert_eq!(layers.len(), 1, "{layers:#?}");
    assert!(matches!(
        layers[0].size,
        Some(sm::FillSize::Explicit { .. })
    ));
    // The inline image takes the stylesheet geometry.
    let layers = layer(
        vec![
            built_css_rule("r1", 1, "mask-size", "contain"),
            built_css_rule("r2", 2, "mask-repeat", "no-repeat"),
        ],
        "mask-image: url(x.svg)",
    );
    assert_eq!(layers[0].size, Some(sm::FillSize::Contain), "{layers:#?}");
    assert_eq!(
        layers[0].repeat.as_ref().map(|repeat| repeat.x),
        Some(sm::FillRepeatMode::NoRepeat)
    );
}

#[test]
fn inline_mask_longhands_lose_only_to_important_stylesheet_longhands() {
    // css-4: importance is compared per longhand, in both directions.
    let important = |id: &str, order: u32, css_property: &str, text: &str| {
        let mut rule = built_css_rule(id, order, css_property, text);
        rule["important"] = json!(true);
        rule["declarations"][0]["important"] = json!(true);
        rule
    };
    let inline = |text: &str| {
        let mut input = dui_css::mask::MaskInput::default();
        for piece in text.split(';') {
            if let Some((name, value)) = piece.split_once(':') {
                input.push(name.trim(), value.trim());
            }
        }
        let (value, _) = input.inline_value();
        json!({
            "property":"maskLayers",
            "value":serde_json::to_value(value).expect("value"),
            "from":{"syntax":"inline","text":text,"location":location()},
        })
    };
    let size = |rules: Vec<Value>, inline_text: &str| {
        let target_node = element(
            "target@0",
            "div",
            "card",
            vec![],
            vec![declaration("maskLayers", "mask-image"), inline(inline_text)],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let expanded = expand(&model(root, rules, vec![]), Some(800.0));
        let values: Vec<_> = target(&expanded.model)
            .style
            .iter()
            .filter(|declaration| declaration.property == sm::StyleProperty::MaskLayers)
            .map(|declaration| declaration.value.clone())
            .collect();
        let Some(sm::StyleValue::FillLayers { layers }) = values.last() else {
            panic!("{values:#?}")
        };
        layers[0].size.clone()
    };
    let px = |value: f64| {
        Some(sm::FillSize::Explicit {
            width: Some(sm::LengthSum::px(value)),
            height: None,
        })
    };
    // An important stylesheet size beats the normal inline size.
    let won = size(
        vec![
            built_css_rule("r1", 1, "mask-image", "linear-gradient(red, blue)"),
            important("r2", 2, "mask-size", "10px"),
        ],
        "mask-size: 20px",
    );
    assert_eq!(won, px(10.0), "{won:#?}");
    // An important stylesheet image does not take the inline size away.
    let kept = size(
        vec![important(
            "r1",
            1,
            "mask-image",
            "linear-gradient(red, blue)",
        )],
        "mask-size: 20px",
    );
    assert_eq!(kept, px(20.0), "{kept:#?}");
    // A fully declared inline mask loses the important longhand too.
    let full = size(
        vec![important("r2", 2, "mask-size", "10px")],
        "mask: linear-gradient(red, blue) 0 0 / 20px",
    );
    assert_eq!(full, px(10.0), "{full:#?}");
}

#[test]
fn animated_mask_geometry_leaves_the_composed_mask_unproven() {
    let animation = rule(
        "r3",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 3, false),
        "animation",
        vec![
            json!({"cssProperty":"animation","value":{"kind":"unresolved","text":"s 2s infinite","reason":"Cannot determine style value locally from built CSS"}}),
        ],
        json!(null),
    );
    for animated in ["mask-position", "mask"] {
        let target_node = element(
            "target@0",
            "div",
            "card",
            vec![],
            vec![declaration("maskLayers", "mask-image")],
        );
        let root = element("root@0", "section", "shell", vec![target_node], vec![]);
        let source = model_with_keyframes(
            root,
            vec![
                built_css_rule(
                    "r1",
                    1,
                    "mask-image",
                    "linear-gradient(90deg,#000,transparent)",
                ),
                built_css_rule("r2", 2, "mask-size", "300% 100%"),
                animation.clone(),
            ],
            vec![],
            vec![keyframes("s", &[animated])],
        );
        let expanded = expand(&source, Some(800.0));
        let value = target(&expanded.model)
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::MaskLayers)
            .map(|declaration| declaration.value.clone());
        assert!(
            matches!(&value, Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS animation keyframe effects are not part of the cascade proof"),
            "{animated}: {value:#?}"
        );
    }
}

#[test]
fn mask_longhands_compose_with_the_shorthand_in_one_cascade() {
    let shorthand = built_css_rule("r1", 1, "mask", "url(icon.svg) center / contain no-repeat");
    // A prefixed longhand declared later wins over the shorthand's own reset.
    let size = built_css_rule("r2", 2, "-webkit-mask-size", "50% 50%");
    let composite = built_css_rule("r3", 3, "mask-composite", "exclude");
    let filter = built_css_rule("r4", 4, "filter", "grayscale(1) blur(2px)");
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            declaration("maskLayers", "mask-image"),
            declaration("filter", "filter"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![shorthand, size, composite, filter], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let value = |property| {
        target
            .style
            .iter()
            .find(|declaration| declaration.property == property)
            .map(|declaration| declaration.value.clone())
    };
    let Some(sm::StyleValue::FillLayers { layers }) = value(sm::StyleProperty::MaskLayers) else {
        panic!("mask layers did not resolve: {target:#?}")
    };
    let [layer] = layers.as_slice() else {
        panic!("{layers:#?}")
    };
    let half = sm::LengthSum::Length(sm::Length {
        value: 50.0,
        unit: sm::LengthUnit::Percent,
    });
    assert_eq!(
        layer.size,
        Some(sm::FillSize::Explicit {
            width: Some(half.clone()),
            height: Some(half)
        })
    );
    assert_eq!(layer.composite, Some(sm::MaskComposite::Exclude));
    assert_eq!(layer.mode, Some(sm::MaskMode::MatchSource));
    assert_eq!(layer.origin, Some(sm::FillBox::BorderBox));
    assert_eq!(
        layer.repeat,
        Some(sm::FillRepeat {
            x: sm::FillRepeatMode::NoRepeat,
            y: sm::FillRepeatMode::NoRepeat
        })
    );
    assert_eq!(
        value(sm::StyleProperty::Filter),
        Some(sm::StyleValue::Filters {
            operations: vec![
                sm::FilterOperation::Grayscale { amount: 1.0 },
                sm::FilterOperation::Blur {
                    radius: sm::LengthSum::px(2.0)
                },
            ]
        })
    );
}

#[test]
fn mask_box_image_longhands_compose_into_the_mask_border() {
    // The shorthand keeps the middle slice; a later longhand replaces its part.
    let value = panel_value(
        ".panel { -webkit-mask-box-image: url(frame.svg) 10 / 4px round; \
         -webkit-mask-box-image-outset: 2px }",
        sm::StyleProperty::MaskBorder,
    );
    let Some(sm::StyleValue::NineSlice {
        slice,
        fill,
        width,
        outset,
        repeat,
        ..
    }) = value
    else {
        panic!("nine slice: {value:#?}");
    };
    assert!(fill);
    assert_eq!(slice.top, sm::NineSliceAmount::Number(10.0));
    let px = |value| {
        sm::NineSliceAmount::Length(
            sm::Length {
                value,
                unit: sm::LengthUnit::Px,
            }
            .into(),
        )
    };
    assert_eq!(width.left, px(4.0));
    assert_eq!(outset.top, px(2.0));
    assert_eq!(repeat.x, sm::NineSliceRepeat::Round);
    // A source alone takes the reference engine's initials: `0 fill`, width `auto`.
    let value = panel_value(
        ".panel { -webkit-mask-box-image-source: url(frame.svg) }",
        sm::StyleProperty::MaskBorder,
    );
    let Some(sm::StyleValue::NineSlice { fill, width, .. }) = value else {
        panic!("nine slice: {value:#?}");
    };
    assert!(fill);
    assert_eq!(
        width.top,
        sm::NineSliceAmount::Keyword(sm::NineSliceKeyword::Auto)
    );
    // The unprefixed name is not parsed by the reference engine and adds no value.
    assert_eq!(
        panel_value(
            ".panel { mask-border: url(frame.svg) 10 }",
            sm::StyleProperty::MaskBorder
        ),
        None
    );
}

#[test]
fn an_inline_mask_box_image_part_leaves_the_others_to_the_stylesheet() {
    // Each -webkit-mask-box-image longhand cascades on its own (CSS Cascade 5 §6).
    let class = ".panel { -webkit-mask-box-image: linear-gradient(red, blue) 30 / 5px round }";
    let part = |inline: &str, executed: bool| {
        let panel = inline_panel(class, inline, executed);
        let values: Vec<_> = panel
            .style
            .iter()
            .filter(|d| d.property == sm::StyleProperty::MaskBorder)
            .collect();
        assert_eq!(values.len(), 1, "{inline}: {values:#?}");
        let sm::StyleValue::NineSlice {
            slice,
            width,
            repeat,
            ..
        } = &values[0].value
        else {
            panic!("{inline}: {:#?}", values[0].value);
        };
        (slice.top.clone(), width.top.clone(), repeat.x)
    };
    let px = sm::NineSliceAmount::Length(
        sm::Length {
            value: 5.0,
            unit: sm::LengthUnit::Px,
        }
        .into(),
    );
    for executed in [false, true] {
        assert_eq!(
            part("-webkit-mask-box-image-slice: 10", executed),
            (
                sm::NineSliceAmount::Number(10.0),
                px.clone(),
                sm::NineSliceRepeat::Round
            )
        );
        assert_eq!(
            part("-webkit-mask-box-image-repeat: space", executed),
            (
                sm::NineSliceAmount::Number(30.0),
                px.clone(),
                sm::NineSliceRepeat::Space
            )
        );
    }
}
