//! `currentcolor`, system colours and colour mixing.

use crate::support::cases::{expand, expand_with_media};
use crate::support::model::{class, close_static_document, declaration, element, model};
use crate::support::rules::{custom_rule, rule, width_rule};
use crate::support::values::target;
use dui_core::source_model as sm;
use dui_expand::MediaEnvironment;
use serde_json::json;

#[test]
fn omitted_border_color_currentcolor_uses_the_computed_color() {
    let mut border = rule(
        "r1",
        "test",
        json!({"compounds":[{"universal":true}]}),
        ([0, 0, 0], None, 1, false),
        "border",
        vec![
            json!({"cssProperty":"border-top-width","value":{"kind":"length","value":0.0,"unit":"px"}}),
            json!({"cssProperty":"border-top-style","value":{"kind":"keyword","value":"solid"}}),
        ],
        json!(null),
    );
    border["declarations"][0]["omittedLonghandResets"] = json!([
        {"cssProperty":"border-top-color","value":{"kind":"keyword","value":"currentcolor"}}
    ]);
    let mut color = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 42.0);
    color["declarations"][0]["cssProperty"] = json!("color");
    color["declarations"][0]["longhands"] = json!([
        {"cssProperty":"color","value":{"kind":"color","value":"#112233"}}
    ]);
    let target_decl = declaration("borderTopColor", "border-top-color");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![border, color], vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let border_color = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BorderTopColor)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(border_color, Some(sm::StyleValue::Color { value, .. }) if value == "#112233"),
        "{target:#?}"
    );
}

#[test]
fn background_color_currentcolor_uses_the_computed_color() {
    let mut background = width_rule("r1", json!({"compounds":[{"universal":true}]}), 1, 42.0);
    background["declarations"][0]["cssProperty"] = json!("background-color");
    background["declarations"][0]["longhands"] = json!([
        {"cssProperty":"background-color","value":{"kind":"keyword","value":"currentcolor"}}
    ]);
    let mut color = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 42.0);
    color["declarations"][0]["cssProperty"] = json!("color");
    color["declarations"][0]["longhands"] = json!([
        {"cssProperty":"color","value":{"kind":"color","value":"#112233"}}
    ]);
    let target_decl = declaration("background", "background-color");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![background, color], vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let background_color = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Background)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(background_color, Some(sm::StyleValue::Color { value, .. }) if value == "#112233"),
        "background-color: currentcolor resolves to the computed color: {target:#?}"
    );
}

#[test]
fn color_currentcolor_inherits_the_parent_computed_color() {
    let mut current = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    current["declarations"][0]["cssProperty"] = json!("color");
    current["declarations"][0]["longhands"] = json!([
        {"cssProperty":"color","value":{"kind":"keyword","value":"currentcolor"}}
    ]);
    let mut parent_color = width_rule("r2", json!({"compounds":[class(&["shell"])]}), 2, 42.0);
    parent_color["declarations"][0]["cssProperty"] = json!("color");
    parent_color["declarations"][0]["longhands"] = json!([
        {"cssProperty":"color","value":{"kind":"color","value":"#445566"}}
    ]);
    let target_decl = declaration("color", "color");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![current, parent_color], vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let color_value = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Color)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(color_value, Some(sm::StyleValue::Color { value, .. }) if value == "#445566"),
        "color: currentcolor inherits the parent computed color: {target:#?}"
    );
}

#[test]
fn system_colors_resolve_from_the_measured_chromium_profile() {
    for (keyword, expected_light, expected_dark) in [
        ("canvastext", "#000000", "#ffffff"),
        ("canvas", "#ffffff", "#121212"),
    ] {
        let mut color = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
        color["declarations"][0]["cssProperty"] = json!("color");
        color["declarations"][0]["longhands"] = json!([
            {"cssProperty":"color","value":{"kind":"keyword","value":keyword}}
        ]);
        for (scheme, expected) in [
            (sm::ColorScheme::Light, expected_light),
            (sm::ColorScheme::Dark, expected_dark),
        ] {
            let target_decl = declaration("color", "color");
            let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
            let root = element("root@0", "section", "shell", vec![target_node], vec![]);
            let mut source = model(root, vec![color.clone()], vec![]);
            close_static_document(&mut source);
            let expanded = expand_with_media(
                &source,
                Some(800.0),
                false,
                MediaEnvironment {
                    prefers_color_scheme: Some(scheme),
                    ..MediaEnvironment::default()
                },
            );
            let target = target(&expanded.model);
            let color_value = target
                .style
                .iter()
                .find(|declaration| declaration.property == sm::StyleProperty::Color)
                .map(|declaration| &declaration.value);
            assert!(
                matches!(color_value, Some(sm::StyleValue::Color { value, .. }) if value == expected),
                "{keyword} resolves to measured {expected} in {scheme:?}: {target:#?}"
            );
        }
    }
}

#[test]
fn currentcolor_walk_sees_resolved_system_colors() {
    let mut color = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 42.0);
    color["declarations"][0]["cssProperty"] = json!("color");
    color["declarations"][0]["longhands"] = json!([
        {"cssProperty":"color","value":{"kind":"keyword","value":"canvastext"}}
    ]);
    let mut border = rule(
        "r2",
        "test",
        json!({"compounds":[{"universal":true}]}),
        ([0, 0, 0], None, 2, false),
        "border",
        vec![
            json!({"cssProperty":"border-top-width","value":{"kind":"length","value":1.0,"unit":"px"}}),
            json!({"cssProperty":"border-top-style","value":{"kind":"keyword","value":"solid"}}),
        ],
        json!(null),
    );
    border["declarations"][0]["omittedLonghandResets"] = json!([
        {"cssProperty":"border-top-color","value":{"kind":"keyword","value":"currentcolor"}}
    ]);
    let target_decl = declaration("borderTopColor", "border-top-color");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![color, border], vec![]);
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
    let border_color = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BorderTopColor)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(border_color, Some(sm::StyleValue::Color { value, .. }) if value == "#000000"),
        "currentcolor resolves through the system color: {target:#?}"
    );
}

#[test]
fn custom_property_color_mix_keeps_interpolation_space() {
    let mut custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--muted",
        json!({"kind":"color","value":"#f1f5f9"}),
    );
    custom["declarations"][0]["from"]["text"] = json!("--muted:oklch(96.8% .007 247.896);");
    let background_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "background-color",
        vec![
            json!({"cssProperty":"background-color","value":{"kind":"unresolved","text":"color-mix(in oklab, var(--muted) 25%, transparent)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let target_decl = declaration("background", "background-color");
    let target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let expanded = expand(
        &model(root, vec![custom, background_rule], vec![]),
        Some(800.0),
    );
    let target = target(&expanded.model);
    let background = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Background)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(background, Some(sm::StyleValue::Color { value, css }) if value == "#f1f5f940" && css.as_deref() == Some("oklab(0.968 -0.00263402 -0.00648552 / 0.25)")),
        "background keeps the exact oklab interpolation-space result with an sRGB fallback: {target:#?}"
    );
}
