//! Border, outline, inset and column shorthands.

use super::support::{keyword, source};
use crate::cascade::shorthand::expand::expand_declaration;
use crate::cascade::typed_value::typed_value;
use dui_core::source_model as m;

#[test]
fn border_shorthand_with_var_stays_opaque_until_substitution() {
    let declaration = expand_declaration(
        "border",
        "1px solid var(--glass-line)",
        false,
        source("border: 1px solid var(--glass-line);"),
    );
    assert_eq!(declaration.longhands.len(), 12);
    // Chromium 161: `border: 1px solid var(--line)` computes `border-image: none 100% 1 0
    // stretch`, also when `--line` is missing.
    assert_eq!(
        declaration
            .omitted_longhand_resets
            .iter()
            .map(|longhand| longhand.css_property.as_str())
            .collect::<Vec<_>>(),
        crate::border_image::LONGHANDS.map(|(name, _)| name)
    );
    assert_eq!(
        declaration.omitted_longhand_resets[0].value,
        m::StyleValue::Keyword {
            value: "none".into()
        }
    );
    // `border: var(--b, inherit)` inherits the border image, so nothing is known yet.
    let lone = expand_declaration(
        "border",
        "var(--b, inherit)",
        false,
        source("border: var(--b, inherit);"),
    );
    assert_eq!(lone.longhands.len(), 17);
    assert!(lone.omitted_longhand_resets.is_empty());
    assert!(declaration.longhands.iter().all(|longhand| matches!(
        &longhand.value,
        m::StyleValue::Unresolved { reason, .. }
            if reason == "CSS custom property substitution is required before shorthand decomposition"
    )));
    let omitted = expand_declaration("border", "1px", false, source("border: 1px;"));
    assert!(
        omitted
            .omitted_longhand_resets
            .iter()
            .any(|longhand| longhand.css_property == "border-top-style")
    );
    assert!(
        omitted
            .omitted_longhand_resets
            .iter()
            .any(|longhand| longhand.css_property == "border-top-color")
    );
}

#[test]
fn border_image_shorthand_writes_every_part_and_resets_the_omitted_ones() {
    let declaration = expand_declaration(
        "border-image",
        "url(frame.png) 30 fill / 4px round",
        false,
        source("border-image: url(frame.png) 30 fill / 4px round;"),
    );
    let written = |property: &str| {
        declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .map(|longhand| longhand.value.clone())
    };
    assert!(matches!(
        written("border-image-source"),
        Some(m::StyleValue::NineSlice { .. })
    ));
    assert_eq!(written("border-image-slice"), Some(keyword("30 fill")));
    assert_eq!(written("border-image-width"), Some(keyword("4px")));
    assert_eq!(written("border-image-repeat"), Some(keyword("round")));
    assert_eq!(
        declaration
            .omitted_longhand_resets
            .iter()
            .map(|longhand| (longhand.css_property.as_str(), longhand.value.clone()))
            .collect::<Vec<_>>(),
        vec![("border-image-outset", keyword("0"))]
    );
    assert!(matches!(
        typed_value("border-image-slice", "30px"),
        m::StyleValue::Unresolved { .. }
    ));
    assert_eq!(typed_value("border-image-source", "none"), keyword("none"));
}

#[test]
fn logical_border_shorthands_expand_to_logical_longhands() {
    let declaration = expand_declaration(
        "border-inline-start",
        "1px solid #ffffff",
        false,
        source("border-inline-start: 1px solid #ffffff;"),
    );
    let value = |property: &str| {
        declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .map(|longhand| longhand.value.clone())
    };
    assert_eq!(
        value("border-inline-start-width"),
        Some(m::StyleValue::Length {
            value: 1.0,
            unit: m::LengthUnit::Px,
        })
    );
    assert_eq!(
        value("border-inline-start-style"),
        Some(m::StyleValue::Keyword {
            value: "solid".into()
        })
    );
    assert!(matches!(
        value("border-inline-start-color"),
        Some(m::StyleValue::Color { value, .. }) if value == "#ffffff"
    ));
    assert!(declaration.omitted_longhand_resets.is_empty());

    let zero = expand_declaration(
        "border-inline-end",
        "0",
        false,
        source("border-inline-end: 0;"),
    );
    assert!(zero.longhands.iter().any(|longhand| {
        longhand.css_property.ends_with("inline-end-width")
            && matches!(
                longhand.value,
                m::StyleValue::Length {
                    value: 0.0,
                    unit: m::LengthUnit::Px,
                }
            )
    }));
    assert!(
        zero.omitted_longhand_resets
            .iter()
            .any(|longhand| { longhand.css_property.ends_with("inline-end-style") })
    );
    assert!(
        zero.omitted_longhand_resets
            .iter()
            .any(|longhand| { longhand.css_property.ends_with("inline-end-color") })
    );

    let axis = expand_declaration(
        "border-inline",
        "2px dashed rgb(1, 2, 3)",
        false,
        source("border-inline: 2px dashed rgb(1, 2, 3);"),
    );
    for side in ["start", "end"] {
        assert!(axis.longhands.iter().any(|longhand| {
            longhand.css_property == format!("border-inline-{side}-width")
                && matches!(
                    longhand.value,
                    m::StyleValue::Length {
                        value: 2.0,
                        unit: m::LengthUnit::Px,
                    }
                )
        }));
        assert!(axis.longhands.iter().any(|longhand| {
            longhand.css_property == format!("border-inline-{side}-style")
                && matches!(&longhand.value, m::StyleValue::Keyword { value } if value == "dashed")
        }));
    }

    let widths = expand_declaration(
        "border-inline-width",
        "1px 2px",
        false,
        source("border-inline-width: 1px 2px;"),
    );
    for (property, width) in [
        ("border-inline-start-width", 1.0),
        ("border-inline-end-width", 2.0),
    ] {
        assert!(widths.longhands.iter().any(|longhand| {
            longhand.css_property == property
                && matches!(
                    longhand.value,
                    m::StyleValue::Length {
                        value,
                        unit: m::LengthUnit::Px,
                    } if value == width
                )
        }));
    }
}

