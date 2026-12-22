//! Style objects evaluated at run time.

use super::support::{
    built_css_rule, built_css_rule_with_declarations, component, element, expand,
    expand_inline_style_object, expand_with_built_css_rules, location, model, root_component, slot,
};
use crate::runtime::style_input::runtime_mask_input;
use crate::runtime::value::{RuntimeObject, RuntimeValue};
use dui_core::source_model as sm;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn a_mask_shorthand_beside_another_mask_key_has_no_known_order() {
    let object = |entries: &[(&str, &str)]| RuntimeObject {
        fields: entries
            .iter()
            .map(|(key, value)| ((*key).to_owned(), RuntimeValue::String((*value).into())))
            .collect(),
        closed: true,
        excluded_keys: BTreeSet::new(),
    };
    let value = |entries: &[(&str, &str)]| {
        runtime_mask_input(&object(entries))
            .expect("mask input")
            .inline_value()
            .0
    };
    let mixed = value(&[("mask", "url(a.svg) no-repeat"), ("WebkitMaskSize", "20px")]);
    assert!(
        matches!(&mixed, sm::StyleValue::Unresolved { reason, .. } if reason.contains("mask-layer")),
        "{mixed:?}"
    );
    let sm::StyleValue::Unresolved { text, .. } = &mixed else {
        unreachable!()
    };
    assert!(text.contains("declaration order"), "{text}");
    assert!(matches!(
        value(&[("mask", "url(a.svg) no-repeat")]),
        sm::StyleValue::FillLayers { .. }
    ));
    // css-5: keys that write the same longhand values compose in any order.
    let pair = value(&[
        ("WebkitMask", "url(a.svg) no-repeat center"),
        ("mask", "url(a.svg) no-repeat center"),
    ]);
    assert!(
        matches!(pair, sm::StyleValue::FillLayers { .. }),
        "{pair:?}"
    );
    // Two keys with different values for one longhand have no known order.
    let sizes = value(&[("WebkitMaskSize", "10px"), ("maskSize", "20px")]);
    assert!(
        matches!(&sizes, sm::StyleValue::Unresolved { text, .. } if text.contains("declaration order")),
        "{sizes:?}"
    );
}

#[test]
fn runtime_style_objects_fold_dynamic_dimensions_and_transforms() {
    let plus = |left: Value, right: Value| json!({"kind":"binary","operator":"+","left":left,"right":right});
    let x = json!({"kind":"slot","slot":"root.x"});
    let y = json!({"kind":"slot","slot":"root.y"});
    let transform = plus(
        plus(
            plus(
                plus(
                    json!({"kind":"literal","value":""}),
                    json!({"kind":"literal","value":"translate("}),
                ),
                x.clone(),
            ),
            json!({"kind":"literal","value":"px, "}),
        ),
        plus(y.clone(), json!({"kind":"literal","value":"px)"})),
    );
    let mut root_element = element("root@0", "div", vec![]);
    root_element["props"] = json!({
        "style": {
            "kind":"conditional",
            "condition":{"kind":"slot","slot":"root.x"},
            "consequent":{
                "kind":"object",
                "properties":{
                    "width":{"kind":"literal","value":"320px"},
                    "height":plus(x, json!({"kind":"literal","value":20})),
                    "transform":transform,
                }
            },
            "alternate":{"kind":"undefined"}
        }
    });
    let source = model(vec![component(
        "root",
        root_element,
        vec![slot("root", "x", "prop"), slot("root", "y", "prop")],
    )]);
    sm::validate(&source).expect("valid dynamic style model");
    let mut slots = BTreeMap::new();
    slots.insert("root.x".to_owned(), json!(12));
    slots.insert("root.y".to_owned(), json!(34));
    let expanded = expand(&source, slots).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    assert!(root.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::Width
            && matches!(&declaration.value, sm::StyleValue::Length { value, .. } if *value == 320.0)
    }));
    assert!(root.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::Height
            && matches!(&declaration.value, sm::StyleValue::Length { value, .. } if *value == 32.0)
    }));
    assert!(root.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::Transform
            && matches!(&declaration.value, sm::StyleValue::Transforms { operations } if operations.iter().any(|operation| {
                matches!(operation, sm::TransformOperation::Translate(translate)
                    if translate.translate.x.value == 12.0 && translate.translate.y.value == 34.0)
            }))
    }));
}

