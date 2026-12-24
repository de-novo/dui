//! Shorthands and lengths whose value is substituted from custom properties.

use crate::support::cases::{border_case, custom_length_substitution_case, expand};
use crate::support::model::{class, close_static_document, declaration, element, model};
use crate::support::rules::{
    custom_rule, pending_border_rule, rule, uncertain_universal_custom_rule,
};
use crate::support::values::{border_value, style_value, target};
use dui_core::source_model as sm;
use serde_json::{Value, json};

fn pending_shorthand_rule(
    id: &str,
    order: u32,
    css_property: &str,
    text: &str,
    targets: &[&str],
) -> Value {
    let longhands = targets
        .iter()
        .map(|target| {
            json!({"cssProperty":target,"value":{"kind":"unresolved","text":text,"reason":"CSS custom property substitution is required before shorthand decomposition"}})
        })
        .collect::<Vec<_>>();
    let mut rule = rule(
        id,
        ".card",
        json!({"compounds":[class(&["card"])]}),
        ([0, 1, 0], None, order, false),
        css_property,
        longhands,
        json!(null),
    );
    rule["declarations"][0]["from"]["text"] = json!(format!("{css_property}:{text};"));
    rule
}

fn proven_root_font(source: &mut sm::SourceModel, value: f64) {
    source.document_style = Some(sm::DocumentStyle {
        root: Some(sm::DocumentElementStyle {
            style: vec![sm::StyleDeclaration {
                important: None,
                property: sm::StyleProperty::FontSize,
                value: sm::StyleValue::Length {
                    value,
                    unit: sm::LengthUnit::Px,
                },
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: sm::StyleSource {
                    syntax: sm::StyleSyntax::Stylesheet,
                    text: format!("font-size:{value}px"),
                    location: sm::Location {
                        file: "src/test.tsx".into(),
                        line: 1,
                        column: 1,
                        start: 0,
                        end: 1,
                    },
                },
            }],
        }),
        ..Default::default()
    });
}

fn calc_shorthand_case(rules: Vec<Value>) -> sm::Element {
    let target_node = element(
        "target@0",
        "div",
        "card",
        vec![],
        vec![
            declaration("rowGap", "row-gap"),
            declaration("columnGap", "column-gap"),
            declaration("paddingStart", "padding-inline-start"),
            declaration("paddingEnd", "padding-inline-end"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, rules, vec![]);
    proven_root_font(&mut source, 13.0);
    close_static_document(&mut source);
    let expanded = expand(&source, Some(800.0));
    target(&expanded.model)
}

#[test]
fn calc_var_shorthand_evaluates_lengths_before_decomposition() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--s",
        json!({"kind":"length","value":0.25,"unit":"rem"}),
    );
    let gap = pending_shorthand_rule(
        "r2",
        2,
        "gap",
        "calc(var(--s) * 2)",
        &["row-gap", "column-gap"],
    );
    let padding = pending_shorthand_rule(
        "r3",
        3,
        "padding-inline",
        "calc(var(--s) * 4)",
        &["padding-inline-start", "padding-inline-end"],
    );
    let target = calc_shorthand_case(vec![custom, gap, padding]);
    for property in [sm::StyleProperty::RowGap, sm::StyleProperty::ColumnGap] {
        assert!(
            matches!(border_value(&target, property), Some(sm::StyleValue::Length { value, unit }) if (*value - 6.5).abs() < 0.000001 && *unit == sm::LengthUnit::Px),
            "{property:?}: {target:#?}"
        );
    }
    for property in [
        sm::StyleProperty::PaddingStart,
        sm::StyleProperty::PaddingEnd,
    ] {
        assert!(
            matches!(border_value(&target, property), Some(sm::StyleValue::Length { value, unit }) if (*value - 13.0).abs() < 0.000001 && *unit == sm::LengthUnit::Px),
            "{property:?}: {target:#?}"
        );
    }
}

fn font_shorthand_case(rules: Vec<Value>) -> sm::Element {
    let target_node = element(
        "target@0",
        "strong",
        "card",
        vec![],
        vec![
            declaration("fontWeight", "font-weight"),
            declaration("fontSize", "font-size"),
            declaration("lineHeight", "line-height"),
            declaration("fontFamily", "font-family"),
        ],
    );
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(root, rules, vec![]);
    proven_root_font(&mut source, 13.0);
    let expanded = expand(&source, Some(800.0));
    target(&expanded.model)
}

#[test]
fn font_var_shorthand_preserves_size_line_height_pair() {
    let size = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--text-body",
        json!({"kind":"length","value":0.875,"unit":"rem"}),
    );
    let family = custom_rule(
        "r2",
        "shell",
        2,
        false,
        None,
        "--font-mono",
        json!({"kind":"keyword","value":"monospace"}),
    );
    let font = pending_shorthand_rule(
        "r3",
        3,
        "font",
        "600 var(--text-body)/1.4 var(--font-mono)",
        &[
            "font-style",
            "font-weight",
            "font-size",
            "line-height",
            "font-family",
        ],
    );
    let target = font_shorthand_case(vec![size, family, font]);
    assert!(
        matches!(border_value(&target, sm::StyleProperty::LineHeight), Some(sm::StyleValue::Number { value }) if (*value - 1.4).abs() < 0.000001),
        "{target:#?}"
    );
    assert!(
        matches!(border_value(&target, sm::StyleProperty::FontSize), Some(sm::StyleValue::Length { value, unit }) if (*value - 0.875).abs() < 0.000001 && *unit == sm::LengthUnit::Rem),
        "{target:#?}"
    );
}

fn assert_length_expression(target: &sm::Element, property: sm::StyleProperty) {
    let value = style_value(target, property);
    assert!(
        matches!(value, Some(sm::StyleValue::LengthExpression { .. })),
        "{property:?} must be a typed length expression: {target:#?}"
    );
}

