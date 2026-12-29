//! Unit tests of the value parsers.

use super::color::{color, light_dark};
use super::flex::{flex_flow, flex_wrap};
use super::length::{export_value, length, needs_refinement};
use super::size::invalid_svg_size_attribute;
use super::spacing::gap_shorthand;
use super::transform::{
    svg_transform_attribute_value, transform_origin, transform_value, translate_value,
};
use super::unit::numeric_length;
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

#[test]
fn light_dark_keeps_both_colors() {
    // CSS Color 5 §light-dark: two colors, the second for the dark color scheme.
    assert_eq!(
        light_dark("light-dark(rgb(118,118,118), #858585)"),
        Some(("#767676".to_owned(), "#858585".to_owned()))
    );
    assert_eq!(
        light_dark("LIGHT-DARK( Canvas , currentColor )"),
        Some(("canvas".to_owned(), "currentcolor".to_owned()))
    );
    for text in [
        "light-dark(red)",
        "light-dark(red, blue, red)",
        "light-dark(x, red)",
    ] {
        assert_eq!(light_dark(text), None, "{text}");
    }
}

#[test]
fn flex_wrap_keeps_direction_and_balance_apart() {
    for (raw, expected) in [
        ("wrap balance", Some("balance")),
        ("BALANCE", Some("balance")),
        ("balance wrap-reverse", Some("balance-reverse")),
        ("wrap-reverse", Some("wrap-reverse")),
        ("nowrap balance", None),
        ("balance balance", None),
    ] {
        let words = raw.to_ascii_lowercase();
        let words: Vec<_> = words.split(' ').collect();
        assert_eq!(flex_wrap(&words), expected, "{raw}");
    }
    assert_eq!(
        flex_flow("wrap-reverse column balance"),
        Some((Some("column"), Some("wrap-reverse balance")))
    );
    assert_eq!(flex_flow("row row"), None);
    assert_eq!(flex_flow(""), None);
}

#[test]
fn length_prefix_check_is_safe_on_multibyte_text() {
    // A value whose sixth byte falls inside a multi-byte code point must not
    // panic; it is simply not a length.
    for raw in ["12\u{fe0e}\u{fe0e}", "ab\u{1f642}x", "\u{e9}\u{e9}\u{e9}"] {
        assert!(length(raw).is_none(), "{raw:?}");
    }
}

#[test]
fn unequal_gap_decomposes_to_axis_longhands_without_scalar_gap() {
    let parts = gap_shorthand("gap", "4px 6px").expect("gap shorthand");
    assert_eq!(
        parts,
        vec![
            (
                P::RowGap,
                V::Length {
                    value: 4.0,
                    unit: m::LengthUnit::Px
                }
            ),
            (
                P::ColumnGap,
                V::Length {
                    value: 6.0,
                    unit: m::LengthUnit::Px
                }
            ),
        ]
    );
}

#[test]
fn named_colors_match_their_srgb_coordinates_and_remain_context_free() {
    for (name, hex) in [
        ("WhItE", "#ffffff"),
        ("  black ", "#000000"),
        ("Green", "#008000"),
        ("lime", "#00ff00"),
        ("aqua", "#00ffff"),
        ("cyan", "#00ffff"),
        ("RebeccaPurple", "#663399"),
        ("LightSlateGray", "#778899"),
        ("lightslategrey", "#778899"),
        ("yellowgreen", "#9acd32"),
        ("transparent", "#00000000"),
    ] {
        assert_eq!(
            color(name),
            Some(V::Color {
                value: hex.into(),
                css: None
            }),
            "{name}"
        );
    }
    for invalid in [
        "currentColor",
        "CanvasText",
        "inherit",
        "var(--ink)",
        "white smoke",
        "red()",
        "blueish",
        "Ｗhite",
    ] {
        assert!(color(invalid).is_none(), "{invalid}");
    }
    assert_eq!(
        color("color-mix(in srgb, RED 50%, DodgerBlue)"),
        color("color-mix(in srgb, #ff0000 50%, #1e90ff)")
    );
}

