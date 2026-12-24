//! Math functions that compute to typed values.

use crate::support::cases::expand;
use crate::support::model::{close_static_document, declaration, element, model};
use crate::support::rules::parsed_class_css_rule;
use crate::support::values::{assert_length_px, style_value, target};
use dui_core::source_model as sm;

fn math_eval_case(css_property: &str, model_property: &str, raw: &str) -> sm::Element {
    let target_decl = declaration(model_property, css_property);
    let target_node = element("target@0", "div", "card", vec![], vec![target_decl]);
    let root = element("root@0", "section", "shell", vec![target_node], vec![]);
    let mut source = model(
        root,
        vec![parsed_class_css_rule("r1", 1, "card", css_property, raw)],
        vec![],
    );
    // Real extractions close the document shell: html/body carry proven class
    // lists, so a class rule is disproved on them and the inherited font stays
    // proven. Mirror that or the synthetic shell keeps every font unproven.
    close_static_document(&mut source);
    target(&expand(&source, Some(390.0)).model)
}

#[test]
fn length_math_computes_to_absolute_px_across_length_properties() {
    // CSS Values and Units 4 §10.11: a calculation computes as far as possible at
    // computed-value time. At the 390px viewport with the proven 16px root font,
    // 1.375rem is 22px and 1.5vw is 5.85px, so the sum is 27.85px wherever the
    // calculation appears — font-size is not a special case.
    for (css_property, model_property, property) in [
        ("font-size", "fontSize", sm::StyleProperty::FontSize),
        ("width", "width", sm::StyleProperty::Width),
        ("min-height", "minHeight", sm::StyleProperty::MinHeight),
    ] {
        let target = math_eval_case(css_property, model_property, "calc(1.375rem + 1.5vw)");
        assert_length_px(&target, property, 27.85);
        let target = math_eval_case(css_property, model_property, "min(1rem, 3.8vw)");
        assert_length_px(&target, property, 14.82);
    }
}

#[test]
fn width_math_with_containing_block_percentage_stays_a_length_expression() {
    // A width percentage resolves against the containing block, which is layout
    // information. The rem term still computes to absolute px; only the
    // percentage stays symbolic per CSS Values and Units 4 §10.11.
    let target = math_eval_case("width", "width", "calc(100% - 2rem)");
    let value = style_value(&target, sm::StyleProperty::Width);
    let Some(sm::StyleValue::LengthExpression { expression }) = value else {
        panic!("calc(100% - 2rem) must stay a length expression: {target:#?}");
    };
    let sm::LengthExpressionNode::Sum { terms } = expression else {
        panic!("the calculation must keep its sum shape: {expression:?}");
    };
    assert!(
        terms.iter().any(|term| matches!(
            term,
            sm::LengthExpressionNode::Dimension {
                value,
                unit: sm::LengthUnit::Percent,
            } if (*value - 100.0).abs() < 0.000001
        )),
        "the percentage term must stay symbolic: {terms:?}"
    );
    assert!(
        terms.iter().any(|term| matches!(
            term,
            sm::LengthExpressionNode::Dimension {
                value,
                unit: sm::LengthUnit::Px,
            } if (*value + 32.0).abs() < 0.000001
        )),
        "the rem term must compute to -32px at the proven 16px root font: {terms:?}"
    );
}

#[test]
fn integer_math_on_z_index_computes_and_rounds() {
    // CSS Values and Units 4 §10.9: a calculation resolving to <number> is valid
    // where <integer> is expected; the result rounds to the nearest integer at
    // the end of the conversion.
    let target = math_eval_case("z-index", "zIndex", "calc(10 + 5)");
    let value = style_value(&target, sm::StyleProperty::ZIndex);
    assert!(
        matches!(value, Some(sm::StyleValue::Number { value }) if (*value - 15.0).abs() < 0.000001),
        "calc(10 + 5) must compute to 15: {target:#?}"
    );
    let target = math_eval_case("z-index", "zIndex", "calc(10 + 1.4)");
    let value = style_value(&target, sm::StyleProperty::ZIndex);
    assert!(
        matches!(value, Some(sm::StyleValue::Number { value }) if (*value - 11.0).abs() < 0.000001),
        "calc(10 + 1.4) must round to 11: {target:#?}"
    );
}

#[test]
fn length_math_on_z_index_reports_a_number_type_error() {
    let target = math_eval_case("z-index", "zIndex", "calc(10px + 5px)");
    let value = style_value(&target, sm::StyleProperty::ZIndex);
    assert!(
        !matches!(value, Some(sm::StyleValue::Number { .. })),
        "length math is invalid on z-index: {target:#?}"
    );
    if let Some(sm::StyleValue::Unresolved { reason, .. }) = value {
        assert!(
            !reason.contains("expected a length"),
            "the reason must not claim a length was expected on an <integer> property: {reason}"
        );
    }
}

/// CSS Values and Units 4 §10.7.2 and §10.12: infinity takes part in the calculation, and
/// only the result of the whole calculation is limited.
#[test]
fn infinite_calculations_end_in_lengths() {
    use sm::calculation::LENGTH_LIMIT;
    for (raw, wanted) in [
        ("calc(infinity * 1rem)", LENGTH_LIMIT),
        ("calc(infinity * 1px)", LENGTH_LIMIT),
        ("min(infinity * 1rem, 2rem + 10vw)", 71.0),
        ("max(NaN * 1rem, 2rem)", 0.0),
    ] {
        let target = math_eval_case("width", "width", raw);
        assert_length_px(&target, sm::StyleProperty::Width, wanted);
    }
    let target = math_eval_case("width", "width", "min(infinity * 1rem, 50%)");
    let value = style_value(&target, sm::StyleProperty::Width).expect("a width");
    let sm::StyleValue::LengthExpression { expression } = value else {
        panic!("{value:?} counts from the containing block");
    };
    assert!(expression.contains_percentage());
}
