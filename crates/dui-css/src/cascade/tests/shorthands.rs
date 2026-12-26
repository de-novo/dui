//! Flex, font, text, list, placement and background shorthands.

use super::support::source;
use crate::cascade::shorthand::expand::expand_declaration;
use crate::cascade::stylesheet::parse_file;
use dui_core::source_model as m;

#[test]
fn perspective_origin_axes_keep_the_pair_source_and_validate_independently() {
    let pair = expand_declaration(
        "perspective-origin",
        "bottom left",
        true,
        source("perspective-origin: bottom left"),
    );
    assert_eq!(pair.longhands.len(), 2);
    assert!(pair.important);
    assert_eq!(pair.css_property, "perspective-origin");
    for (axis, keyword, wrong, expected) in [
        ("-webkit-perspective-origin-x", "left", "bottom", 0.0),
        ("-webkit-perspective-origin-y", "bottom", "left", 100.0),
    ] {
        let direct = expand_declaration(axis, keyword, false, source(keyword));
        assert_eq!(
            value(&pair, axis),
            m::StyleValue::Length {
                value: expected,
                unit: m::LengthUnit::Percent
            }
        );
        assert_eq!(value(&direct, axis), value(&pair, axis));
        assert!(crate::grammar::invalid_at_parse_time(axis, wrong));
        assert!(crate::grammar::invalid_at_parse_time(axis, "4px 7px"));
        assert!(!crate::grammar::invalid_at_parse_time(axis, "-12%"));
    }
}

#[test]
fn list_style_expands_to_cascade_longhands() {
    let declaration = expand_declaration(
        "list-style",
        "none",
        false,
        m::StyleSource {
            syntax: m::StyleSyntax::Stylesheet,
            text: "list-style:none".into(),
            location: m::Location {
                file: "test.css".into(),
                line: 1,
                column: 1,
                start: 0,
                end: 0,
            },
        },
    );
    let value = |property: &str| {
        declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .map(|longhand| longhand.value.clone())
    };
    assert_eq!(
        value("list-style-type"),
        Some(m::StyleValue::Keyword {
            value: "none".into()
        })
    );
    assert_eq!(
        value("list-style-image"),
        Some(m::StyleValue::Keyword {
            value: "none".into()
        })
    );
    assert!(value("list-style").is_none());
}

// Computed longhands of Chromium 161.
#[test]
fn the_offset_shorthand_writes_its_five_longhands() {
    let text = "10px 20px path(\"M 0 0 L 200 0\") reverse 45deg 20% / left top";
    let declaration = expand_declaration("offset", text, false, source(text));
    assert_eq!(declaration.css_property, "offset");
    assert_eq!(
        declaration
            .longhands
            .iter()
            .map(|longhand| longhand.css_property.as_str())
            .collect::<Vec<_>>(),
        [
            "offset-position",
            "offset-path",
            "offset-distance",
            "offset-rotate",
            "offset-anchor"
        ]
    );
    let none = expand_declaration("offset", "none", false, source("offset: none"));
    assert_eq!(none.longhands.len(), 1);
    assert_eq!(none.omitted_longhand_resets.len(), 4);
    // `path("")` is invalid, so nothing is known about any longhand.
    let bad = expand_declaration("offset", "path(\"\")", false, source("offset"));
    assert!(
        bad.longhands.len() == 5
            && bad
                .longhands
                .iter()
                .all(|longhand| matches!(longhand.value, m::StyleValue::Unresolved { .. }))
    );
}

/// The value that a declaration gives to one longhand.
fn value(declaration: &m::BuiltCssDeclaration, property: &str) -> m::StyleValue {
    declaration
        .longhands
        .iter()
        .find(|longhand| longhand.css_property == property)
        .expect(property)
        .value
        .clone()
}

#[test]
fn flex_with_a_length_is_its_basis() {
    let flex = expand_declaration("flex", "6ch", false, source("flex:6ch;"));
    assert_eq!(
        value(&flex, "flex-grow"),
        m::StyleValue::Number { value: 1.0 }
    );
    assert_eq!(
        value(&flex, "flex-shrink"),
        m::StyleValue::Number { value: 1.0 }
    );
    assert!(matches!(
        value(&flex, "flex-basis"),
        m::StyleValue::Length { value, unit: m::LengthUnit::Ch } if value == 6.0
    ));
}