#[test]
fn cie_lab_and_lch_convert_to_the_srgb_a_compiler_emits_as_fallback() {
    // CSS compilers emit an sRGB fallback before an `@supports (color: lab(...))`
    // override. Each pair below is such a fallback and its Lab form; converting the
    // Lab form through CSS Color 4 must reproduce the fallback hex exactly.
    for (lab, hex) in [
        ("lab(90.952% 0 -.0000119209)", "#e5e5e5"),
        ("lab(35.7244% 0 -.00000596046)", "#545454"),
        ("lab(88.3966% -1.20768 -3.51993)", "#d9dfe4"),
        ("lab(27.8806% .774384 -11.0783)", "#3c4253"),
        ("lab(100% 0 0/.1)", "#ffffff1a"),
        ("lab(0% 0 0)", "#000000"),
        ("LAB(100 0 0)", "#ffffff"),
    ] {
        assert_eq!(
            color(lab),
            Some(V::Color {
                value: hex.into(),
                css: None
            }),
            "{lab}"
        );
    }
    // LCH is the polar form of the same space: hue does not matter at zero chroma,
    // and 100% chroma is 150.
    assert_eq!(color("lch(90.952% 0 270deg)"), color("lab(90.952% 0 0)"));
    assert_eq!(
        color("lch(50% 100% 0)"),
        color("lab(50% 150 0)"),
        "percentage chroma"
    );
    assert_eq!(
        color("lch(50% 40 90deg)").map(|v| format!("{v:?}")),
        color("lab(50% 0 40)").map(|v| format!("{v:?}"))
    );
    // Lightness clamps at parsed-value time; malformed input is not a color.
    assert_eq!(color("lab(120% 0 0)"), color("lab(100% 0 0)"));
    assert_eq!(color("lab(50% 0)"), None);
    assert_eq!(color("lab(50% 0 0 0)"), None);
    assert_eq!(color("lch(50% 10 nonsense)"), None);
}

#[test]
fn color_mix_uses_premultiplied_alpha_against_transparent() {
    let value = color("color-mix(in srgb, #d4d4d4 70%, transparent)").expect("color mix");
    let V::Color { value, .. } = value else {
        panic!("expected color")
    };
    assert!(value.starts_with("#d4d4d4"), "{value}");
    assert!(value.len() == 9, "{value}");
    assert!(
        !value.ends_with("94"),
        "channels must not be darkened: {value}"
    );
}

#[test]
fn oklab_color_mix_with_transparent_keeps_interpolation_space_and_scales_alpha() {
    let value = color("color-mix(in oklab, #ffffff 6%, transparent)").expect("color mix");
    let V::Color { value, css } = value else {
        panic!("expected color")
    };
    assert_eq!(value, "#ffffff0f");
    let css = css.expect("oklab color-mix keeps its interpolation space");
    assert!(css.starts_with("oklab("), "{css}");
    assert!(css.ends_with(" / 0.06)"), "{css}");
}

#[test]
fn oklab_color_mix_preserves_exact_oklch_input_components() {
    let value = color("color-mix(in oklab, oklch(96.8% .007 247.896) 25%, transparent)")
        .expect("color mix");
    assert_eq!(
        value,
        V::Color {
            value: "#f1f5f940".into(),
            css: Some("oklab(0.968 -0.00263402 -0.00648552 / 0.25)".into())
        }
    );
}

