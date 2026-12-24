//! Custom properties, registrations and `var()` fallbacks.

use crate::support::cases::{
    border_case, custom_width_case, custom_width_case_with_registrations, expand,
    expand_with_media, inline_custom_width_case,
};
use crate::support::model::{class, close_static_document, declaration, element, location, model};
use crate::support::rules::{
    custom_rule, pending_border_rule, registered_property, rule, uncertain_universal_custom_rule,
    var_width_rule, width_rule,
};
use crate::support::values::{border_value, target, width};
use dui_core::source_model as sm;
use dui_expand::MediaEnvironment;
use serde_json::{Value, json};

#[test]
fn important_layer_order_is_reversed_and_shorthand_resets_participate() {
    let layers = vec![
        json!({"name":"base","order":0}),
        json!({"name":"utilities","order":1}),
    ];
    let ast = json!({"compounds":[class(&["card"])]});
    let value = |width: f64| {
        vec![json!({"cssProperty":"width","value":{"kind":"length","value":width,"unit":"px"}})]
    };
    let rules = vec![
        rule(
            "a-base-normal",
            "x",
            ast.clone(),
            ([0, 1, 0], Some("base"), 1, false),
            "width",
            value(1.0),
            json!(null),
        ),
        rule(
            "b-utility-normal",
            "x",
            ast.clone(),
            ([0, 1, 0], Some("utilities"), 2, false),
            "width",
            value(2.0),
            json!(null),
        ),
        rule(
            "c-base-important",
            "x",
            ast.clone(),
            ([0, 1, 0], Some("base"), 3, true),
            "width",
            value(3.0),
            json!(null),
        ),
        rule(
            "d-utility-important",
            "x",
            ast.clone(),
            ([0, 1, 0], Some("utilities"), 4, true),
            "width",
            value(4.0),
            json!(null),
        ),
    ];
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, rules, layers);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 3.0),
        "important layered order must reverse"
    );

    let reset = json!({"cssProperty":"border","important":false,"longhands":[{"cssProperty":"border-top-width","value":{"kind":"length","value":1,"unit":"px"}}],
        "omittedLonghandResets":[
            {"cssProperty":"border-top-style","value":{"kind":"keyword","value":"none"}},
            {"cssProperty":"border-right-style","value":{"kind":"keyword","value":"none"}},
            {"cssProperty":"border-bottom-style","value":{"kind":"keyword","value":"none"}},
            {"cssProperty":"border-left-style","value":{"kind":"keyword","value":"none"}}],
        "from":{"syntax":"stylesheet","text":"border:1px","location":location()}});
    let mut reset_rule = width_rule("reset", json!({"compounds":[class(&["card"])]}), 1, 0.0);
    reset_rule["declarations"] = json!([reset]);
    let target_decl = declaration("borderStyle", "border-style");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, vec![reset_rule], vec![]);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(target.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::BorderStyle
            && matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "none")
    }));
}

#[test]
fn document_root_dark_class_and_colour_scheme_media_participate() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut dark_rule = width_rule(
        "r1",
        json!({"compounds":[class(&["dark"]),class(&["card"])],"combinators":["descendant"]}),
        1,
        44.0,
    );
    dark_rule["when"] = json!([{"query":"(prefers-color-scheme: dark)","colorScheme":"dark"}]);
    let mut source = model(root, vec![dark_rule], vec![]);
    source.document_style = serde_json::from_value(json!({
        "root":{"style":[{
            "property":"colorScheme","value":{"kind":"keyword","value":"dark"},
            "from":{"syntax":"stylesheet","text":"color-scheme:dark","location":location()}
        }]}
    }))
    .expect("document style");
    let expanded = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 44.0),
        "proven document dark evidence must complete the html ancestor and media condition"
    );
    let selected = expand_with_media(
        &source,
        Some(800.0),
        false,
        MediaEnvironment {
            prefers_color_scheme: Some(sm::ColorScheme::Light),
            ..MediaEnvironment::default()
        },
    );
    assert!(width(&target(&selected.model)).is_none());
    assert_eq!(
        selected
            .model
            .document_style
            .as_ref()
            .and_then(|doc| doc.color_scheme),
        Some(sm::ColorScheme::Dark)
    );
}