#[test]
fn text_decoration_decomposes_line_style_color_and_thickness() {
    let text = expand_declaration(
        "text-decoration",
        "underline dotted",
        false,
        source("text-decoration:underline dotted;"),
    );
    assert_eq!(
        value(&text, "text-decoration-line"),
        m::StyleValue::Keyword {
            value: "underline".into()
        }
    );
    assert_eq!(
        value(&text, "text-decoration-style"),
        m::StyleValue::Keyword {
            value: "dotted".into()
        }
    );

    let full = expand_declaration(
        "text-decoration",
        "overline underline #0080ff wavy 0.125em",
        false,
        source("text-decoration:overline underline #0080ff wavy 0.125em;"),
    );
    assert_eq!(
        value(&full, "text-decoration-line"),
        m::StyleValue::Keyword {
            value: "underline overline".into()
        }
    );
    assert_eq!(
        value(&full, "text-decoration-style"),
        m::StyleValue::Keyword {
            value: "wavy".into()
        }
    );
    assert_eq!(
        value(&full, "text-decoration-color"),
        m::StyleValue::Color {
            value: "#0080ff".into(),
            css: None,
        }
    );
    assert!(matches!(
        value(&full, "text-decoration-thickness"),
        m::StyleValue::Length { value, unit: m::LengthUnit::Em } if value == 0.125
    ));

    let system = expand_declaration(
        "text-decoration",
        "underline CanvasText",
        false,
        source("text-decoration:underline CanvasText;"),
    );
    assert_eq!(
        value(&system, "text-decoration-color"),
        m::StyleValue::Keyword {
            value: "canvastext".into()
        }
    );
}

#[test]
fn text_decoration_without_a_part_resets_it() {
    let omitted = expand_declaration(
        "text-decoration",
        "underline",
        false,
        source("text-decoration:underline;"),
    );
    assert!(matches!(
        value(&omitted, "text-decoration-thickness"),
        m::StyleValue::Keyword { value } if value == "auto"
    ));

    let without_line = expand_declaration(
        "text-decoration",
        "wavy #0080ff 2px",
        false,
        source("text-decoration:wavy #0080ff 2px;"),
    );
    assert_eq!(
        value(&without_line, "text-decoration-line"),
        m::StyleValue::Keyword {
            value: "none".into()
        }
    );
    assert_eq!(
        value(&without_line, "text-decoration-style"),
        m::StyleValue::Keyword {
            value: "wavy".into()
        }
    );
    assert_eq!(
        value(&without_line, "text-decoration-color"),
        m::StyleValue::Color {
            value: "#0080ff".into(),
            css: None,
        }
    );
    assert!(matches!(
        value(&without_line, "text-decoration-thickness"),
        m::StyleValue::Length { value, unit: m::LengthUnit::Px } if value == 2.0
    ));
}

#[test]
fn text_decoration_keeps_the_parts_beside_an_unsupported_one() {
    let all_lines = expand_declaration(
        "text-decoration",
        "line-through overline underline blink wavy #0080ff 2px",
        false,
        source("text-decoration:line-through overline underline blink wavy #0080ff 2px;"),
    );
    assert!(
        matches!(
            value(&all_lines, "text-decoration-line"),
            m::StyleValue::Unresolved { ref reason, .. } if reason.contains("blink")
        ),
        "{:?}",
        value(&all_lines, "text-decoration-line")
    );
    assert_eq!(
        value(&all_lines, "text-decoration-style"),
        m::StyleValue::Keyword {
            value: "wavy".into()
        }
    );
    assert!(matches!(
        value(&all_lines, "text-decoration-thickness"),
        m::StyleValue::Length { value, unit: m::LengthUnit::Px } if value == 2.0
    ));

    let hairline = expand_declaration(
        "text-decoration",
        "underline wavy hairline #0080ff",
        false,
        source("text-decoration:underline wavy hairline #0080ff;"),
    );
    assert_eq!(
        value(&hairline, "text-decoration-line"),
        m::StyleValue::Keyword {
            value: "underline".into()
        }
    );
    assert_eq!(
        value(&hairline, "text-decoration-style"),
        m::StyleValue::Keyword {
            value: "wavy".into()
        }
    );
    assert!(
        matches!(
            value(&hairline, "text-decoration-thickness"),
            m::StyleValue::Unresolved { ref reason, .. } if reason.contains("device-pixel")
        ),
        "{:?}",
        value(&hairline, "text-decoration-thickness")
    );
    assert_eq!(
        value(&hairline, "text-decoration-color"),
        m::StyleValue::Color {
            value: "#0080ff".into(),
            css: None,
        }
    );

    let device_cmyk = expand_declaration(
        "text-decoration",
        "underline device-cmyk(0% 0% 0% 100%) 2px",
        false,
        source("text-decoration:underline device-cmyk(0% 0% 0% 100%) 2px;"),
    );
    assert_eq!(
        value(&device_cmyk, "text-decoration-line"),
        m::StyleValue::Keyword {
            value: "underline".into()
        }
    );
    assert!(matches!(
        value(&device_cmyk, "text-decoration-thickness"),
        m::StyleValue::Length { value, unit: m::LengthUnit::Px } if value == 2.0
    ));
    assert!(
        matches!(
            value(&device_cmyk, "text-decoration-color"),
            m::StyleValue::Unresolved { ref reason, .. } if reason.contains("Unsupported text-decoration-color")
        ),
        "{:?}",
        value(&device_cmyk, "text-decoration-color")
    );
}

