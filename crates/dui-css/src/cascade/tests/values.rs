//! Values of single longhands.

use super::support::{keyword, source};
use crate::cascade::block::invalid_literal_overflow;
use crate::cascade::shorthand::expand::expand_declaration;
use crate::cascade::stylesheet::parse_file;
use crate::cascade::typed_value::typed_value;
use dui_core::source_model as m;

#[test]
fn built_box_shadow_lists_resolve_to_the_canonical_model_keyword() {
    // Values copied from a compiled Astro stylesheet (`.site-header`, `.card`,
    // `.btn.ghost`) and common built-CSS spellings.
    for (raw, expected) in [
        ("0px 1px 3px 0px #0f172a1a", "0px 1px 3px #0f172a1a"),
        (
            "0px 10px 15px -3px #0f172a1f,0px 4px 6px -4px #0f172a1a",
            "0px 10px 15px -3px #0f172a1f, 0px 4px 6px -4px #0f172a1a",
        ),
        (
            "inset 0px 1px 2px 0px #0f172a14",
            "inset 0px 1px 2px #0f172a14",
        ),
        (
            "0 4px 12px rgba(15, 23, 42, 0.08)",
            "0px 4px 12px #0f172a14",
        ),
        ("#336699 1px 2px", "1px 2px #336699"),
        ("0 0 0 2px transparent", "0px 0px 0px 2px #00000000"),
        ("none", "none"),
        ("NONE", "none"),
        ("inherit", "inherit"),
    ] {
        assert_eq!(typed_value("box-shadow", raw), keyword(expected), "{raw}");
    }
}

#[test]
fn text_shadows_are_atomic_and_keep_the_first_css_layer_on_top() {
    let m::StyleValue::TextShadows { layers } = typed_value(
        "text-shadow",
        "rgba(15, 23, 42, 0.08) -1px 2px 3px, 4px -1em currentColor, 0 0",
    ) else {
        panic!("typed list")
    };
    assert_eq!(layers.len(), 3);
    assert_eq!(layers[0].color, None);
    assert_eq!(layers[1].color, None);
    assert_eq!(layers[1].x, m::LengthSum::px(4.));
    assert_eq!(
        layers[1].y,
        m::Length {
            value: -1.,
            unit: m::LengthUnit::Em
        }
        .into()
    );
    assert_eq!(layers[1].blur, m::LengthSum::px(0.));
    assert_eq!(layers[2].color.as_deref(), Some("#0f172a14"));
    assert_eq!(layers[2].x, m::LengthSum::px(-1.));
    assert_eq!(layers[2].blur, m::LengthSum::px(3.));
    assert_eq!(
        typed_value("text-shadow", "NONE"),
        m::StyleValue::TextShadows { layers: vec![] }
    );
    assert_eq!(typed_value("text-shadow", "inherit"), keyword("inherit"));
    for raw in [
        "red",
        "1px",
        "0 0 -1px",
        "0 0 1px 2px",
        "0 2%",
        "2px red 0",
        "inset 0 0",
        "red 0 0 blue",
        "0 1px, 2px",
        "0 1px,",
        "0 0 var(--color)",
        &vec!["0 0"; m::MAX_TEXT_SHADOWS + 1].join(","),
    ] {
        assert!(
            matches!(
                typed_value("text-shadow", raw),
                m::StyleValue::Unresolved { .. }
            ),
            "{raw}"
        );
    }
}

#[test]
fn built_box_shadow_outside_the_local_grammar_stays_unresolved() {
    for raw in [
        // An omitted color is `currentcolor`, an element property.
        "0 0 0 2px",
        "1px 2px currentcolor",
        // Font-relative lengths depend on the element.
        "0 0.25rem 0.5rem #000",
        // Negative blur and too many lengths are invalid.
        "0 0 -1px #000",
        "1px 2px 3px 4px 5px #000",
        // One unsupported layer keeps the whole list unresolved.
        "0 1px 2px #000, 0 0 1em #000",
        "1px",
        "",
    ] {
        assert!(
            matches!(
                typed_value("box-shadow", raw),
                m::StyleValue::Unresolved { .. }
            ),
            "{raw}: {:?}",
            typed_value("box-shadow", raw)
        );
    }
}

