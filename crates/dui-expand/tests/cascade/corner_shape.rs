//! Corner radii and corner shapes.

use crate::support::cases::inline_panel;
use crate::support::model::keyframe_var_panel;
use crate::support::rules::keyframe_var_source;
use crate::support::values::style_value;
use dui_core::source_model as sm;

fn corner_shape_of(css: &str, property: sm::StyleProperty) -> Option<sm::StyleValue> {
    let panel = keyframe_var_panel(&keyframe_var_source(css));
    style_value(&panel, property).cloned()
}

#[test]
fn logical_corner_shapes_name_physical_corners_in_a_proven_writing_mode() {
    // CSS Borders 4: in horizontal-tb, left-to-right, start-start is the top left.
    assert_eq!(
        corner_shape_of(
            ".panel { corner-start-start-shape: bevel }",
            sm::StyleProperty::CornerTopLeftShape
        ),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
    assert_eq!(
        corner_shape_of(
            ".panel { corner-block-end-shape: scoop notch }",
            sm::StyleProperty::CornerBottomRightShape
        ),
        Some(sm::StyleValue::Keyword {
            value: "notch".into()
        })
    );
    // The later declaration wins whichever name it uses.
    assert_eq!(
        corner_shape_of(
            ".panel { corner-start-start-shape: bevel; corner-top-left-shape: squircle }",
            sm::StyleProperty::CornerTopLeftShape
        ),
        Some(sm::StyleValue::Number { value: 2.0 })
    );
}

#[test]
fn corner_shorthands_set_the_radius_and_the_shape_of_their_corners() {
    let length = |value| {
        let unit = sm::LengthUnit::Px;
        Some(sm::StyleValue::Length { value, unit })
    };
    let css = ".panel { border-radius: 2px; corner-top: 8px bevel }";
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::BorderTopRightRadius),
        length(8.0)
    );
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::BorderBottomRightRadius),
        length(2.0)
    );
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::CornerTopRightShape),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
    // A shorthand without a shape resets it, and a logical corner names a physical one.
    let css = ".panel { corner-shape: bevel; corner-start-start: 6px }";
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::BorderTopLeftRadius),
        length(6.0)
    );
    assert_ne!(
        corner_shape_of(css, sm::StyleProperty::CornerTopLeftShape),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
    // In a right-to-left box the start is the right edge (CSS Writing Modes 4 §6).
    let css = "main { direction: rtl } .panel { corner-start-start: 6px bevel }";
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::BorderTopRightRadius),
        length(6.0)
    );
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::CornerTopRightShape),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
    assert_eq!(
        corner_shape_of(css, sm::StyleProperty::BorderTopLeftRadius),
        None
    );
}

#[test]
fn a_corner_keeps_the_two_radii_of_its_winning_declaration() {
    let radii = |css: &str| {
        [
            sm::StyleProperty::BorderTopLeftRadius,
            sm::StyleProperty::BorderTopLeftRadiusY,
        ]
        .map(|property| corner_shape_of(css, property))
    };
    let px = |value| {
        let unit = sm::LengthUnit::Px;
        Some(sm::StyleValue::Length { value, unit })
    };
    let two = [px(30.0), px(10.0)];
    assert_eq!(
        radii(".panel { border-radius: 30px 0 / 10px 20px }"),
        two.clone()
    );
    assert_eq!(radii(".panel { border-radius: 30px / 10px }"), two.clone());
    assert_eq!(
        radii(".panel { border-top-left-radius: 30px calc(4px + 6px) }"),
        two
    );
    // A later corner with one radius has it in both directions.
    assert_eq!(
        radii(".panel { border-radius: 30px / 10px; border-top-left-radius: 5px }"),
        [px(5.0), None]
    );
    assert_eq!(
        radii(".panel { border-radius: 5px / 5px }"),
        [px(5.0), None]
    );
}

#[test]
fn a_physical_corner_shape_needs_no_writing_mode_without_logical_competitors() {
    assert_eq!(
        corner_shape_of(
            "main { direction: rtl } .panel { corner-top-left-shape: bevel }",
            sm::StyleProperty::CornerTopLeftShape
        ),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
    // The proven right-to-left mode maps the logical competitor to the top right.
    // Chrome: corner-top-left-shape superellipse(0), corner-top-right-shape superellipse(-1).
    let competing = "main { direction: rtl } .panel { corner-top-left-shape: bevel; corner-start-start-shape: scoop }";
    assert_eq!(
        corner_shape_of(competing, sm::StyleProperty::CornerTopLeftShape),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
    assert_eq!(
        corner_shape_of(competing, sm::StyleProperty::CornerTopRightShape),
        Some(sm::StyleValue::Number { value: -1.0 })
    );
}

#[test]
fn a_logical_corner_in_an_unordered_object_leaves_every_corner_open() {
    // Chrome 161: the later of the two wins, scoop or bevel.
    let logical_last = "corner-top-left-shape: bevel; corner-start-start-shape: scoop";
    let logical_first = "corner-start-start-shape: scoop; corner-top-left-shape: bevel";
    let corner = |inline, executed| {
        style_value(
            &inline_panel("", inline, executed),
            sm::StyleProperty::CornerTopLeftShape,
        )
        .cloned()
    };
    for (inline, executed) in [
        (logical_last, false),
        (logical_first, false),
        (logical_last, true),
    ] {
        let value = corner(inline, executed);
        assert!(
            matches!(&value, Some(sm::StyleValue::Unresolved { reason, .. })
                if reason.contains("writing mode")),
            "{inline} {executed}: {value:#?}"
        );
    }
    assert_eq!(
        corner(logical_first, true),
        Some(sm::StyleValue::Number { value: 0.0 })
    );
}
