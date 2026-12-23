//! Media queries, colour schemes and viewport lengths.

use crate::support::cases::expand;
use crate::support::model::{class, declaration, direct_declaration, element, model};
use crate::support::rules::width_rule;
use crate::support::values::{target, width};
use dui_core::source_model as sm;
use serde_json::json;

#[test]
fn match_limits_make_otherwise_matching_rules_uncertain() {
    let ast = json!({"compounds":[class(&["card"])]});
    let mut candidate = width_rule("r1", ast, 1, 42.0);
    candidate["matchLimits"] = json!([":has()"]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(root, vec![candidate], vec![]);
    let expanded = expand(&source, Some(800.0));
    let target = target(&expanded.model);
    assert!(matches!(
        width(&target),
        Some(sm::StyleValue::Unresolved { .. })
    ));
    assert_eq!(expanded.report.built_css_cascade.still_unresolved, 1);
}

#[test]
fn media_width_negation_and_colour_scheme_are_evaluated() {
    let mut media_rule = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 20.0);
    media_rule["specificity"] = json!([0, 2, 0]);
    media_rule["when"] = json!([{"query":"not all and (width>=40rem)","unsupported":["media-logic:not all and (width>=40rem)"]}]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(
        root,
        vec![
            width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0),
            media_rule,
        ],
        vec![],
    );
    let narrow = expand(&source, Some(390.0));
    assert!(
        matches!(width(&target(&narrow.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 20.0)
    );
    let wide = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&wide.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0)
    );
}

#[test]
fn legacy_min_width_negation_is_width_evidence() {
    let mut media_rule = width_rule("r2", json!({"compounds":[class(&["card"])]}), 2, 20.0);
    media_rule["specificity"] = json!([0, 2, 0]);
    media_rule["when"] = json!([{"query":"not (min-width: 40rem)","unsupported":["media-logic:not (min-width: 40rem)"]}]);
    let target_decl = declaration("width", "width");
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let source = model(
        root,
        vec![
            width_rule("r1", json!({"compounds":[class(&["card"])]}), 1, 10.0),
            media_rule,
        ],
        vec![],
    );
    let narrow = expand(&source, Some(390.0));
    assert!(
        matches!(width(&target(&narrow.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 20.0),
        "the negated legacy minimum must apply below its width: {:#?}",
        width(&target(&narrow.model))
    );
    let wide = expand(&source, Some(800.0));
    assert!(
        matches!(width(&target(&wide.model)), Some(sm::StyleValue::Length { value, .. }) if *value == 10.0),
        "the negated legacy minimum must not apply above its width: {:#?}",
        width(&target(&wide.model))
    );
}

#[test]
fn viewport_lengths_resolve_only_with_a_viewport_and_are_deterministic() {
    let style = vec![
        direct_declaration(
            "minHeight",
            json!({"kind":"unresolved","text":"min-height:100dvh","reason":"Viewport or clamp length is only available as a typed refinement","refinement":{"kind":"length","value":100.0,"unit":"dvh"}}),
            "min-height:100dvh",
        ),
        direct_declaration(
            "height",
            json!({"kind":"unresolved","text":"height:min(60dvh,520px)","reason":"Cannot determine style value from built CSS"}),
            "height:min(60dvh,520px)",
        ),
    ];
    let make = || {
        let target_node = element("target@0", "div", "card", vec![], style.clone());
        element("root@0", "section", "shell", vec![target_node], vec![])
    };
    let source = model(
        make(),
        vec![width_rule(
            "r-unused",
            json!({"compounds":[class(&["other"])]}),
            1,
            1.0,
        )],
        vec![],
    );
    let expanded = expand(&source, Some(800.0));
    let expanded_target = target(&expanded.model);
    for (property, expected) in [
        (sm::StyleProperty::MinHeight, 844.0),
        (sm::StyleProperty::Height, 506.4),
    ] {
        let declaration = expanded_target
            .style
            .iter()
            .find(|d| d.property == property)
            .expect("declaration");
        assert!(
            matches!(&declaration.value, sm::StyleValue::Length { value, unit } if (*value - expected).abs() < 0.001 && *unit == sm::LengthUnit::Px),
            "{declaration:#?}"
        );
        assert_eq!(
            declaration.provenance,
            Some(sm::StyleDeclarationProvenance::Viewport)
        );
    }
    let repeat = expand(&source, Some(800.0));
    assert_eq!(
        serde_json::to_value(&expanded.model).expect("model json"),
        serde_json::to_value(&repeat.model).expect("model json")
    );

    let without_viewport = expand(&source, None);
    let unexpanded_target = target(&without_viewport.model);
    assert!(
        unexpanded_target
            .style
            .iter()
            .filter(|d| matches!(
                d.property,
                sm::StyleProperty::MinHeight | sm::StyleProperty::Height
            ))
            .all(|d| matches!(d.value, sm::StyleValue::Unresolved { .. })),
        "{unexpanded_target:#?}"
    );
}