#[test]
fn dynamic_transform_operations_follow_paint_order() {
    let plus = |left: Value, right: Value| json!({"kind":"binary","operator":"+","left":left,"right":right});
    let transform = plus(
        plus(
            json!({"kind":"literal","value":"translate("}),
            json!({"kind":"slot","slot":"root.x"}),
        ),
        json!({"kind":"literal","value":"px, 4px) scale(0.5)"}),
    );
    let mut root_element = element("root@0", "div", vec![]);
    root_element["props"] = json!({
        "style": {"kind":"object","properties":{"transform":transform}}
    });
    let source = model(vec![component(
        "root",
        root_element,
        vec![slot("root", "x", "prop")],
    )]);
    sm::validate(&source).expect("valid model");
    let mut slots = BTreeMap::new();
    slots.insert("root.x".to_owned(), json!(12));
    let expanded = expand(&source, slots).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    let declaration = root
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Transform)
        .expect("transform declaration");
    let sm::StyleValue::Transforms { operations } = &declaration.value else {
        panic!("expected transforms")
    };
    assert!(
        matches!(operations.first(), Some(sm::TransformOperation::Scale(_))),
        "scale paints before the written translate: {operations:?}"
    );
    assert!(
        matches!(
            operations.last(),
            Some(sm::TransformOperation::Translate(_))
        ),
        "translate is the outermost operation: {operations:?}"
    );
}

#[test]
fn runtime_style_replacements_drop_incomplete_cascade_evidence() {
    let mut root_element = element("root@0", "path", vec![]);
    root_element["props"] = json!({
        "style": {
            "kind":"object",
            "properties":{"opacity":{"kind":"literal","value":0.4},"stroke":{"kind":"literal","value":"var(--primary)"},"strokeWidth":{"kind":"literal","value":4},"motionPath":{"kind":"object","properties":{}}}
        }
    });
    root_element["style"] = json!([{
        "property":"opacity",
        "value":{"kind":"unresolved","text":"opacity:0.2","reason":"Cannot prove the winning built CSS cascade"},
        "cascade":{"candidateSetId":"c000001","cssProperty":"opacity","proof":"definition-local-incomplete"},
        "from":{"syntax":"stylesheet","text":"opacity:0.2","location":location()},
    }]);
    root_element["unresolvedStyle"] = json!([
        {"syntax":"inline","text":"stroke: edge.stroke","reason":"Unsupported style syntax","location":location()},
        {"syntax":"inline","text":"strokeWidth: edge.strokeWidth","reason":"Unsupported style syntax","location":location()},
        {"syntax":"inline","text":"opacity: edge.opacity","reason":"Unsupported style syntax","location":location()},
        {"syntax":"inline","text":"motionPath: edge.motionPath","reason":"Unsupported style syntax","location":location()},
    ]);
    let source = model(vec![component("root", root_element, vec![])]);
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    let opacity = root
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Opacity)
        .expect("opacity declaration");
    assert!(matches!(
        opacity.value,
        sm::StyleValue::Number { value } if value == 0.4
    ));
    assert_eq!(opacity.cascade, None);
    let style_prop = serde_json::to_string(root.props.get("style").expect("style prop"))
        .expect("style prop json");
    assert!(style_prop.contains("stroke"), "{style_prop}");
    assert!(style_prop.contains("strokeWidth"), "{style_prop}");
    assert!(
        !root
            .unresolved_style
            .iter()
            .any(|entry| entry.text.starts_with("strokeWidth:")),
        "a proven scalar inline value resolves its extraction fallback: {:?}",
        root.unresolved_style
    );
    assert!(
        root.unresolved_style
            .iter()
            .any(|entry| entry.text.starts_with("motionPath:")),
        "a non-scalar object value must keep its extraction fallback: {:?}",
        root.unresolved_style
    );
}

