//! Box reflections.

use crate::support::values::panel_value;
use dui_core::source_model as sm;

#[test]
fn box_reflect_reaches_the_reflection() {
    let value = panel_value(
        ".panel { -webkit-box-reflect: below 4px linear-gradient(transparent, #000) }",
        sm::StyleProperty::Reflection,
    );
    let Some(sm::StyleValue::Reflection {
        direction,
        offset,
        mask: Some(mask),
    }) = value
    else {
        panic!("reflection: {value:#?}");
    };
    assert_eq!(direction, sm::ReflectionDirection::Below);
    assert_eq!(
        offset,
        sm::Length {
            value: 4.0,
            unit: sm::LengthUnit::Px
        }
    );
    assert!(matches!(
        *mask,
        sm::StyleValue::NineSlice { fill: true, .. }
    ));
}

#[test]
fn an_invalid_box_reflect_leaves_the_earlier_declaration() {
    let below = |css: &str| {
        matches!(
            panel_value(css, sm::StyleProperty::Reflection),
            Some(sm::StyleValue::Reflection {
                direction: sm::ReflectionDirection::Left,
                ..
            })
        )
    };
    for invalid in [
        "none",
        "below 10",
        "below none",
        "below linear-gradient(red, blue)",
    ] {
        assert!(
            below(&format!(
                ".panel {{ -webkit-box-reflect: left 7px }} .panel {{ -webkit-box-reflect: {invalid} }}"
            )),
            "{invalid}"
        );
    }
    assert!(!below(
        ".panel { -webkit-box-reflect: left 7px } .panel { -webkit-box-reflect: right 3px }"
    ));
}

#[test]
fn a_substituted_box_reflect_without_its_shape_computes_to_none() {
    assert_eq!(
        panel_value(
            ":root { --r: below 10 } .panel { -webkit-box-reflect: var(--r) }",
            sm::StyleProperty::Reflection
        ),
        Some(sm::StyleValue::Keyword {
            value: "none".into()
        })
    );
    assert!(matches!(
        panel_value(
            ":root { --r: right 3px } .panel { -webkit-box-reflect: var(--r) }",
            sm::StyleProperty::Reflection
        ),
        Some(sm::StyleValue::Reflection {
            direction: sm::ReflectionDirection::Right,
            ..
        })
    ));
}