// Chrome 161 draws these as rgb(212, 212, 212), the same at 0.4 alpha, and rgb(128, 118, 85).
#[test]
fn a_missing_color_component_is_drawn_as_zero() {
    let hex = |raw: &str| match color(raw) {
        Some(V::Color { value, .. }) => Some(value),
        _ => None,
    };
    assert_eq!(hex("oklch(87% 0 none)").as_deref(), Some("#d4d4d4"));
    assert_eq!(
        hex("color-mix(in oklab, oklch(87% 0 none) 40%, transparent)").as_deref(),
        Some("#d4d4d466")
    );
    assert_eq!(hex("lab(50 none 20)").as_deref(), Some("#807655"));
    // The other color gives the missing component here, which is not modeled.
    assert_eq!(hex("color-mix(in oklab, oklab(50% none 0.1), red)"), None);
    assert_eq!(hex("color-mix(in oklch, oklch(87% 0 none), red)"), None);
}

fn origin_pair(raw: &str) -> (V, V) {
    transform_origin(raw).expect("transform-origin must parse")
}

fn length_value(value: &V) -> (f64, m::LengthUnit) {
    let V::Length { value, unit } = value else {
        panic!("expected length: {value:?}")
    };
    (*value, *unit)
}

#[test]
fn transform_origin_parses_keyword_percentage_and_length_forms() {
    let (x, y) = origin_pair("left");
    assert_eq!(length_value(&x), (0.0, m::LengthUnit::Percent));
    assert_eq!(length_value(&y), (50.0, m::LengthUnit::Percent));

    let (x, y) = origin_pair("top");
    assert_eq!(length_value(&x), (50.0, m::LengthUnit::Percent));
    assert_eq!(length_value(&y), (0.0, m::LengthUnit::Percent));

    let (x, y) = origin_pair("10px top");
    assert_eq!(length_value(&x), (10.0, m::LengthUnit::Px));
    assert_eq!(length_value(&y), (0.0, m::LengthUnit::Percent));

    let (x, y) = origin_pair("right 20%");
    assert_eq!(length_value(&x), (100.0, m::LengthUnit::Percent));
    assert_eq!(length_value(&y), (20.0, m::LengthUnit::Percent));

    let (x, y) = origin_pair("center right");
    assert_eq!(length_value(&x), (100.0, m::LengthUnit::Percent));
    assert_eq!(length_value(&y), (50.0, m::LengthUnit::Percent));

    let (x, y) = origin_pair("initial");
    assert_eq!(length_value(&x), (50.0, m::LengthUnit::Percent));
    assert_eq!(length_value(&y), (50.0, m::LengthUnit::Percent));
    let (x, y) = origin_pair("unset");
    assert_eq!(length_value(&x), (50.0, m::LengthUnit::Percent));
    assert_eq!(length_value(&y), (50.0, m::LengthUnit::Percent));
    assert!(matches!(
        origin_pair("inherit"),
        (V::Keyword { .. }, V::Keyword { .. })
    ));
    assert!(transform_origin("revert").is_none());
    assert!(transform_origin("revert-layer").is_none());
}

#[test]
fn numeric_length_parses_container_query_units() {
    for (text, value, unit) in [
        ("10cqw", 10.0, m::LengthUnit::Cqw),
        ("2.5cqh", 2.5, m::LengthUnit::Cqh),
        ("7cqi", 7.0, m::LengthUnit::Cqi),
        ("3cqb", 3.0, m::LengthUnit::Cqb),
        ("1cqmin", 1.0, m::LengthUnit::Cqmin),
        ("12cqmax", 12.0, m::LengthUnit::Cqmax),
    ] {
        assert_eq!(
            numeric_length(text),
            Some(m::Length { value, unit }),
            "{text}"
        );
    }
    // `cqmin`/`cqmax` must win over a `cq` prefix parse; invalid suffixes stay rejected.
    assert!(numeric_length("10cq").is_none());
    assert!(numeric_length("10cqx").is_none());
    assert!(numeric_length("10cqww").is_none());
}

#[test]
fn container_query_lengths_export_as_plain_typed_lengths() {
    // Unlike viewport units the container query units are representable in the model
    // as-is, so they do not need the unresolved-with-refinement wrapper.
    let value = length("4cqh").expect("length");
    assert_eq!(
        value,
        V::Length {
            value: 4.0,
            unit: m::LengthUnit::Cqh
        }
    );
    assert!(!needs_refinement(&value));
    assert_eq!(export_value(value.clone(), "4cqh"), value);
}