#[test]
fn text_decoration_thickness_takes_math_and_negative_lengths() {
    let calculated = expand_declaration(
        "text-decoration",
        "underline clamp(1px, calc(1px + 1px), 3px)",
        false,
        source("text-decoration:underline clamp(1px, calc(1px + 1px), 3px);"),
    );
    assert!(matches!(
        value(&calculated, "text-decoration-thickness"),
        m::StyleValue::Length { value, unit: m::LengthUnit::Px } if value == 2.0
    ));

    let negative = expand_declaration(
        "text-decoration",
        "underline -10px",
        false,
        source("text-decoration:underline -10px;"),
    );
    assert!(matches!(
        value(&negative, "text-decoration-thickness"),
        m::StyleValue::Length { value, unit: m::LengthUnit::Px } if value == -10.0
    ));
}

#[test]
fn place_shorthands_decompose_one_and_two_values() {
    let one = expand_declaration(
        "place-items",
        "center",
        false,
        source("place-items:center;"),
    );
    let value = |declaration: &m::BuiltCssDeclaration, property: &str| {
        declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .expect(property)
            .value
            .clone()
    };
    assert_eq!(
        value(&one, "align-items"),
        m::StyleValue::Keyword {
            value: "center".into()
        }
    );
    assert_eq!(
        value(&one, "justify-items"),
        m::StyleValue::Keyword {
            value: "center".into()
        }
    );

    let two = expand_declaration(
        "place-self",
        "end auto",
        false,
        source("place-self:end auto;"),
    );
    assert_eq!(
        value(&two, "align-self"),
        m::StyleValue::Keyword {
            value: "end".into()
        }
    );
    assert_eq!(
        value(&two, "justify-self"),
        m::StyleValue::Keyword {
            value: "auto".into()
        }
    );

    let content = expand_declaration(
        "place-content",
        "space-between center",
        false,
        source("place-content:space-between center;"),
    );
    assert_eq!(
        value(&content, "align-content"),
        m::StyleValue::Keyword {
            value: "spaceBetween".into()
        }
    );
    assert_eq!(
        value(&content, "justify-content"),
        m::StyleValue::Keyword {
            value: "center".into()
        }
    );

    for (property, raw) in [
        ("justify-content", "stretch"),
        ("place-content", "stretch"),
        ("place-content", "center stretch"),
    ] {
        let declaration =
            expand_declaration(property, raw, false, source(&format!("{property}:{raw};")));
        assert_eq!(
            value(&declaration, "justify-content"),
            m::StyleValue::Keyword {
                value: "stretch".into()
            }
        );
        if property == "place-content" {
            let expected = if raw == "stretch" {
                "stretch"
            } else {
                "center"
            };
            assert_eq!(
                value(&declaration, "align-content"),
                m::StyleValue::Keyword {
                    value: expected.into()
                }
            );
        }
    }
    let invalid = expand_declaration(
        "place-content",
        "stretch baseline",
        false,
        source("place-content:stretch baseline;"),
    );
    for property in ["align-content", "justify-content"] {
        assert!(matches!(
            value(&invalid, property),
            m::StyleValue::Unresolved { .. }
        ));
    }

    let opaque = expand_declaration(
        "place-items",
        "first baseline",
        false,
        source("place-items:first baseline;"),
    );
    for property in ["align-items", "justify-items"] {
        assert!(matches!(
            value(&opaque, property),
            m::StyleValue::Unresolved { ref text, .. } if text == "first baseline"
        ));
    }
}