#[test]
fn compiled_stylesheet_box_shadow_rules_write_one_resolved_longhand() {
    // Rules copied from the compiled Astro stylesheet of the desktop evidence fixture.
    let css = ".site-header{height:64px;box-shadow:0px 1px 3px 0px #0f172a1a}\n\
            .card{width:340px;box-shadow:0px 10px 15px -3px #0f172a1f,0px 4px 6px -4px #0f172a1a;overflow:hidden}\n\
            .btn.ghost{background:#ffffff;box-shadow:inset 0px 1px 2px 0px #0f172a14}";
    let file = crate::StylesheetFile::parse("dist/_astro/site.css", css.to_owned())
        .expect("parse compiled stylesheet");
    let table = parse_file(&file).model;
    let shadows = table
        .rules
        .iter()
        .flat_map(|rule| &rule.declarations)
        .filter(|declaration| declaration.css_property == "box-shadow")
        .map(|declaration| {
            assert_eq!(declaration.longhands.len(), 1, "{declaration:#?}");
            assert_eq!(declaration.longhands[0].css_property, "box-shadow");
            declaration.longhands[0].value.clone()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        shadows,
        [
            keyword("0px 1px 3px #0f172a1a"),
            keyword("0px 10px 15px -3px #0f172a1f, 0px 4px 6px -4px #0f172a1a"),
            keyword("inset 0px 1px 2px #0f172a14"),
        ]
    );
}

#[test]
fn named_colors_respect_the_consuming_property_and_shorthands() {
    for property in [
        "color",
        "background-color",
        "border-left-color",
        "text-decoration-color",
    ] {
        assert_eq!(
            typed_value(property, "FireBrick"),
            m::StyleValue::Color {
                value: "#b22222".into(),
                css: None
            },
            "{property}"
        );
    }
    for property in [
        "--my-color",
        "font-family",
        "animation-name",
        "container-name",
    ] {
        assert!(
            matches!(typed_value(property, "FireBrick"), m::StyleValue::Keyword { value } if value == "FireBrick"),
            "{property}"
        );
    }
    let border = expand_declaration(
        "border",
        "1px solid Snow",
        false,
        source("border:1px solid Snow"),
    );
    assert!(border.longhands.iter().any(|entry| entry.css_property == "border-top-color"
        && matches!(&entry.value, m::StyleValue::Color { value, .. } if value == "#fffafa")));
}

#[test]
fn implicit_grid_rejects_dense_and_non_track_patterns() {
    for (name, raw) in [
        ("grid-auto-flow", "dense"),
        ("grid-auto-flow", "column dense"),
        ("grid-auto-flow", "row column"),
        ("grid-auto-columns", "repeat(2, 40px)"),
        ("grid-auto-columns", "[line] 20px"),
        ("grid-auto-rows", "20px -1px"),
        ("grid-auto-rows", "minmax(1fr, 30px)"),
        ("grid-auto-rows", "minmax(0, minmax(0, 1fr))"),
        ("grid-auto-rows", "none"),
        ("grid-auto-rows", ""),
    ] {
        assert!(
            matches!(typed_value(name, raw), m::StyleValue::Unresolved { text, .. } if text == raw),
            "{name}: {raw}"
        );
    }
    assert!(
        matches!(typed_value("grid-auto-flow", "COLUMN"), m::StyleValue::Keyword { value } if value == "column")
    );
    assert!(matches!(
        typed_value("grid-auto-columns", "auto 20PX minmax(0, 1fr)"),
        m::StyleValue::Tracks { tracks } if matches!(tracks.as_slice(), [
            m::GridTrack::Keyword(m::GridTrackKeyword::Auto),
            m::GridTrack::Length(_),
            m::GridTrack::MinMax(_),
        ])
    ));
}

#[test]
fn grid_template_tracks_parse_minmax_before_calculation_classification() {
    {
        let property = "grid-template-rows";
        let declaration = expand_declaration(
            property,
            "minmax(0,1fr) auto auto",
            false,
            source(&format!("{property}: minmax(0,1fr) auto auto;")),
        );
        let value = &declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .expect(property)
            .value;
        let m::StyleValue::Tracks { tracks } = value else {
            panic!("expected grid tracks for {property}, got {value:?}")
        };
        assert_eq!(tracks.len(), 3);
        assert!(matches!(tracks[0], m::GridTrack::MinMax(_)));
    }
}

#[test]
fn max_size_none_is_the_specified_keyword() {
    for property in ["max-width", "max-height"] {
        let declaration = expand_declaration(
            property,
            "none",
            false,
            source(&format!("{property}: none;")),
        );
        let value = &declaration
            .longhands
            .iter()
            .find(|longhand| longhand.css_property == property)
            .expect(property)
            .value;
        assert_eq!(
            value,
            &m::StyleValue::Keyword {
                value: "none".into()
            },
            "{property}"
        );
    }
}

// Computed values of Chromium 161.
#[test]
fn a_lone_math_function_is_a_transform_operation() {
    let operations = |name: &str, text: &str| {
        let declaration = expand_declaration(name, text, false, source(text));
        match &declaration.longhands[0].value {
            m::StyleValue::Transforms { operations } => operations.clone(),
            other => panic!("{name}: {text}: {other:?}"),
        }
    };
    for (text, degrees) in [("calc(45deg * -1)", -45.0), ("calc(0.25turn)", 90.0)] {
        assert!(
            matches!(operations("rotate", text).as_slice(), [m::TransformOperation::Rotate(r)] if r.rotate.degrees == degrees),
            "{text}"
        );
    }
    for (text, factor) in [("calc(0.5 * 3)", 1.5), ("calc(110% * -1)", -1.1)] {
        assert!(
            matches!(operations("scale", text).as_slice(), [m::TransformOperation::Scale(s)] if (s.scale.x - factor).abs() < 1e-9 && s.scale.x == s.scale.y),
            "{text}"
        );
    }
    for text in ["calc(10px * 2)", "max(10px, 20px)"] {
        assert!(
            matches!(operations("translate", text).as_slice(), [m::TransformOperation::Translate(t)] if t.translate.x.value == 20.0),
            "{text}"
        );
    }
    let mixed = operations("translate", "calc(50% + 10px)");
    let units = mixed.iter().map(|operation| match operation {
        m::TransformOperation::Translate(part) => part.translate.x.unit,
        other => panic!("{other:?}"),
    });
    assert!(units.eq([m::LengthUnit::Percent, m::LengthUnit::Px]));
}

#[test]
fn flex_shrink_zero_is_a_number_not_a_zero_length() {
    let declaration = expand_declaration("flex-shrink", "0", false, source("flex-shrink:0;"));
    assert_eq!(
        declaration.longhands[0].value,
        m::StyleValue::Number { value: 0.0 }
    );
}

#[test]
fn word_break_preserves_css_wide_keywords_and_keeps_unsupported_values_unresolved() {
    for (raw, expected) in [
        ("BREAK-ALL", "break-all"),
        ("Break-Word", "break-word"),
        ("keep-all", "keep-all"),
        ("auto-phrase", "auto-phrase"),
        ("initial", "initial"),
        ("unset", "unset"),
    ] {
        assert!(
            matches!(typed_value("word-break", raw), m::StyleValue::Keyword { value } if value == expected)
        );
    }
    for raw in ["phrase", "manual"] {
        assert!(matches!(
            typed_value("word-break", raw),
            m::StyleValue::Unresolved { .. }
        ));
    }
}

#[test]
fn text_overflow_accepts_end_modes_and_keeps_unproven_strings_unresolved() {
    for (raw, expected) in [
        ("clip", "clip"),
        ("ELLIPSIS", "ellipsis"),
        ("inherit", "inherit"),
        ("unset", "unset"),
    ] {
        assert!(
            matches!(typed_value("text-overflow", raw), m::StyleValue::Keyword { value } if value == expected),
            "{raw}"
        );
    }
    assert!(matches!(
        typed_value("text-overflow", "\"..\""),
        m::StyleValue::Unresolved { ref reason, .. } if reason.contains("glyph")
    ));
    assert!(matches!(
        typed_value("text-overflow", "ellipsis clip"),
        m::StyleValue::Unresolved { ref reason, .. } if reason.contains("two-edge")
    ));
    assert!(matches!(
        typed_value("text-overflow", "fade"),
        m::StyleValue::Unresolved { ref reason, .. } if reason.contains("fade")
    ));
}

#[test]
fn typed_calculation_and_backdrop_blur_parse_bounded_values() {
    assert_eq!(
        typed_value("line-height", "calc(1.5 / 1)"),
        m::StyleValue::Number { value: 1.5 }
    );
    assert_eq!(
        typed_value("backdrop-filter", "blur(16px)"),
        m::StyleValue::Length {
            value: 16.0,
            unit: m::LengthUnit::Px
        }
    );
    assert_eq!(
        typed_value("backdrop-filter", "saturate(180%) blur(20px)"),
        m::StyleValue::Filters {
            operations: vec![
                m::FilterOperation::Saturate { amount: 1.8 },
                m::FilterOperation::Blur {
                    radius: m::LengthSum::px(20.0)
                }
            ]
        }
    );
    assert!(matches!(
        typed_value("backdrop-filter", "url(#noise) blur(2px)"),
        m::StyleValue::Unresolved { .. }
    ));
}

#[test]
fn length_math_functions_become_typed_expressions_without_losing_eager_values() {
    assert_eq!(
        typed_value("width", "calc(10px + 2px)"),
        m::StyleValue::Length {
            value: 12.0,
            unit: m::LengthUnit::Px
        }
    );
    let mixed = typed_value("width", "min(16rem, calc((100vw - 100%) / 2 - 10px))");
    let m::StyleValue::LengthExpression { expression } = mixed else {
        panic!("mixed length math must stay typed: {mixed:?}");
    };
    assert!(matches!(expression, m::LengthExpressionNode::Min { .. }));

    let margin = expand_declaration(
        "margin",
        "calc(100% - 10px) 0",
        false,
        source("margin:calc(100% - 10px) 0"),
    );
    assert!(margin.longhands.iter().any(|longhand| {
        longhand.css_property == "margin-top"
            && matches!(longhand.value, m::StyleValue::LengthExpression { .. })
    }));

    let invalid = typed_value("width", "calc(1px + 2)");
    let m::StyleValue::Unresolved { reason, .. } = invalid else {
        panic!("type-mismatched math must stay unresolved: {invalid:?}");
    };
    assert!(reason.contains("type mismatch"), "{reason}");
    let attr = typed_value("width", "calc(attr(data-width type(<number>)) * 1px)");
    let m::StyleValue::Unresolved { reason, .. } = attr else {
        panic!("attr() math must stay unresolved: {attr:?}");
    };
    assert!(reason.contains("attr()"), "{reason}");
}

#[test]
fn table_layout_and_border_spacing_parse_typed_values() {
    assert_eq!(
        typed_value("table-layout", "fixed"),
        m::StyleValue::Keyword {
            value: "fixed".into()
        }
    );
    let spacing = typed_value("border-spacing", "calc(.25rem * .5) 4px");
    let m::StyleValue::BorderSpacing {
        horizontal,
        vertical,
    } = spacing
    else {
        panic!("border-spacing must be typed: {spacing:?}");
    };
    assert!(
        matches!(
            horizontal,
            m::LengthExpressionNode::Dimension {
                value,
                unit: m::LengthUnit::Rem,
            } if (value - 0.125).abs() < 0.000001
        ),
        "{horizontal:?}"
    );
    assert!(
        matches!(
            vertical,
            m::LengthExpressionNode::Dimension {
                value: 4.0,
                unit: m::LengthUnit::Px,
            }
        ),
        "{vertical:?}"
    );
    let clamped = typed_value("border-spacing", "calc(2px - 5px)");
    assert!(
        matches!(
            clamped,
            m::StyleValue::BorderSpacing {
                horizontal: m::LengthExpressionNode::Dimension {
                    value: 0.0,
                    unit: m::LengthUnit::Px,
                },
                ..
            }
        ),
        "negative calculation must clamp to zero: {clamped:?}"
    );
    let mixed = typed_value("border-spacing", "calc(1em + 2px)");
    assert!(
        matches!(mixed, m::StyleValue::BorderSpacing { .. }),
        "mixed font/absolute math must stay typed: {mixed:?}"
    );
    for invalid in ["10%", "-1px", "1px 2px 3px", "auto"] {
        assert!(
            matches!(
                typed_value("border-spacing", invalid),
                m::StyleValue::Unresolved { .. }
            ),
            "{invalid}"
        );
    }
}

#[test]
fn invalid_overflow_literals_do_not_replace_either_axis() {
    let css = r#".x{overflow:clip scroll;overflow:none;overflow:hidden none!important;
            overflow-x:NONE;overflow-y:auto hidden;overflow:auto scroll hidden;
            overflow-inline:none;overflow-block:none;overflow:inherit visible}
            .y{overflow-x:auto;overflow-y:hidden;overflow:NoNe/**/ !important}"#;
    let file = crate::StylesheetFile::parse("bundle.css", css.to_owned()).expect("css");
    let table = parse_file(&file).model;
    assert_eq!(table.rules.len(), 2, "{:#?}", table.rules);
    for (rule, expected) in table
        .rules
        .iter()
        .zip([["clip", "scroll"], ["auto", "hidden"]])
    {
        let axes: Vec<_> = rule
            .declarations
            .iter()
            .flat_map(|d| &d.longhands)
            .collect();
        assert_eq!(axes.len(), 2, "{axes:#?}");
        for (axis, (name, keyword)) in axes
            .iter()
            .zip(["overflow-x", "overflow-y"].into_iter().zip(expected))
        {
            assert_eq!(axis.css_property, name);
            assert!(matches!(&axis.value, m::StyleValue::Keyword { value } if value == keyword));
        }
    }
}