#[test]
fn transform_origin_accepts_a_lenient_non_percent_z_component() {
    let (x, y) = origin_pair("left 20% 5px");
    assert_eq!(length_value(&x), (0.0, m::LengthUnit::Percent));
    assert_eq!(length_value(&y), (20.0, m::LengthUnit::Percent));
    assert!(transform_origin("left top 5%").is_none());
    assert!(transform_origin("left right").is_none());
    assert!(transform_origin("top bottom").is_none());
    assert!(transform_origin("10px left").is_none());
    assert!(transform_origin("bottom 10px").is_none());
    assert!(transform_origin("left 10px").is_some());
    assert!(transform_origin("10px bottom").is_some());
    assert!(transform_origin("bottom left").is_some());
}

#[test]
fn transform_origin_keeps_math_functions_as_single_components() {
    let (x, y) = origin_pair("clamp(1px, 2px, 3px) bottom");
    assert!(matches!(x, V::Clamp { .. }));
    assert_eq!(length_value(&y), (100.0, m::LengthUnit::Percent));
    let (x, _) = origin_pair("calc(10px + 2px) bottom");
    assert_eq!(length_value(&x), (12.0, m::LengthUnit::Px));
    let (x, _) = origin_pair("calc(100% - 10px) bottom");
    assert!(matches!(x, V::LengthExpression { .. }));
}

#[test]
fn planar_translations_keep_an_operation_and_preserve_composition() {
    let identity = transform_value("translate(0,0)", numeric_length);
    assert!(identity.is_some());
    for text in ["translateZ(0)", "translateZ(0px)", "translate3d(0,0,0rem)"] {
        assert_eq!(transform_value(text, numeric_length), identity);
    }
    assert_eq!(
        transform_value("scale(2) translate3d(50%, -1rem, 0)", numeric_length),
        transform_value("scale(2) translate(50%, -1rem)", numeric_length)
    );
    assert_eq!(
        translate_value("50% -1rem 0px", numeric_length),
        translate_value("50% -1rem", numeric_length)
    );
    for text in [
        "translateZ(0%)",
        "translate3d(1px 0 0)",
        "translateZ(var(--z))",
    ] {
        assert!(transform_value(text, numeric_length).is_none(), "{text}");
    }
    let Some(V::Transforms { operations }) =
        transform_value("translate3d(1px,0,1px)", numeric_length)
    else {
        panic!("a depth translation parses");
    };
    assert!(matches!(
        operations.as_slice(),
        [m::TransformOperation::Translate(t)] if t.translate.z.as_ref().is_some_and(|z| z.value == 1.0)
    ));
    assert!(translate_value("0 0 1px", numeric_length).is_some());
    assert!(svg_transform_attribute_value("translate3d(1,2,0)").is_none());
    assert!(svg_transform_attribute_value("translateZ(0)").is_none());
}

#[test]
fn a_word_or_a_negative_number_is_no_svg_size() {
    for text in [
        "NaN",
        " NaN ",
        "NaNpx",
        "NaN%",
        "undefined",
        "Infinity",
        "none",
        "-1",
    ] {
        assert!(invalid_svg_size_attribute(text), "{text}");
    }
    for text in [
        "300",
        "0",
        "-0",
        "50%",
        "2em",
        "AUTO",
        "min-content",
        "inherit",
        "calc(1px + 2%)",
        "-webkit-fill-available",
        "anchor-size(width)",
        "",
    ] {
        assert!(!invalid_svg_size_attribute(text), "{text}");
    }
}