#[test]
fn substituted_custom_property_math_becomes_typed_across_length_properties() {
    // `ch` needs layout font metrics, so the calculation cannot compute at
    // computed-value time and the typed expression is what the audit sees.
    let raw = "calc(1.5ch + .75rem + calc(1px * 2))";
    for (model_property, css_property, property) in [
        ("width", "width", sm::StyleProperty::Width),
        ("height", "height", sm::StyleProperty::Height),
        ("top", "top", sm::StyleProperty::Top),
        ("marginTop", "margin-top", sm::StyleProperty::MarginTop),
        (
            "paddingStart",
            "padding-inline-start",
            sm::StyleProperty::PaddingStart,
        ),
        ("rowGap", "row-gap", sm::StyleProperty::RowGap),
        (
            "borderTopLeftRadius",
            "border-top-left-radius",
            sm::StyleProperty::BorderTopLeftRadius,
        ),
        ("fontSize", "font-size", sm::StyleProperty::FontSize),
        ("lineHeight", "line-height", sm::StyleProperty::LineHeight),
    ] {
        let target = custom_length_substitution_case(
            model_property,
            css_property,
            "var(--h)",
            vec![("--h", raw)],
        );
        assert_length_expression(&target, property);
    }
}

#[test]
fn substituted_custom_property_math_survives_box_shorthand_decomposition() {
    let raw = "calc(1.5ch + .75rem + calc(1px * 2))";
    for (model_property, css_property, property) in [
        ("marginTop", "margin", sm::StyleProperty::MarginTop),
        ("paddingStart", "padding", sm::StyleProperty::PaddingStart),
        (
            "borderTopLeftRadius",
            "border-radius",
            sm::StyleProperty::BorderTopLeftRadius,
        ),
    ] {
        let target = custom_length_substitution_case(
            model_property,
            css_property,
            "var(--h)",
            vec![("--h", raw)],
        );
        assert_length_expression(&target, property);
    }
}

#[test]
fn nested_var_inside_substituted_calc_becomes_typed() {
    let target = custom_length_substitution_case(
        "height",
        "height",
        "calc(var(--x) + 1px)",
        vec![("--x", ".75ch")],
    );
    assert_length_expression(&target, sm::StyleProperty::Height);
}

#[test]
fn var_fallback_math_substitution_becomes_typed() {
    let target = custom_length_substitution_case(
        "height",
        "height",
        "var(--missing, calc(1ch + 2px))",
        vec![],
    );
    assert_length_expression(&target, sm::StyleProperty::Height);
}

#[test]
fn invalid_math_substitution_stays_unresolved_with_the_type_error() {
    let target = custom_length_substitution_case(
        "height",
        "height",
        "var(--bad)",
        vec![("--bad", "calc(1px + 2)")],
    );
    let value = style_value(&target, sm::StyleProperty::Height);
    let Some(sm::StyleValue::Unresolved { reason, .. }) = value else {
        panic!("invalid substitution must stay unresolved: {target:#?}");
    };
    assert!(reason.contains("type mismatch"), "{reason}");
}

#[test]
fn calc_var_shorthand_with_unproven_variable_stays_unresolved() {
    let uncertain = uncertain_universal_custom_rule(
        "r1",
        1,
        "--s",
        json!({"kind":"length","value":0.25,"unit":"rem"}),
    );
    let gap = pending_shorthand_rule(
        "r2",
        2,
        "gap",
        "calc(var(--s) * 2)",
        &["row-gap", "column-gap"],
    );
    let target = calc_shorthand_case(vec![uncertain, gap]);
    for property in [sm::StyleProperty::RowGap, sm::StyleProperty::ColumnGap] {
        assert!(
            matches!(border_value(&target, property), Some(sm::StyleValue::Unresolved { reason, .. }) if reason == "CSS custom property substitution is required before shorthand decomposition"),
            "{property:?}: {target:#?}"
        );
    }
}

#[test]
fn var_shorthand_substitutes_in_element_environment_before_decomposition() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--line",
        json!({"kind":"color","value":"#112233"}),
    );
    let border = pending_border_rule("r2", 2, "1px solid var(--line)");
    let (_, target) = border_case(vec![custom, border]);
    assert!(
        matches!(border_value(&target, sm::StyleProperty::BorderTopWidth), Some(sm::StyleValue::Length { value, unit }) if *value == 1.0 && *unit == sm::LengthUnit::Px),
        "{target:#?}"
    );
    assert!(
        matches!(border_value(&target, sm::StyleProperty::BorderTopStyle), Some(sm::StyleValue::Keyword { value }) if value == "solid"),
        "{target:#?}"
    );
    assert!(
        matches!(border_value(&target, sm::StyleProperty::BorderTopColor), Some(sm::StyleValue::Color { value, .. }) if value == "#112233"),
        "{target:#?}"
    );
}

#[test]
fn var_shorthand_applies_omitted_longhand_resets_after_substitution() {
    let custom = custom_rule(
        "r1",
        "shell",
        1,
        false,
        None,
        "--line",
        json!({"kind":"color","value":"#112233"}),
    );
    let border = pending_border_rule("r2", 2, "1px var(--line)");
    let (_, target) = border_case(vec![custom, border]);
    assert!(
        matches!(border_value(&target, sm::StyleProperty::BorderTopStyle), Some(sm::StyleValue::Keyword { value }) if value == "none"),
        "{target:#?}"
    );
    assert!(
        matches!(border_value(&target, sm::StyleProperty::BorderTopColor), Some(sm::StyleValue::Color { value, .. }) if value == "#112233"),
        "{target:#?}"
    );
}