#[test]
fn inset_shorthand_decomposes_when_vars_are_inside_function_components() {
    let declaration = expand_declaration(
        "inset",
        "0 0 0 calc(0px - var(--rail-space))",
        false,
        source("inset: 0 0 0 calc(0px - var(--rail-space));"),
    );
    let value = |property: &str| {
        &declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .expect(property)
            .value
    };
    for property in ["top", "right", "bottom"] {
        assert_eq!(
            value(property),
            &m::StyleValue::Length {
                value: 0.,
                unit: m::LengthUnit::Px,
            }
        );
    }
    assert!(matches!(
        value("left"),
        m::StyleValue::Unresolved { text, reason, .. }
            if text == "calc(0px - var(--rail-space))"
                && reason == "CSS custom property depends on the element cascade environment"
    ));

    let top_level = expand_declaration(
        "inset",
        "0 0 0 var(--rail-space)",
        false,
        source("inset: 0 0 0 var(--rail-space);"),
    );
    assert!(top_level.longhands.iter().all(|longhand| matches!(
        &longhand.value,
        m::StyleValue::Unresolved { text, reason, .. }
            if text == "0 0 0 var(--rail-space)"
                && reason == "CSS custom property substitution is required before shorthand decomposition"
    )));
}

#[test]
fn columns_shorthand_expands_width_count_and_omitted_auto() {
    let declaration = expand_declaration("columns", "12em 3", false, source("columns: 12em 3;"));
    let longhands: Vec<(&str, &m::StyleValue)> = declaration
        .longhands
        .iter()
        .map(|longhand| (longhand.css_property.as_str(), &longhand.value))
        .collect();
    assert_eq!(longhands.len(), 2, "{longhands:?}");
    assert_eq!(longhands[0].0, "column-width");
    assert!(matches!(
        longhands[0].1,
        m::StyleValue::Length { value, unit: m::LengthUnit::Em } if (*value - 12.0).abs() < 0.0001
    ));
    assert_eq!(longhands[1].0, "column-count");
    assert!(matches!(
        longhands[1].1,
        m::StyleValue::Number { value } if (*value - 3.0).abs() < 0.0001
    ));

    let count_only = expand_declaration("columns", "3", false, source("columns: 3;"));
    assert!(count_only.longhands.iter().any(|longhand| {
        longhand.css_property == "column-width"
            && matches!(&longhand.value, m::StyleValue::Keyword { value } if value == "auto")
    }));
    let invalid = expand_declaration("columns", "3 4 5", false, source("columns: 3 4 5;"));
    assert!(
        invalid
            .longhands
            .iter()
            .all(|longhand| { matches!(&longhand.value, m::StyleValue::Unresolved { .. }) })
    );
}

#[test]
fn legacy_break_inside_shorthands_accept_only_auto_and_avoid() {
    for name in ["page-break-inside", "-webkit-column-break-inside"] {
        let avoid = expand_declaration(name, "AVOID", false, source("x: AVOID;"));
        assert_eq!(avoid.css_property, name);
        assert_eq!(avoid.longhands.len(), 1, "{avoid:#?}");
        assert_eq!(avoid.longhands[0].css_property, "break-inside");
        assert!(matches!(
            &avoid.longhands[0].value,
            m::StyleValue::Keyword { value } if value == "avoid"
        ));
        for outside in ["avoid-column", "avoid-page", "avoid-region"] {
            let declaration = expand_declaration(name, outside, false, source("x: y;"));
            assert_eq!(declaration.longhands.len(), 1, "{declaration:#?}");
            assert_eq!(declaration.longhands[0].css_property, "break-inside");
            assert!(
                matches!(
                    &declaration.longhands[0].value,
                    m::StyleValue::Unresolved { .. }
                ),
                "{name}: {outside} must not become a break-inside value: {declaration:#?}"
            );
        }
        let substituted = expand_declaration(name, "var(--b)", false, source("x: var(--b);"));
        assert!(matches!(
            &substituted.longhands[0].value,
            m::StyleValue::Unresolved { reason, .. }
                if reason == "CSS custom property substitution is required before shorthand decomposition"
        ));
    }
    let standard = expand_declaration("break-inside", "avoid-column", false, source("x: y;"));
    assert!(matches!(
        &standard.longhands[0].value,
        m::StyleValue::Keyword { value } if value == "avoid-column"
    ));
}