#[test]
fn proven_runtime_class_and_style_objects_replace_extraction_fallbacks() {
    let mut root_element = element("root@0", "div", vec![]);
    root_element["props"] = json!({
        "className":{"kind":"conditional","condition":{"kind":"literal","value":false},"consequent":{"kind":"literal","value":"reference-frame"},"alternate":{"kind":"literal","value":"image-frame"}},
        "style":{"kind":"object","properties":{"aspectRatio":{"kind":"literal","value":"1280 / 872"}}}
    });
    root_element["unresolvedStyle"] = json!([
        {"syntax":"class","text":"className={sourceCard ? \"reference-frame\" : \"image-frame\"}","reason":"Unsupported style syntax","location":location()},
        {"syntax":"inline","text":"style={{ aspectRatio: \"1280 / 872\" }}","reason":"Unsupported style syntax","location":location()},
    ]);
    let source = model(vec![component("root", root_element, vec![])]);
    sm::validate(&source).expect("valid runtime class and style model");
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    assert_eq!(
        root.props.get("className"),
        Some(&sm::Expr::Literal {
            value: json!("image-frame")
        })
    );
    let aspect = root
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::AspectRatio)
        .expect("aspect-ratio declaration");
    assert!(matches!(
        aspect.value,
        sm::StyleValue::Number { value } if (value - (1280.0 / 872.0)).abs() < 0.000001
    ));
    assert!(root.unresolved_style.is_empty());
}

fn background_values_by_property(
    element: &sm::Element,
) -> Vec<(sm::StyleProperty, sm::StyleValue)> {
    [
        sm::StyleProperty::Background,
        sm::StyleProperty::FillLayers,
        sm::StyleProperty::BackgroundClip,
        sm::StyleProperty::DotRadius,
        sm::StyleProperty::DotColor,
        sm::StyleProperty::TileWidth,
        sm::StyleProperty::TileHeight,
    ]
    .iter()
    .filter_map(|property| {
        element
            .style
            .iter()
            .find(|declaration| declaration.property == *property)
            .map(|declaration| (*property, declaration.value.clone()))
    })
    .collect()
}

#[test]
fn runtime_background_matches_equivalent_stylesheet_declaration() {
    for (inline_key, css_property, raw) in [
        ("background", "background", "rgb(17, 24, 39)"),
        (
            "background",
            "background",
            "linear-gradient(to right, #ff0000, #0000ff) rgb(17, 24, 39)",
        ),
        ("backgroundImage", "background-image", "none"),
    ] {
        let inline_root = expand_inline_style_object(json!({
            inline_key:{"kind":"literal","value":raw}
        }));
        let sheet_expanded =
            expand_with_built_css_rules(vec![built_css_rule("r0", 0, css_property, raw)]);
        let sm::Node::Element(sheet_root) = &root_component(&sheet_expanded.model).root else {
            panic!("stylesheet root must be an element")
        };
        let inline_values = background_values_by_property(&inline_root);
        assert_eq!(
            inline_values,
            background_values_by_property(sheet_root),
            "{css_property}: {raw}"
        );
        let inline_value = |property| {
            inline_values
                .iter()
                .find(|(candidate, _)| *candidate == property)
                .map(|(_, value)| value)
        };
        match raw {
            "rgb(17, 24, 39)" => {
                assert!(matches!(
                    inline_value(sm::StyleProperty::Background),
                    Some(sm::StyleValue::Color { value, .. }) if value == "#111827"
                ));
                assert!(matches!(
                    inline_value(sm::StyleProperty::FillLayers),
                    Some(sm::StyleValue::FillLayers { layers }) if layers.is_empty()
                ));
            }
            "linear-gradient(to right, #ff0000, #0000ff) rgb(17, 24, 39)" => {
                assert!(matches!(
                    inline_value(sm::StyleProperty::FillLayers),
                    Some(sm::StyleValue::FillLayers { layers })
                        if matches!(layers.as_slice(), [layer] if matches!(layer.paint, sm::FillPaint::LinearGradient { .. }))
                ));
            }
            "none" => {
                assert!(inline_value(sm::StyleProperty::Background).is_none());
                assert!(matches!(
                    inline_value(sm::StyleProperty::FillLayers),
                    Some(sm::StyleValue::FillLayers { layers }) if layers.is_empty()
                ));
            }
            _ => {}
        }
    }
}

#[test]
fn runtime_replaced_content_fit_and_position_reach_the_model() {
    let inline_root = expand_inline_style_object(json!({
        "objectFit":{"kind":"literal","value":"cover"},
        "objectPosition":{"kind":"literal","value":"right 10px bottom 20px"}
    }));
    let fit = inline_root
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::ReplacedContentFit)
        .expect("missing replacedContentFit");
    assert!(matches!(
        fit.value,
        sm::StyleValue::Keyword { ref value } if value == "cover"
    ));
    let position = inline_root
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::ReplacedContentPosition)
        .expect("missing replacedContentPosition");
    let sm::StyleValue::Position { x, y } = &position.value else {
        panic!(
            "replacedContentPosition must be typed: {:?}",
            position.value
        )
    };
    assert_eq!(x.alignment, 1.0);
    assert_eq!(x.offset, Some(sm::LengthSum::px(-10.0)));
    assert_eq!(y.alignment, 1.0);
    assert_eq!(y.offset, Some(sm::LengthSum::px(-20.0)));
}