#[test]
fn overflow_preserves_substitution_and_unfamiliar_values() {
    // Substitution functions, CSS-wide keywords, spec-mandated legacy aliases
    // (css-overflow-3 §3 overlay) and functions outside the grammar data all stay
    // in the cascade: none of them can be proven invalid at parse time.
    for value in [
        "var(--axis, none)",
        "hidden var(--axis)",
        "env(custom, none)",
        "revert-layer",
        "overlay",
    ] {
        let css = format!(".x{{overflow:hidden;overflow:{value}}}");
        let file = crate::StylesheetFile::parse("bundle.css", css).expect("css");
        let table = parse_file(&file).model;
        assert_eq!(table.rules[0].declarations.len(), 2, "{value}");
    }
    // Identifiers and functions outside the property grammar are provably invalid
    // and drop at parse time like a browser drops them. Leniency applies only to
    // productions the grammar data itself cannot resolve, never to input tokens no
    // production mentions.
    for value in ["future-keyword", "future(none)"] {
        let css = format!(".x{{overflow:hidden;overflow:{value}}}");
        let file = crate::StylesheetFile::parse("bundle.css", css).expect("css");
        let table = parse_file(&file).model;
        assert_eq!(table.rules[0].declarations.len(), 1, "{value}");
    }
    assert!(invalid_literal_overflow(
        "overflow-x",
        r"n\6f ne ! IMPORTANT"
    ));
    assert!(!invalid_literal_overflow("--overflow", "none"));
}
