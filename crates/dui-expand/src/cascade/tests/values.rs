//! Values parsed after substitution: shadows, calc and font families.

use crate::cascade::calc::{CalcDimension, evaluate_calc_text};
use crate::cascade::custom_properties::unresolved_custom_text;
use crate::cascade::shadow::{parse_box_shadow_text, shadow_scalar_value};
use crate::cascade::substituted_value::normalize_font_family_list;
use dui_core::source_model as sm;

#[test]
fn font_family_list_normalizes_only_the_unquoted_legacy_system_alias() {
    assert_eq!(
        normalize_font_family_list("Pretendard, BlinkMacSystemFont, sans-serif"),
        Some("Pretendard, \"system-ui\", sans-serif".into())
    );
    assert_eq!(
        normalize_font_family_list("\"BlinkMacSystemFont\", sans-serif"),
        Some("\"BlinkMacSystemFont\", sans-serif".into())
    );
    assert_eq!(normalize_font_family_list("Broken, ), sans-serif"), None);
    assert_eq!(normalize_font_family_list("bad\"name, sans-serif"), None);
    assert_eq!(normalize_font_family_list("inherit, sans-serif"), None);
}

fn canonical(text: &str) -> Option<String> {
    match parse_box_shadow_text(text)? {
        sm::StyleValue::Keyword { value } => Some(value),
        other => panic!("box-shadow parsed to a non-keyword value: {other:?}"),
    }
}

#[test]
fn substituted_lists_use_the_built_css_hex_grammar() {
    // The same canonical form `dui-css` writes for a compiled `box-shadow` rule.
    for (text, expected) in [
        (
            "0 0 #0000, 1px 2px 3px 4px #336699",
            "0px 0px #00000000, 1px 2px 3px 4px #336699",
        ),
        ("0 18px 48px rgba(0, 0, 0, 0.45)", "0px 18px 48px #00000073"),
        (
            "0 18px 48px rgba(0, 0, 0, 0.45), 0 1px 2px rgb(1, 2, 3)",
            "0px 18px 48px #00000073, 0px 1px 2px #010203",
        ),
        (
            "inset 0px 1px 2px 0px #0f172a14",
            "inset 0px 1px 2px #0f172a14",
        ),
        ("#336699 1px 2px", "1px 2px #336699"),
        ("0 0 0 2px transparent", "0px 0px 0px 2px #00000000"),
        ("none", "none"),
        ("NONE", "none"),
    ] {
        assert_eq!(canonical(text).as_deref(), Some(expected), "{text}");
    }
}

#[test]
fn substituted_lists_outside_the_local_grammar_stay_unresolved() {
    for text in [
        // Omitted color is currentcolor, owned by another property.
        "1px 2px 3px",
        "1px 2px currentcolor",
        // Font-relative lengths depend on the element.
        "1em 2px #000",
        "1px",
        "1px 2px 3px 4px 5px #000",
        "1px 2px #000,",
        "inherit",
    ] {
        assert_eq!(canonical(text), None, "{text}");
    }
}

#[test]
fn canonical_single_layer_projects_scalar_parts() {
    let value = |property| shadow_scalar_value(property, "0 18px 48px rgba(0, 0, 0, 0.45)");
    assert_eq!(
        value(sm::StyleProperty::ShadowBlur),
        Some(Some(sm::StyleValue::Length {
            value: 48.0,
            unit: sm::LengthUnit::Px
        }))
    );
    assert_eq!(
        value(sm::StyleProperty::ShadowSpread),
        Some(Some(sm::StyleValue::Length {
            value: 0.0,
            unit: sm::LengthUnit::Px
        }))
    );
    assert_eq!(
        value(sm::StyleProperty::ShadowColor),
        Some(Some(sm::StyleValue::Color {
            value: "#00000073".into(),
            css: None
        }))
    );
    assert_eq!(
        shadow_scalar_value(sm::StyleProperty::ShadowX, "inset 1px 2px #000"),
        Some(None)
    );
}

fn length(text: &str) -> Option<(f64, sm::LengthUnit)> {
    let number = evaluate_calc_text(text, Default::default())?;
    let CalcDimension::Length(unit) = number.dimension else {
        return None;
    };
    Some((number.value, unit))
}

#[test]
fn calc_min_max_and_clamp_keep_font_relative_units() {
    assert_eq!(length("calc(2ch + 3ch)"), Some((5.0, sm::LengthUnit::Ch)));
    assert_eq!(length("min(4ex, 2ex)"), Some((2.0, sm::LengthUnit::Ex)));
    assert_eq!(length("max(2cap, 4cap)"), Some((4.0, sm::LengthUnit::Cap)));
    assert_eq!(length("calc(3ic / 2)"), Some((1.5, sm::LengthUnit::Ic)));
    assert_eq!(
        length("clamp(1lh, 2lh, 3lh)"),
        Some((2.0, sm::LengthUnit::Lh))
    );
    assert_eq!(
        length("calc(1rlh + 1rlh)"),
        Some((2.0, sm::LengthUnit::Rlh))
    );
}

#[test]
fn whitespace_only_custom_property_text_stays_schema_valid() {
    let value = unresolved_custom_text("  ");
    let sm::StyleValue::Unresolved { text, .. } = &value else {
        panic!("custom text must stay unresolved")
    };
    assert!(
        !text.trim().is_empty(),
        "empty evidence text is schema-invalid"
    );
}

#[test]
fn incommensurate_font_relative_calc_stays_unresolved() {
    assert!(evaluate_calc_text("calc(1ch + 1ex)", Default::default()).is_none());
    assert!(evaluate_calc_text("min(1ch, 1px)", Default::default()).is_none());
}

#[test]
fn container_query_calc_stays_symbolic_in_expansion() {
    // Homogeneous calculations fold within one container unit.
    assert_eq!(
        length("calc(2cqw + 3cqw)"),
        Some((5.0, sm::LengthUnit::Cqw))
    );
    assert_eq!(length("calc(6cqi / 2)"), Some((3.0, sm::LengthUnit::Cqi)));
    assert_eq!(
        length("min(10cqmax, 5cqmax)"),
        Some((5.0, sm::LengthUnit::Cqmax))
    );
    // Mixing container units with other length bases cannot evaluate without a
    // query container; the original text must survive for layout resolution.
    assert!(evaluate_calc_text("calc(10cqw + 4px)", Default::default()).is_none());
    assert!(evaluate_calc_text("min(80cqw, 150px)", Default::default()).is_none());
    assert!(evaluate_calc_text("calc(1cqw + 1cqh)", Default::default()).is_none());
}