#[test]
fn runtime_background_longhands_match_equivalent_stylesheet_block() {
    let image = "radial-gradient(#cecece 0.8px, transparent 0.8px)";
    let size = "20px 20px";
    let inline_root = expand_inline_style_object(json!({
        "backgroundImage":{"kind":"literal","value":image},
        "backgroundSize":{"kind":"literal","value":size}
    }));
    let sheet_expanded = expand_with_built_css_rules(vec![built_css_rule_with_declarations(
        "r0",
        0,
        &[("background-image", image), ("background-size", size)],
    )]);
    let sm::Node::Element(sheet_root) = &root_component(&sheet_expanded.model).root else {
        panic!("stylesheet root must be an element")
    };
    assert_eq!(
        background_values_by_property(&inline_root),
        background_values_by_property(sheet_root)
    );
}

#[test]
fn runtime_border_image_parts_compose_into_one_value() {
    let value = |object: serde_json::Value| {
        let root = expand_inline_style_object(object);
        root.style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::BorderImage)
            .map(|declaration| declaration.value.clone())
    };
    // A numeric slice is the unitless number a runtime passes through.
    let Some(sm::StyleValue::NineSlice { slice, .. }) = value(json!({
        "borderImageSource":{"kind":"literal","value":"url(frame.png)"},
        "borderImageSlice":{"kind":"literal","value":30}
    })) else {
        panic!("nine slice")
    };
    assert_eq!(slice.top, sm::NineSliceAmount::Number(30.0));
    let Some(sm::StyleValue::NineSlice { slice, repeat, .. }) = value(json!({
        "borderImage":{"kind":"literal","value":"url(frame.png) 30 round"}
    })) else {
        panic!("nine slice")
    };
    assert_eq!(slice.left, sm::NineSliceAmount::Number(30.0));
    assert_eq!(repeat.x, sm::NineSliceRepeat::Round);
    assert!(matches!(
        value(json!({
            "borderImage":{"kind":"literal","value":"url(frame.png) 30"},
            "borderImageWidth":{"kind":"literal","value":"2"}
        })),
        Some(sm::StyleValue::Unresolved { .. })
    ));
}

#[test]
fn a_runtime_mask_box_image_composes_into_one_mask_border() {
    let declarations = |object: serde_json::Value| {
        let root = expand_inline_style_object(object);
        root.style
            .iter()
            .filter(|declaration| declaration.property == sm::StyleProperty::MaskBorder)
            .map(|declaration| declaration.value.clone())
            .collect::<Vec<_>>()
    };
    let composed = declarations(json!({
        "WebkitMaskBoxImage":{"kind":"literal","value":"url(a.png)"}
    }));
    let [sm::StyleValue::NineSlice { fill, width, .. }] = composed.as_slice() else {
        panic!("one mask border: {composed:?}")
    };
    assert!(*fill);
    assert_eq!(
        width.top,
        sm::NineSliceAmount::Keyword(sm::NineSliceKeyword::Auto)
    );
    // The part keywords of the expanded shorthand no longer overwrite the value.
    assert!(matches!(
        declarations(json!({
            "WebkitMaskBoxImage":{"kind":"literal","value":"url(a.png) 10 / 4px round"}
        }))
        .as_slice(),
        [sm::StyleValue::NineSlice { .. }]
    ));
}

#[test]
fn a_runtime_corner_writes_both_radii() {
    let root = expand_inline_style_object(json!({
        "borderRadius":{"kind":"literal","value":"30px / 10px"},
        "borderTopLeftRadius":{"kind":"literal","value":5}
    }));
    let value = |property| {
        let mut declarations = root.style.iter().rev();
        declarations
            .find(|declaration| declaration.property == property)
            .map(|declaration| declaration.value.clone())
    };
    let px = |value| {
        Some(sm::StyleValue::Length {
            value,
            unit: sm::LengthUnit::Px,
        })
    };
    let auto = Some(sm::StyleValue::Keyword {
        value: "auto".into(),
    });
    assert_eq!(value(sm::StyleProperty::BorderTopRightRadius), px(30.0));
    assert_eq!(value(sm::StyleProperty::BorderTopRightRadiusY), px(10.0));
    assert_eq!(value(sm::StyleProperty::BorderTopLeftRadius), px(5.0));
    assert_eq!(value(sm::StyleProperty::BorderTopLeftRadiusY), auto);
}