#[test]
fn document_scheme_class_resolves_inherited_custom_properties() {
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let custom = |id: &str, ast: Value, layer: Option<&str>, order: u32, color: f64| {
        rule(
            id,
            "test",
            ast,
            ([0, 1, 0], layer, order, false),
            "--x",
            vec![json!({"cssProperty":"--x","value":{"kind":"length","value":color,"unit":"px"}})],
            json!(null),
        )
    };
    let rules = vec![
        custom(
            "r1",
            json!({"compounds":[{"pseudoClasses":[{"name":"root","element":false}]}]}),
            Some("theme"),
            1,
            12.0,
        ),
        custom("r2", json!({"compounds":[class(&["dark"])]}), None, 2, 12.0),
        custom("r3", json!({"compounds":[class(&["light"])]}), None, 3, 6.0),
        var_width_rule("r4", 4, "var(--x)"),
    ];
    let mut source = model(root, rules, vec![json!({"name":"theme","order":0})]);
    source.document_style = serde_json::from_value(json!({
        "root":{"style":[{
            "property":"colorScheme","value":{"kind":"keyword","value":"dark"},
            "from":{"syntax":"stylesheet","text":"color-scheme:dark","location":location()}
        }]}
    }))
    .expect("document style");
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
    assert!(
        matches!(width(&target(&expanded.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "document scheme evidence must complete the inherited custom-property environment: {:#?}",
        target(&expanded.model)
    );
}

#[test]
fn opaque_background_shorthand_still_resets_background_color() {
    let target_decl = declaration("background", "background-color");
    let target_node = element("target@0", "button", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut background_rule = width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 0.0);
    background_rule["declarations"] = json!([{
        "cssProperty":"background","important":false,
        "longhands":[{"cssProperty":"background","value":{"kind":"unresolved","text":"0 0","reason":"Cannot decompose CSS shorthand locally"}}],
        "omittedLonghandResets":[],
        "from":{"syntax":"stylesheet","text":"background:0 0","location":location()}
    }]);
    let expanded = expand(&model(root, vec![background_rule], vec![]), Some(800.0));
    let target = target(&expanded.model);
    assert!(target.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::Background
            && matches!(&declaration.value, sm::StyleValue::Unresolved { reason, .. } if reason == "Cannot decompose CSS shorthand locally")
    }));
}

#[test]
fn inherited_custom_property_resolves_var_width() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--x",
        json!({"kind":"length","value":12.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = custom_width_case(vec![custom, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );
}

#[test]
fn nested_custom_property_vars_evaluate_at_the_declaring_element() {
    let inherited_reference = rule(
        "r1",
        "test",
        json!({"compounds":[class(&["shell"])]}),
        ([0, 1, 0], None, 1, false),
        "--font-mono",
        vec![
            json!({"cssProperty":"--font-mono","value":{"kind":"unresolved","text":"var(--font-geist-mono)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let descendant_only = custom_rule(
        "r2",
        "card",
        2,
        false,
        None,
        "--font-geist-mono",
        json!({"kind":"keyword","value":"Geist Mono"}),
    );
    let width_rule = var_width_rule("r3", 3, "var(--font-mono, 9px)");
    let target_decl = declaration("width", "width");
    let mut target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    target_node["classEvidence"] = json!({
        "closed":true,
        "classes":[{"name":"card","presence":"present","sources":[]}],
    });
    let mut root_node = element("root@0", "section", "shell", vec![target_node], vec![]);
    root_node["classEvidence"] = json!({
        "closed":true,
        "classes":[{"name":"shell","presence":"present","sources":[]}],
    });
    let mut source = model(
        root_node,
        vec![inherited_reference, descendant_only, width_rule],
        vec![],
    );
    let mut body_node = element("body@0", "body", "", vec![], vec![]);
    body_node["classEvidence"] = json!({"closed":true,"classes":[]});
    let mut html_node = element("html@0", "html", "", vec![body_node], vec![]);
    html_node["classEvidence"] = json!({"closed":true,"classes":[]});
    let document: sm::Component = serde_json::from_value(json!({
        "id":"document","name":"document","location":location(),
        "root":html_node,
    }))
    .expect("document component");
    source.components.push(document);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 9.0),
        "descendant-only variables must not resolve a custom property declared on an ancestor: {target:#?}"
    );
}

#[test]
fn important_custom_property_layer_order_is_reversed() {
    let important = custom_rule(
        "r1",
        "card",
        1,
        true,
        Some("base"),
        "--x",
        json!({"kind":"length","value":6.0,"unit":"px"}),
    );
    let normal = custom_rule(
        "r2",
        "card",
        2,
        false,
        Some("utilities"),
        "--x",
        json!({"kind":"length","value":12.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r3", 3, "var(--x)");
    let (_, target) = custom_width_case(vec![important, normal, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 6.0),
        "{target:#?}"
    );
}

#[test]
fn substituted_backdrop_filter_blur_uses_its_length_operand() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--blur",
        json!({"kind":"length","value":16.0,"unit":"px"}),
    );
    let filter = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "backdrop-filter",
        vec![
            json!({"cssProperty":"backdrop-filter","value":{"kind":"unresolved","text":"blur(var(--blur))","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let target_decl = declaration("backdropBlur", "backdrop-filter");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![custom, filter], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let blur = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::BackdropBlur)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(blur, Some(sm::StyleValue::Length { value, unit: sm::LengthUnit::Px }) if *value == 16.0),
        "{target:#?}"
    );
}

#[test]
fn trailing_important_is_not_part_of_a_substituted_declaration_value() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--x",
        json!({"kind":"length","value":12.0,"unit":"px"}),
    );
    let mut width_rule = var_width_rule("r2", 2, "var(--x) !important");
    width_rule["important"] = json!(true);
    width_rule["declarations"][0]["important"] = json!(true);
    let (_, target) = custom_width_case(vec![custom, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );
}

#[test]
fn empty_custom_property_substitution_invalidates_height_to_auto() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--empty",
        json!({"kind":"unresolved","text":"/**/","reason":"Cannot determine style value locally from built CSS"}),
    );
    let height_rule = rule(
        "r2",
        "test",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, 2, false),
        "height",
        vec![
            json!({"cssProperty":"height","value":{"kind":"unresolved","text":"var(--empty)","reason":"CSS custom property depends on the element cascade environment"}}),
        ],
        json!(null),
    );
    let target_decl = declaration("height", "height");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![custom, height_rule], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    let height = target
        .style
        .iter()
        .find(|declaration| declaration.property == sm::StyleProperty::Height)
        .map(|declaration| &declaration.value);
    assert!(
        matches!(height, Some(sm::StyleValue::Keyword { value }) if value == "auto"),
        "{target:#?}"
    );
}

#[test]
fn var_fallback_chains_and_cycles_are_resolved() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--x",
        json!({"kind":"length","value":12.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--missing, var(--x, 8px))");
    let (_, target) = custom_width_case(vec![custom.clone(), width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );

    let width_rule = var_width_rule("r2", 2, "var(--missing, var(--missing-too, 8px))");
    let (_, target) = custom_width_case(vec![custom, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 8.0),
        "{target:#?}"
    );

    let a = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--a",
        json!({"kind":"unresolved","text":"var(--b)","reason":"CSS custom property depends on the element cascade environment"}),
    );
    let b = custom_rule(
        "r2",
        "shell",
        2,
        false,
        None,
        "--b",
        json!({"kind":"unresolved","text":"var(--a)","reason":"CSS custom property depends on the element cascade environment"}),
    );
    let width_rule = var_width_rule("r3", 3, "var(--a, 9px)");
    let (_, target) = custom_width_case(vec![a, b, width_rule]);
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 9.0),
        "{target:#?}"
    );
}

#[test]
fn unproven_shorthand_custom_property_keeps_every_longhand_unresolved() {
    let uncertain = uncertain_universal_custom_rule(
        "r1",
        1,
        "--line",
        json!({"kind":"color","value":"#112233"}),
    );
    let border = pending_border_rule("r2", 2, "1px solid var(--line)");
    let (_, target) = border_case(vec![uncertain, border]);
    for property in [
        sm::StyleProperty::BorderTopWidth,
        sm::StyleProperty::BorderTopStyle,
        sm::StyleProperty::BorderTopColor,
    ] {
        assert!(
            matches!(border_value(&target, property), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS custom property substitution is required before shorthand decomposition"),
            "{property:?}: {target:#?}"
        );
    }
}

#[test]
fn registered_custom_property_initial_does_not_inherit() {
    let root_value = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--x",
        json!({"kind":"length","value":12.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = custom_width_case_with_registrations(
        vec![root_value, width_rule],
        vec![registered_property("--x", "*", false, Some("6px"))],
    );
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 6.0),
        "{target:#?}"
    );

    let root_value = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--x",
        json!({"kind":"length","value":12.0,"unit":"px"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = custom_width_case_with_registrations(
        vec![root_value, width_rule],
        vec![registered_property("--x", "*", true, Some("6px"))],
    );
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 12.0),
        "{target:#?}"
    );
}

#[test]
fn uncertain_reset_equal_to_registration_initial_collapses() {
    let reset = uncertain_universal_custom_rule(
        "r1",
        1,
        "--x",
        json!({"kind":"keyword","value":"initial"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = custom_width_case_with_registrations(
        vec![reset, width_rule],
        vec![registered_property("--x", "*", false, Some("6px"))],
    );
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 6.0),
        "{target:#?}"
    );
}

#[test]
fn uncertain_universal_reset_without_initial_uses_the_fallback() {
    let reset = uncertain_universal_custom_rule(
        "r1",
        1,
        "--x",
        json!({"kind":"keyword","value":"initial"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x, 8px)");
    let (_, target) = custom_width_case_with_registrations(
        vec![reset, width_rule],
        vec![registered_property("--x", "*", false, None)],
    );
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Length { value, .. }) if *value == 8.0),
        "{target:#?}"
    );
}

#[test]
fn invalid_at_computed_value_time_removes_the_declaration() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--x",
        json!({"kind":"color","value":"#ff0000ff"}),
    );
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (expanded, target) = custom_width_case(vec![custom, width_rule]);
    assert!(width(&target).is_none(), "{target:#?}");
    assert_eq!(expanded.report.built_css_cascade.decided_absent, 1);
}

#[test]
fn uncertain_important_custom_property_keeps_the_inline_override_unknown() {
    let mut important_custom = custom_rule(
        "r1",
        "card",
        1,
        true,
        None,
        "--x",
        json!({"kind":"length","value":6.0,"unit":"px"}),
    );
    important_custom["matchLimits"] = json!(["@supports"]);
    let width_rule = var_width_rule("r2", 2, "var(--x)");
    let (_, target) = inline_custom_width_case(vec![important_custom, width_rule], "12px");
    assert!(
        matches!(width(&target), Some(sm::StyleValue::Unresolved { .. })),
        "{target:#?}"
    );
}