#[test]
fn transform_parses_bounded_translate_scale_and_rotate() {
    let Some(V::Transforms { operations }) =
        transform_value("translate(-50%, 1rem)", numeric_length)
    else {
        panic!("translate transform");
    };
    assert_eq!(operations.len(), 1);
    let Some(V::Transforms { operations }) =
        transform_value("scale(2) rotate(15deg)", numeric_length)
    else {
        panic!("scale rotate transform");
    };
    assert_eq!(operations.len(), 2);
    assert!(transform_value("matrix(1, 0, 0, 1, 0, 0)", numeric_length).is_some());
    assert!(transform_value("none", numeric_length).is_none());
}

#[test]
fn font_family_list_uses_browser_canonical_multiword_quoting() {
    assert_eq!(
        super::font_family::font_family_list(
            "-apple-system, BlinkMacSystemFont, Segoe UI, Roboto, Helvetica Neue, Arial, sans-serif"
        ),
        Some(
            "-apple-system, \"system-ui\", \"Segoe UI\", Roboto, \"Helvetica Neue\", Arial, sans-serif"
                .into()
        )
    );
    assert_eq!(
        super::font_family::font_family_list("\"Already Quoted\", monospace"),
        Some("\"Already Quoted\", monospace".into())
    );
}

#[test]
fn literal_points_retain_their_absolute_unit() {
    assert_eq!(
        numeric_length("15pt"),
        Some(m::Length {
            value: 15.0,
            unit: m::LengthUnit::Pt
        })
    );
    assert_eq!(numeric_length("15ptx"), None);
    assert_eq!(numeric_length("NaNpt"), None);
}

#[test]
fn css_absolute_dimensions_share_the_reference_inch() {
    for raw in [
        "1in",
        "2.54cM",
        "25.4mm",
        "101.6Q",
        "101.6q",
        "6PC",
        "96px",
        "+.96E+2PX",
    ] {
        assert_eq!(numeric_length(raw), numeric_length("96px"), "{raw}");
    }
    for raw in ["-0", "+.0", "0e3", "-0.0in"] {
        assert_eq!(numeric_length(raw), numeric_length("0px"), "{raw}");
    }
    for raw in ["0.1in", "-0.1in", "1e-1IN"] {
        let amount = numeric_length(raw).expect("finite decimal");
        assert!((amount.value.abs() - 9.6).abs() < 1e-12);
        assert_eq!(amount.value.is_sign_negative(), raw.starts_with('-'));
    }
    for raw in ["1.0Rem", "1.0rEM", "1REM"] {
        assert_eq!(numeric_length(raw), numeric_length("1rem"));
    }
    for raw in [
        "1 in", "3.cm", "1..5pc", "Q", "in", "1i", "1e+in", "1e310mm", "1e308in", "1dp", "1sp",
        "1ptx", "1px%", "-2", "2cqminx",
    ] {
        assert_eq!(numeric_length(raw), None, "{raw}");
    }
}

#[test]
fn fixed_units_in_calculations_and_percentage_expressions() {
    let px = |s| crate::evaluation::calc_length(s, &std::collections::BTreeMap::new());
    for raw in [
        "calc(.25in + 1.5pc)",
        "calc(18pt + .25in)",
        "min(.5in, 4pc)",
        "max(1pc, 12.7mm)",
        "calc(2.5e-1in * 2)",
        "clamp(3pc, 6.35mm, 101.6Q)",
    ] {
        let result = px(raw).expect("computed length");
        let factor = if result.unit == m::LengthUnit::Pt {
            96.0 / 72.0
        } else {
            assert_eq!(result.unit, m::LengthUnit::Px);
            1.0
        };
        assert!((result.value * factor - 48.).abs() < 1e-10, "{raw}");
    }
    assert_eq!(
        crate::math::length_expression("calc(50% - 25.4Q)").expect("absolute offset"),
        crate::math::length_expression("calc(50% - 24px)").expect("pixel offset")
    );
    assert!(crate::math::length_expression("calc(50% - 25.4Qx)").is_err());
}