#[test]
fn font_shorthand_copies_css_wide_keywords_and_decomposes_common_forms() {
    let declaration = expand_declaration("font", "inherit", false, source("font:inherit;"));
    for property in [
        "font-style",
        "font-size",
        "line-height",
        "font-family",
        "font-weight",
    ] {
        let value = &declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .expect(property)
            .value;
        assert_eq!(
            value,
            &m::StyleValue::Keyword {
                value: "inherit".into()
            },
            "{property}"
        );
    }

    let parsed = expand_declaration(
        "font",
        "italic bold 12px/1.5 Inter, sans-serif",
        false,
        source("font:italic bold 12px/1.5 Inter, sans-serif;"),
    );
    let value = |property: &str| {
        &parsed
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .expect(property)
            .value
    };
    assert_eq!(
        value("font-style"),
        &m::StyleValue::Keyword {
            value: "italic".into()
        }
    );
    assert_eq!(
        value("font-size"),
        &m::StyleValue::Length {
            value: 12.0,
            unit: m::LengthUnit::Px
        }
    );
    assert_eq!(value("line-height"), &m::StyleValue::Number { value: 1.5 });
    assert_eq!(
        value("font-family"),
        &m::StyleValue::Keyword {
            value: "Inter, sans-serif".into()
        }
    );

    let invalid = expand_declaration("font", "bold serif", false, source("font:bold serif;"));
    assert!(
        invalid
            .longhands
            .iter()
            .all(|longhand| matches!(&longhand.value, m::StyleValue::Unresolved { .. }))
    );
}

#[test]
fn font_shorthand_writes_width_variant_caps_and_reset_font_shaping_inputs() {
    let parsed = expand_declaration(
        "font",
        "small-caps condensed bold 12px Inter",
        false,
        source("font:small-caps condensed bold 12px Inter;"),
    );
    assert_eq!(parsed.longhands.len(), 7, "{parsed:#?}");
    assert_eq!(parsed.omitted_longhand_resets.len(), 11, "{parsed:#?}");
    let width = parsed
        .longhands
        .iter()
        .find(|longhand| longhand.css_property == "font-width")
        .expect("font-width longhand");
    assert!(
        matches!(&width.value, m::StyleValue::FontVariationAxes { axes }
            if axes.len() == 1 && axes[0].tag == "wdth" && (axes[0].value - 75.0).abs() < 0.000001),
        "{width:#?}"
    );
    let caps = parsed
        .longhands
        .iter()
        .find(|longhand| longhand.css_property == "font-variant-caps")
        .expect("font-variant-caps longhand");
    assert!(
        matches!(&caps.value, m::StyleValue::FontFeatures { settings }
            if settings.len() == 1 && settings[0].tag == "smcp" && settings[0].value == 1),
        "{caps:#?}"
    );
    for property in [
        "font-feature-settings",
        "font-kerning",
        "font-optical-sizing",
        "font-variant-ligatures",
        "font-variant-numeric",
        "font-variation-settings",
    ] {
        assert!(
            parsed
                .omitted_longhand_resets
                .iter()
                .any(|longhand| longhand.css_property == property),
            "missing reset {property}: {parsed:#?}"
        );
    }
}