#[test]
fn outline_shorthand_decomposes_and_resets_only_its_three_longhands() {
    let declaration = expand_declaration(
        "outline",
        "1px solid #112233",
        false,
        source("outline: 1px solid #112233;"),
    );
    let value = |property: &str, list: &[m::BuiltCssLonghand]| {
        list.iter()
            .find(|longhand| longhand.css_property == property)
            .map(|longhand| longhand.value.clone())
    };
    assert_eq!(
        value("outline-width", &declaration.longhands),
        Some(m::StyleValue::Length {
            value: 1.0,
            unit: m::LengthUnit::Px,
        })
    );
    assert_eq!(
        value("outline-style", &declaration.longhands),
        Some(m::StyleValue::Keyword {
            value: "solid".into()
        })
    );
    assert!(matches!(
        value("outline-color", &declaration.longhands),
        Some(m::StyleValue::Color { ref value, .. }) if value == "#112233"
    ));
    assert!(declaration.omitted_longhand_resets.is_empty());
    assert!(
        declaration
            .longhands
            .iter()
            .chain(declaration.omitted_longhand_resets.iter())
            .all(|longhand| longhand.css_property != "outline-offset"),
        "the outline shorthand must not write outline-offset: {declaration:#?}"
    );

    let omitted = expand_declaration("outline", "dashed", false, source("outline: dashed;"));
    assert_eq!(omitted.longhands.len(), 1);
    assert_eq!(
        value("outline-width", &omitted.omitted_longhand_resets),
        Some(m::StyleValue::Keyword {
            value: "medium".into()
        })
    );
    assert!(matches!(
        value("outline-color", &omitted.omitted_longhand_resets),
        Some(m::StyleValue::Unresolved { ref reason, .. }) if reason.contains("platform")
    ));
}

#[test]
fn outline_auto_is_the_ring_style_and_leaves_the_color_alone() {
    let value = |declaration: &m::BuiltCssDeclaration, property: &str| {
        declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .map(|longhand| longhand.value.clone())
    };
    let auto = Some(m::StyleValue::Keyword {
        value: "auto".into(),
    });
    // Chrome draws the ring of `outline: auto` in the color of the text.
    for raw in ["auto", "1px auto", "auto 1px"] {
        let declaration = expand_declaration("outline", raw, false, source("x: y;"));
        assert_eq!(value(&declaration, "outline-style"), auto, "{raw}");
        assert_eq!(value(&declaration, "outline-color"), None, "{raw}");
        assert_eq!(
            value(&declaration, "outline-width").is_some(),
            raw != "auto",
            "{raw}"
        );
    }
    let colored = expand_declaration("outline", "auto red", false, source("x: y;"));
    assert_eq!(value(&colored, "outline-style"), auto);
    assert!(matches!(
        value(&colored, "outline-color"),
        Some(m::StyleValue::Color { .. })
    ));
    let ring = "auto 1px -webkit-focus-ring-color";
    let ring = expand_declaration("outline", ring, false, source("x: y;"));
    assert_eq!(
        value(&ring, "outline-color"),
        Some(m::StyleValue::Keyword {
            value: "-webkit-focus-ring-color".into()
        })
    );

    for invalid in [
        "auto solid",
        "solid auto",
        "auto auto",
        "1px solid red dashed",
    ] {
        let declaration = expand_declaration("outline", invalid, false, source("x: y;"));
        assert!(
            declaration
                .longhands
                .iter()
                .all(|longhand| matches!(&longhand.value, m::StyleValue::Unresolved { .. })),
            "{invalid}: {declaration:#?}"
        );
    }
}

#[test]
fn outline_longhands_keep_platform_dependent_forms_precisely_unresolved() {
    for (property, raw, reason) in [
        (
            "outline-color",
            "auto",
            "platform accent color is not proven",
        ),
        ("outline-color", "invert", "retired"),
        ("outline-offset", "inset", "computes to the keyword itself"),
    ] {
        let value = typed_value(property, raw);
        let m::StyleValue::Unresolved {
            text,
            reason: actual,
            ..
        } = &value
        else {
            panic!("{property}: {raw} must stay unresolved, got {value:?}");
        };
        assert_eq!(text, raw);
        assert!(
            actual.contains(reason),
            "{property}: {raw}: reason `{actual}` does not contain `{reason}`"
        );
    }
    assert_eq!(
        typed_value("outline-offset", "-2px"),
        m::StyleValue::Length {
            value: -2.0,
            unit: m::LengthUnit::Px,
        }
    );
}