#[test]
fn a_runtime_logical_corner_shape_sets_no_physical_corner() {
    let root = expand_inline_style_object(json!({
        "borderRadius":{"kind":"literal","value":"20px"},
        "cornerStartStartShape":{"kind":"literal","value":"bevel"}
    }));
    for property in [
        sm::StyleProperty::CornerTopLeftShape,
        sm::StyleProperty::CornerTopRightShape,
        sm::StyleProperty::CornerBottomRightShape,
        sm::StyleProperty::CornerBottomLeftShape,
    ] {
        let value = root
            .style
            .iter()
            .find(|declaration| declaration.property == property)
            .map(|declaration| &declaration.value);
        assert!(
            matches!(value, None | Some(sm::StyleValue::Unresolved { .. })),
            "{property:?}: {value:?}"
        );
    }
}

#[test]
fn background_longhands_from_separate_rules_apply_to_the_winning_image() {
    let fill = |rules: &[(&str, &str)]| {
        let expanded = expand_with_built_css_rules(
            rules
                .iter()
                .enumerate()
                .map(|(index, rule)| {
                    built_css_rule_with_declarations(&format!("r{index}"), index as u32, &[*rule])
                })
                .collect(),
        );
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("stylesheet root must be an element")
        };
        root.style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::FillLayers)
            .map(|declaration| declaration.value.clone())
            .expect("fill layers")
    };
    let image = ("background-image", "linear-gradient(red, blue)");
    let sm::StyleValue::FillLayers { layers } = fill(&[
        ("background-repeat", "no-repeat"),
        ("background-position", "center"),
        image,
        ("background-origin", "content-box"),
        ("background-clip", "padding-box"),
        ("background-position-x", "right 4px"),
        ("background-size", "20px"),
    ]) else {
        panic!("composed layers")
    };
    let layer = &layers[0];
    let position = layer.position.as_ref().expect("position");
    assert_eq!((position.x.alignment, position.y.alignment), (1.0, 0.5));
    assert_eq!(position.x.offset, Some(sm::LengthSum::px(-4.0)));
    assert_eq!(layer.origin, Some(sm::FillBox::ContentBox));
    assert_eq!(layer.clip, Some(sm::FillBox::PaddingBox));
    assert!(matches!(
        layer.repeat,
        Some(sm::FillRepeat {
            x: sm::FillRepeatMode::NoRepeat,
            y: sm::FillRepeatMode::NoRepeat
        })
    ));
    // A later whole position replaces the axis again.
    let sm::StyleValue::FillLayers { layers } = fill(&[
        image,
        ("background-position-x", "right"),
        ("background-position", "left top"),
    ]) else {
        panic!("composed layers")
    };
    let position = layers[0].position.as_ref().expect("position");
    assert_eq!((position.x.alignment, position.y.alignment), (0.0, 0.0));
    // An unreadable part leaves the whole fill unresolved instead of dropping it.
    assert!(matches!(
        fill(&[image, ("background-repeat", "sometimes")]),
        sm::StyleValue::Unresolved { .. }
    ));
}

#[test]
fn runtime_background_unsupported_values_keep_specific_reasons() {
    let image = "radial-gradient(#cecece 0.8px, transparent 0.8px)";
    let inline_root = expand_inline_style_object(json!({
        "backgroundImage":{"kind":"literal","value":image},
        "backgroundSize":{"kind":"literal","value":"nonsense"}
    }));
    let fill_layers = inline_root
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FillLayers)
        .expect("fill layer declaration");
    let sm::StyleValue::Unresolved { reason, .. } = &fill_layers.value else {
        panic!("unsupported background-size must not resolve fill layers")
    };
    assert_eq!(
        reason,
        "background-size requires unsupported layered-fill evaluation"
    );

    let inline_root = expand_inline_style_object(json!({
        "background":{"kind":"literal","value":"linear-gradient(to middle, #000, #fff)"}
    }));
    let fill_layers = inline_root
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::FillLayers)
        .expect("fill layer declaration");
    let sm::StyleValue::Unresolved { reason, .. } = &fill_layers.value else {
        panic!("unsupported gradient direction must not resolve fill layers")
    };
    assert_eq!(
        reason,
        "background-image requires unsupported layered-fill evaluation"
    );
}