#[test]
fn font_variant_shorthand_distributes_independent_feature_groups() {
    let parsed = expand_declaration(
        "font-variant",
        "small-caps tabular-nums no-common-ligatures",
        false,
        source("font-variant:small-caps tabular-nums no-common-ligatures;"),
    );
    assert_eq!(parsed.longhands.len(), 7, "{parsed:#?}");
    let features = |property: &str| {
        parsed
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .expect(property)
            .value
            .clone()
    };
    assert!(
        matches!(features("font-variant-numeric"), m::StyleValue::FontFeatures { ref settings }
            if settings.iter().any(|setting| setting.tag == "tnum" && setting.value == 1))
    );
    assert!(
        matches!(features("font-variant-ligatures"), m::StyleValue::FontFeatures { ref settings }
            if settings.iter().any(|setting| setting.tag == "liga" && setting.value == 0))
    );
    assert!(
        matches!(features("font-variant-caps"), m::StyleValue::FontFeatures { ref settings }
            if settings.iter().any(|setting| setting.tag == "smcp" && setting.value == 1))
    );
    assert!(
        matches!(features("font-variant-east-asian"), m::StyleValue::Keyword { ref value } if value == "normal")
    );

    let none = expand_declaration("font-variant", "none", false, source("font-variant:none;"));
    let ligatures = none
        .longhands
        .iter()
        .find(|longhand| longhand.css_property == "font-variant-ligatures")
        .expect("ligatures");
    assert!(
        matches!(&ligatures.value, m::StyleValue::FontFeatures { settings }
            if settings.iter().any(|setting| setting.tag == "liga" && setting.value == 0)),
        "{ligatures:#?}"
    );

    let invalid = expand_declaration(
        "font-variant",
        "tabular-nums proportional-nums",
        false,
        source("font-variant:tabular-nums proportional-nums;"),
    );
    assert!(
        invalid
            .longhands
            .iter()
            .all(|longhand| matches!(&longhand.value, m::StyleValue::Unresolved { .. })),
        "{invalid:#?}"
    );
}

#[test]
fn background_shorthand_decomposes_position_and_resets_omitted_parts() {
    let declaration = expand_declaration("background", "0 0", false, source("background:0 0;"));
    assert!(declaration.longhands.iter().any(|longhand| {
        longhand.css_property == "background-position"
            && matches!(&longhand.value, m::StyleValue::Unresolved { text, .. } if text == "0 0")
    }));
    for (property, initial) in [
        ("background-color", "#00000000"),
        ("background-image", "none"),
        ("background-repeat", "repeat"),
    ] {
        assert!(
            declaration.omitted_longhand_resets.iter().any(|longhand| {
                longhand.css_property == property
                    && match &longhand.value {
                        m::StyleValue::Color { value, .. } => value == initial,
                        m::StyleValue::Keyword { value } => value == initial,
                        m::StyleValue::FillLayers { layers } => {
                            property == "background-image" && layers.is_empty()
                        }
                        _ => false,
                    }
            }),
            "{property}"
        );
    }
}

#[test]
fn flex_unitless_zero_after_two_factors_is_the_basis() {
    let declaration = expand_declaration("flex", "1 0 0", false, source("flex:1 0 0;"));
    let values = declaration
        .longhands
        .iter()
        .map(|longhand| (longhand.css_property.as_str(), &longhand.value))
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(values["flex-grow"], &m::StyleValue::Number { value: 1.0 });
    assert_eq!(values["flex-shrink"], &m::StyleValue::Number { value: 0.0 });
    assert_eq!(
        values["flex-basis"],
        &m::StyleValue::Length {
            value: 0.0,
            unit: m::LengthUnit::Px
        }
    );
}

#[test]
fn flex_direction_and_flex_flow_carry_reverse_directions() {
    let css = concat!(
        ".col-rev { flex-direction: column-reverse; }\n",
        ".row-rev { flex-direction: row-reverse; }\n",
        ".flow-col-rev { flex-flow: column-reverse wrap; }\n",
        ".flow-row-rev { flex-flow: row-reverse; }\n",
        ".flow-bad { flex-flow: row column; }\n",
    );
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    let table = parse_file(&file).model;
    let find_longhand = |selector: &str, prop: &str| {
        table
            .rules
            .iter()
            .find(|r| r.selector == selector)
            .and_then(|r| {
                r.declarations
                    .iter()
                    .flat_map(|d| d.longhands.iter().chain(d.omitted_longhand_resets.iter()))
                    .find(|l| l.css_property == prop)
            })
            .map(|l| l.value.clone())
    };
    assert_eq!(
        find_longhand(".col-rev", "flex-direction"),
        Some(m::StyleValue::Keyword {
            value: "column-reverse".into()
        })
    );
    assert_eq!(
        find_longhand(".row-rev", "flex-direction"),
        Some(m::StyleValue::Keyword {
            value: "row-reverse".into()
        })
    );
    assert_eq!(
        find_longhand(".flow-col-rev", "flex-direction"),
        Some(m::StyleValue::Keyword {
            value: "column-reverse".into()
        })
    );
    assert_eq!(
        find_longhand(".flow-col-rev", "flex-wrap"),
        Some(m::StyleValue::Keyword {
            value: "wrap".into()
        })
    );
    assert_eq!(
        find_longhand(".flow-row-rev", "flex-direction"),
        Some(m::StyleValue::Keyword {
            value: "row-reverse".into()
        })
    );
    assert_eq!(
        find_longhand(".flow-row-rev", "flex-wrap"),
        Some(m::StyleValue::Keyword {
            value: "nowrap".into()
        })
    );
    // `flex-flow: row column` repeats the flex-direction half of the shorthand
    // grammar, so the declaration is dropped at parse time (CSS Values 4)
    // and never reaches the cascade.
    assert_eq!(find_longhand(".flow-bad", "flex-direction"), None);
    assert_eq!(find_longhand(".flow-bad", "flex-wrap"), None);
}

#[test]
fn text_wrap_shorthand_expands_mode_style_and_omitted_resets() {
    let balance = expand_declaration("text-wrap", "balance", false, source("text-wrap: balance;"));
    assert_eq!(balance.longhands.len(), 1, "{balance:#?}");
    assert_eq!(balance.longhands[0].css_property, "text-wrap-style");
    assert!(matches!(
        &balance.longhands[0].value,
        m::StyleValue::Keyword { value } if value == "balance"
    ));
    assert_eq!(balance.omitted_longhand_resets.len(), 1, "{balance:#?}");
    assert_eq!(
        balance.omitted_longhand_resets[0].css_property,
        "text-wrap-mode"
    );
    assert!(matches!(
        &balance.omitted_longhand_resets[0].value,
        m::StyleValue::Keyword { value } if value == "wrap"
    ));

    let nowrap = expand_declaration("text-wrap", "NOWRAP", false, source("text-wrap: NOWRAP;"));
    assert_eq!(nowrap.longhands.len(), 1, "{nowrap:#?}");
    assert_eq!(nowrap.longhands[0].css_property, "text-wrap-mode");
    assert!(matches!(
        &nowrap.longhands[0].value,
        m::StyleValue::Keyword { value } if value == "nowrap"
    ));
    assert_eq!(nowrap.omitted_longhand_resets.len(), 1, "{nowrap:#?}");
    assert_eq!(
        nowrap.omitted_longhand_resets[0].css_property,
        "text-wrap-style"
    );
    assert!(matches!(
        &nowrap.omitted_longhand_resets[0].value,
        m::StyleValue::Keyword { value } if value == "greedy"
    ));

    let both = expand_declaration(
        "text-wrap",
        "pretty nowrap",
        false,
        source("text-wrap: pretty nowrap;"),
    );
    assert_eq!(both.longhands.len(), 2, "{both:#?}");
    assert!(both.omitted_longhand_resets.is_empty(), "{both:#?}");
    assert!(both.longhands.iter().any(|longhand| {
        longhand.css_property == "text-wrap-mode"
            && matches!(&longhand.value, m::StyleValue::Keyword { value } if value == "nowrap")
    }));
    assert!(both.longhands.iter().any(|longhand| {
        longhand.css_property == "text-wrap-style"
            && matches!(&longhand.value, m::StyleValue::Keyword { value } if value == "pretty")
    }));
}

#[test]
fn text_wrap_stable_is_greedy_line_breaking() {
    let declaration = expand_declaration("text-wrap", "stable", false, source("x: y;"));
    assert!(declaration.longhands.iter().any(|longhand| {
        longhand.css_property == "text-wrap-style"
            && matches!(&longhand.value, m::StyleValue::Keyword { value } if value == "greedy")
    }));
}

#[test]
fn text_wrap_valid_but_unrepresentable_styles_stay_unresolved() {
    for raw in ["avoid-short-last-line", "nowrap avoid-short-last-line"] {
        let declaration = expand_declaration("text-wrap", raw, false, source("x: y;"));
        let style = declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == "text-wrap-style")
            .expect("text-wrap-style longhand");
        assert!(
            matches!(&style.value, m::StyleValue::Unresolved { .. }),
            "{raw}: {declaration:#?}"
        );
    }
    for raw in ["balance pretty", "wrap nowrap", "sideways", ""] {
        let declaration = expand_declaration("text-wrap", raw, false, source("x: y;"));
        assert!(
            declaration
                .longhands
                .iter()
                .all(|longhand| matches!(&longhand.value, m::StyleValue::Unresolved { .. })),
            "{raw}: {declaration:#?}"
        );
    }
}
