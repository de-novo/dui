//! Unit tests of the declaration parsers.

use super::grid::{grid_preview, grid_tracks};
use super::parse::declaration;
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};

#[test]
fn anchor_functions_reach_insets_and_sizes_as_expressions() {
    for (property, raw) in [
        ("top", "anchor(--a bottom, 7px)"),
        ("left", "calc(anchor(--a right) + 4px)"),
        ("width", "anchor-size(--a width)"),
        ("margin-left", "anchor-size(width)"),
    ] {
        let value = crate::cascade::typed_value(property, raw);
        let V::LengthExpression { expression } = &value else {
            panic!("{property}: {raw} must be an expression, got {value:?}")
        };
        assert!(expression.contains_anchor(), "{property}: {raw}");
    }
}

#[test]
fn scrollbar_width_parses_only_its_keywords() {
    for raw in ["auto", "thin", "NONE"] {
        let Some((props, V::Keyword { value })) = declaration("scrollbar-width", raw) else {
            panic!("scrollbar-width must parse: {raw}")
        };
        assert_eq!(props, vec![P::ScrollbarWidth]);
        assert_eq!(value, raw.to_ascii_lowercase());
    }
    let Some((_, V::Keyword { value })) = declaration("scrollbar-width", "inherit") else {
        panic!("scrollbar-width CSS-wide keyword must parse")
    };
    assert_eq!(value, "inherit");
    for invalid in ["thick", "10px", "auto thin", ""] {
        let Some((props, value)) = declaration("scrollbar-width", invalid) else {
            panic!("invalid scrollbar-width must keep a declaration: {invalid}")
        };
        assert_eq!(props, vec![P::ScrollbarWidth]);
        assert!(
            matches!(value, V::Unresolved { .. }),
            "{invalid}: {value:?}"
        );
    }
}

#[test]
fn scrollbar_color_parses_auto_and_exactly_two_colors() {
    let Some((props, V::Keyword { value })) = declaration("scrollbar-color", "AUTO") else {
        panic!("scrollbar-color auto must parse")
    };
    assert_eq!(props, vec![P::ScrollbarColor]);
    assert_eq!(value, "auto");

    let Some((props, value)) = declaration("scrollbar-color", "rgb(10 20 30 / 50%) #456") else {
        panic!("scrollbar-color pair must keep a declaration")
    };
    assert_eq!(props, vec![P::ScrollbarColor]);
    let V::ScrollbarColor {
        thumb,
        thumb_css,
        track,
        track_css,
    } = value
    else {
        panic!("expected a scrollbar color pair: {value:?}")
    };
    assert_eq!(thumb, "#0a141e80");
    assert_eq!(thumb_css, None);
    assert_eq!(track, "#445566");
    assert_eq!(track_css, None);

    for invalid in [
        "#112233",
        "#112233 #445566 #778899",
        "auto #112233",
        "transparent",
        "",
    ] {
        let Some((props, value)) = declaration("scrollbar-color", invalid) else {
            panic!("invalid scrollbar-color must keep a declaration: {invalid}")
        };
        assert_eq!(props, vec![P::ScrollbarColor]);
        assert!(
            matches!(value, V::Unresolved { .. }),
            "{invalid}: {value:?}"
        );
    }
}

#[test]
fn text_decoration_longhands_parse_spec_values() {
    for keyword in ["solid", "double", "dotted", "dashed", "wavy"] {
        let Some((props, V::Keyword { value })) = declaration("text-decoration-style", keyword)
        else {
            panic!("style must parse: {keyword}")
        };
        assert_eq!(props, vec![P::TextDecorationStyle]);
        assert_eq!(value, keyword);
    }
    let Some((props, V::Color { value, .. })) = declaration("text-decoration-color", "#0080ff")
    else {
        panic!("decoration color must parse")
    };
    assert_eq!(props, vec![P::TextDecorationColor]);
    assert_eq!(value, "#0080ff");
    let Some((_, V::Keyword { value })) = declaration("text-decoration-color", "currentcolor")
    else {
        panic!("currentcolor must stay a keyword before cascade resolution")
    };
    assert_eq!(value, "currentcolor");
    let Some((_, V::Keyword { value })) = declaration("text-decoration-color", "CanvasText") else {
        panic!("a system color must stay a keyword before scheme resolution")
    };
    assert_eq!(value, "canvastext");

    for (raw, expected, unit) in [
        ("2px", 2.0, m::LengthUnit::Px),
        ("-10px", -10.0, m::LengthUnit::Px),
        ("0.125em", 0.125, m::LengthUnit::Em),
        ("12.5%", 12.5, m::LengthUnit::Percent),
        ("-27%", -27.0, m::LengthUnit::Percent),
        ("thin", 1.0, m::LengthUnit::Px),
        ("medium", 3.0, m::LengthUnit::Px),
        ("thick", 5.0, m::LengthUnit::Px),
    ] {
        let Some((
            props,
            V::Length {
                value,
                unit: actual,
            },
        )) = declaration("text-decoration-thickness", raw)
        else {
            panic!("thickness must parse: {raw}")
        };
        assert_eq!(props, vec![P::TextDecorationThickness]);
        assert_eq!((value, actual), (expected, unit), "{raw}");
    }
    let Some((_, V::Length { value, unit })) =
        declaration("text-decoration-thickness", "calc(-2px)")
    else {
        panic!("negative calculated thickness must parse")
    };
    assert_eq!((value, unit), (-2.0, m::LengthUnit::Px));
    for (raw, keyword, reason_part) in [
        ("auto", "auto", "user-agent or font metrics"),
        (
            "from-font",
            "from-font",
            "first-available-font underline metrics",
        ),
    ] {
        let Some((
            _,
            V::Unresolved {
                reason, refinement, ..
            },
        )) = declaration("text-decoration-thickness", raw)
        else {
            panic!("font-dependent thickness must stay unresolved: {raw}")
        };
        assert!(reason.contains(reason_part), "{reason}");
        assert!(
            matches!(refinement.as_deref(), Some(V::Keyword { value }) if value == keyword),
            "{refinement:?}"
        );
    }

    let Some((_, V::Unresolved { reason, .. })) =
        declaration("text-decoration-thickness", "hairline")
    else {
        panic!("hairline thickness must stay unresolved")
    };
    assert!(
        reason.contains("device-pixel"),
        "hairline must name its device-pixel dependency: {reason}"
    );

    let Some((props, V::Length { value, unit })) = declaration("text-underline-offset", "-2px")
    else {
        panic!("underline offset must parse")
    };
    assert_eq!(props, vec![P::TextUnderlineOffset]);
    assert_eq!((value, unit), (-2.0, m::LengthUnit::Px));
    for (raw, expected) in [
        ("auto", "auto"),
        ("under", "under"),
        ("from-font", "from-font"),
        ("left", "left"),
        ("right under", "under right"),
        ("from-font left", "from-font left"),
    ] {
        let Some((props, V::Keyword { value })) = declaration("text-underline-position", raw)
        else {
            panic!("underline position must parse: {raw}")
        };
        assert_eq!(props, vec![P::TextUnderlinePosition]);
        assert_eq!(value, expected, "{raw}");
    }
    for keyword in ["auto", "none", "all"] {
        let Some((props, V::Keyword { value })) = declaration("text-decoration-skip-ink", keyword)
        else {
            panic!("skip ink must parse: {keyword}")
        };
        assert_eq!(props, vec![P::TextDecorationSkipInk]);
        assert_eq!(value, keyword);
    }
}

#[test]
fn scrollbar_gutter_parses_keyword_sets_in_canonical_order() {
    for (raw, expected) in [
        ("auto", "auto"),
        ("stable", "stable"),
        ("stable both-edges", "stable both-edges"),
        ("BOTH-EDGES STABLE", "stable both-edges"),
    ] {
        let Some((props, V::Keyword { value })) = declaration("scrollbar-gutter", raw) else {
            panic!("scrollbar-gutter must parse: {raw}")
        };
        assert_eq!(props, vec![P::ScrollbarGutter]);
        assert_eq!(value, expected, "{raw}");
    }
    for invalid in [
        "both-edges",
        "stable stable",
        "auto stable",
        "stable both-edges both-edges",
        "",
    ] {
        let Some((props, value)) = declaration("scrollbar-gutter", invalid) else {
            panic!("invalid scrollbar-gutter must keep a declaration: {invalid}")
        };
        assert_eq!(props, vec![P::ScrollbarGutter]);
        assert!(
            matches!(value, V::Unresolved { .. }),
            "{invalid}: {value:?}"
        );
    }
}

#[test]
fn text_decoration_line_combinations_canonicalize_and_ua_lines_stay_unresolved() {
    for (raw, expected) in [
        ("underline", "underline"),
        ("overline underline", "underline overline"),
        (
            "line-through overline underline",
            "underline overline line-through",
        ),
    ] {
        let Some((props, V::Keyword { value })) = declaration("text-decoration-line", raw) else {
            panic!("line must parse: {raw}")
        };
        assert_eq!(props, vec![P::TextDecorationLine]);
        assert_eq!(value, expected, "{raw}");
    }
    for (raw, reason_part) in [
        ("blink", "blink is deprecated"),
        ("underline blink", "blink is deprecated"),
        ("spelling-error", "user-agent-defined appearance"),
        ("grammar-error", "user-agent-defined appearance"),
    ] {
        let Some((_, V::Unresolved { reason, .. })) = declaration("text-decoration-line", raw)
        else {
            panic!("line must stay unresolved: {raw}")
        };
        assert!(reason.contains(reason_part), "{raw}: {reason}");
    }
    for raw in [
        "underline underline",
        "none underline",
        "spelling-error underline",
        "center",
    ] {
        let Some((_, value)) = declaration("text-decoration-line", raw) else {
            panic!("invalid line must keep a declaration: {raw}")
        };
        assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
    }
}

#[test]
fn explicit_grid_tracks_add_up_lengths() {
    for axis in ["grid-template-columns", "grid-template-rows"] {
        let actual = declaration(axis, "calc(1rem + .5rem) 1fr 3rem");
        assert!(actual.is_some());
        assert_eq!(actual, declaration(axis, "1.5rem 1fr 3rem"));
        assert_eq!(
            declaration(axis, "repeat(2, minmax(calc(24px - 2px), 1fr))"),
            declaration(axis, "minmax(22px, 1fr) minmax(22px, 1fr)")
        );
        for raw in [
            "calc(0 + 4px)",
            "calc(1rem+.5rem)",
            "calc(1rem + NaNpx)",
            "calc(var(--width) + .5rem)",
            "calc(3rem + )",
        ] {
            assert!(declaration(axis, raw).is_none(), "{raw}");
        }
        let length = |value, unit| m::Length { value, unit };
        let Some((_, V::Tracks { tracks })) = declaration(axis, "calc(50% - 1px) calc(1rem + 4px)")
        else {
            panic!("tracks of two units: {axis}")
        };
        assert_eq!(
            tracks,
            [
                [
                    length(50.0, m::LengthUnit::Percent),
                    length(-1.0, m::LengthUnit::Px),
                ],
                [
                    length(1.0, m::LengthUnit::Rem),
                    length(4.0, m::LengthUnit::Px),
                ],
            ]
            .map(|terms| m::GridTrack::Length(m::LengthSum::of(terms)))
        );
    }
}

#[test]
fn preview_preserves_known_tracks_without_guessing_variable_arity() {
    let css = "grid-template-columns:1fr var(--size, auto) 1fr;";
    let expected = grid_tracks("1fr auto 1fr");
    assert_eq!(grid_preview(css, "1fr minmax(NaNpx, NaNpx) 1fr"), expected);
    assert_eq!(grid_preview(css, "1fr 50px 1fr"), None);
    assert_eq!(grid_preview(css, "1fr NaNpx 2fr 1fr"), None);
    assert_eq!(grid_preview(css, "1fr var(--NaNpx) 1fr"), None);
    assert_eq!(
        grid_preview("grid-template-columns:1fr var(--x)", "1fr NaNpx"),
        None
    );
    let raw = "calc(var(--icon) + .5rem) 1fr 2rem";
    assert_eq!(
        grid_preview(&format!("grid-template-columns:{raw}"), raw),
        grid_tracks("auto 1fr 2rem")
    );
}

#[test]
fn aspect_ratio_parses_positive_ratio_forms() {
    for raw in ["1280 / 800", "1.6", "auto 1280/800"] {
        let Some((props, V::Number { value })) = declaration("aspect-ratio", raw) else {
            panic!("aspect ratio must parse: {raw}")
        };
        assert_eq!(props, vec![P::AspectRatio]);
        assert!((value - 1.6).abs() < 0.000001);
    }
    let Some((_, V::Keyword { value })) = declaration("aspect-ratio", "auto") else {
        panic!("auto must remain the initial keyword")
    };
    assert_eq!(value, "auto");
    for invalid in ["0", "1 / 0", "auto auto", "1 /"] {
        let Some((_, value)) = declaration("aspect-ratio", invalid) else {
            panic!("invalid aspect ratio must keep a declaration: {invalid}")
        };
        assert!(
            matches!(value, V::Unresolved { .. }),
            "{invalid}: {value:?}"
        );
    }
}

#[test]
fn object_fit_parses_its_closed_keyword_set() {
    for raw in ["fill", "contain", "cover", "none", "SCALE-DOWN"] {
        let Some((props, V::Keyword { value })) = declaration("object-fit", raw) else {
            panic!("object-fit must parse: {raw}")
        };
        assert_eq!(props, vec![P::ReplacedContentFit]);
        assert_eq!(value, raw.to_ascii_lowercase());
    }
    let Some((_, V::Keyword { value })) = declaration("object-fit", "inherit") else {
        panic!("CSS-wide keyword must stay generic")
    };
    assert_eq!(value, "inherit");
    for raw in ["scaleDown", "auto", "fill fill", "var(--fit)", ""] {
        let Some((props, value)) = declaration("object-fit", raw) else {
            panic!("object-fit must keep a declaration: {raw}")
        };
        assert_eq!(props, vec![P::ReplacedContentFit]);
        assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
    }
}

#[test]
fn object_position_parses_spec_position_forms() {
    let cases = [
        ("center", (0.5, None, 0.5, None)),
        ("top", (0.5, None, 0.0, None)),
        ("25% 75%", (0.25, None, 0.75, None)),
        ("bottom right", (1.0, None, 1.0, None)),
        ("10px 20px", (0.0, Some(10.0), 0.0, Some(20.0))),
        (
            "right 10px bottom 20px",
            (1.0, Some(-10.0), 1.0, Some(-20.0)),
        ),
        (
            "bottom 20px right 10px",
            (1.0, Some(-10.0), 1.0, Some(-20.0)),
        ),
    ];
    for (raw, (x_alignment, x_offset, y_alignment, y_offset)) in cases {
        let Some((props, V::Position { x, y })) = declaration("object-position", raw) else {
            panic!("object-position must parse: {raw}")
        };
        assert_eq!(props, vec![P::ReplacedContentPosition]);
        assert_eq!(x.alignment, x_alignment, "{raw}");
        assert_eq!(x.offset, x_offset.map(m::LengthSum::px), "{raw}");
        assert_eq!(y.alignment, y_alignment, "{raw}");
        assert_eq!(y.offset, y_offset.map(m::LengthSum::px), "{raw}");
    }
    for raw in [
        "top 20px",
        "left 10px top",
        "left 10px top 20px bottom",
        "left 10px bottom 20px right",
        "var(--position)",
        "",
    ] {
        let Some((props, value)) = declaration("object-position", raw) else {
            panic!("object-position must keep a declaration: {raw}")
        };
        assert_eq!(props, vec![P::ReplacedContentPosition]);
        assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
    }
}

#[test]
fn display_parses_and_canonicalizes_css_display_3_keywords() {
    for (raw, expected) in [
        ("block", "block"),
        ("block flow", "block"),
        ("flow", "block"),
        ("flow-root", "flow-root"),
        ("block flow-root", "flow-root"),
        ("inline", "inline"),
        ("inline flow", "inline"),
        ("inline-block", "inline-block"),
        ("inline flow-root", "inline-block"),
        ("run-in flow", "run-in"),
        ("flex", "flex"),
        ("block flex", "flex"),
        ("inline flex", "inline-flex"),
        ("grid", "grid"),
        ("block grid", "grid"),
        ("INLINE GRID", "inline-grid"),
        ("inline/**/flex", "inline-flex"),
        ("-webkit-flex", "flex"),
        ("-webkit-inline-flex", "inline-flex"),
        ("table", "table"),
        ("inline table", "inline-table"),
        ("ruby", "ruby"),
        ("inline ruby", "ruby"),
        ("run-in flex", "run-in flex"),
        ("table-row", "table-row"),
        ("contents", "contents"),
        ("none", "none"),
        ("list-item", "list-item"),
        ("block flow list-item", "list-item"),
        ("inline list-item", "inline list-item"),
        ("flow-root list-item", "flow-root list-item"),
        ("run-in flow-root list-item", "run-in flow-root list-item"),
    ] {
        let Some((props, V::Keyword { value })) = declaration("display", raw) else {
            panic!("display must parse: {raw}")
        };
        assert_eq!(props, vec![P::Display], "{raw}");
        assert_eq!(value, expected, "{raw}");
    }
    let Some((_, V::Keyword { value })) = declaration("display", "inherit") else {
        panic!("display CSS-wide keyword must stay generic")
    };
    assert_eq!(value, "inherit");
}

#[test]
fn display_leaves_non_grammar_values_unresolved() {
    for raw in [
        "block inline",
        "bl/**/ock",
        "flex grid",
        "block flex grid",
        "list-item flex",
        "list-item list-item",
        "inline-block flex",
        "-webkit-box",
        "var(--display)",
        "",
    ] {
        let Some((props, value)) = declaration("display", raw) else {
            panic!("display must keep a declaration: {raw}")
        };
        assert_eq!(props, vec![P::Display], "{raw}");
        assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
    }
}

#[test]
fn list_style_image_parses_none_urls_and_gradients() {
    let Some((props, V::Keyword { value })) = declaration("list-style-image", "none") else {
        panic!("none must parse")
    };
    assert_eq!(props, vec![P::ListStyleImage]);
    assert_eq!(value, "none");
    for raw in [
        "url(marker.png)",
        "url('markers/dot.svg')",
        "linear-gradient(#ff0000, #0000ff)",
    ] {
        let Some((props, V::Image { paint, .. })) = declaration("list-style-image", raw) else {
            panic!("image must parse: {raw}")
        };
        assert_eq!(props, vec![P::ListStyleImage]);
        assert!(!matches!(paint, m::FillPaint::Solid { .. }), "{raw}");
    }
    for raw in ["image-set(url(a.png) 1x)", "var(--marker)", ""] {
        let Some((_, value)) = declaration("list-style-image", raw) else {
            panic!("unsupported image must keep a declaration: {raw}")
        };
        assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
    }
}

#[test]
fn list_style_position_parses_only_its_keywords() {
    for raw in ["inside", "OUTSIDE"] {
        let Some((props, V::Keyword { value })) = declaration("list-style-position", raw) else {
            panic!("position must parse: {raw}")
        };
        assert_eq!(props, vec![P::ListStylePosition]);
        assert!(matches!(value.as_str(), "inside" | "outside"), "{raw}");
    }
    let Some((_, value)) = declaration("list-style-position", "center") else {
        panic!("invalid position must keep a declaration")
    };
    assert!(matches!(value, V::Unresolved { .. }));
}

#[test]
fn stacking_values_are_typed() {
    for (raw, expected) in [("0", 0.0), ("-1", -1.0), (" 7 ", 7.0)] {
        assert_eq!(
            declaration("z-index", raw),
            Some((vec![P::ZIndex], V::Number { value: expected }))
        );
    }
    for raw in ["auto", "isolate"] {
        assert_eq!(
            declaration("isolation", raw),
            Some((vec![P::Isolation], V::Keyword { value: raw.into() }))
        );
    }
}

#[test]
fn visibility_parses_css_keywords_and_leaves_invalid_values_unresolved() {
    for raw in ["visible", "hidden", "collapse", "HIDDEN"] {
        let Some((props, V::Keyword { value })) = declaration("visibility", raw) else {
            panic!("visibility must parse: {raw}");
        };
        assert_eq!(props, vec![P::Visibility]);
        assert_eq!(value, raw.to_ascii_lowercase());
    }
    for invalid in ["none", "0", "visible hidden"] {
        let Some((props, value)) = declaration("visibility", invalid) else {
            panic!("invalid visibility must keep a declaration: {invalid}");
        };
        assert_eq!(props, vec![P::Visibility]);
        assert!(
            matches!(value, V::Unresolved { .. }),
            "{invalid}: {value:?}"
        );
    }
}

#[test]
fn scale_parses_numbers_percentages_and_calc() {
    let scale = |raw: &str| {
        let Some((props, V::Transforms { operations })) = declaration("scale", raw) else {
            panic!("scale must parse: {raw}")
        };
        assert_eq!(props, vec![P::Transform]);
        let [m::TransformOperation::Scale(operation)] = operations.as_slice() else {
            panic!("expected one scale operation for {raw}: {operations:?}")
        };
        (operation.scale.x, operation.scale.y)
    };
    assert_eq!(scale("2"), (2.0, 2.0));
    assert_eq!(scale("2 3"), (2.0, 3.0));
    assert_eq!(scale("50%"), (0.5, 0.5));
    assert_eq!(scale("100% 25%"), (1.0, 0.25));
    assert_eq!(
        scale("2 3 1"),
        (2.0, 3.0),
        "an exact z of 1 is two-dimensional"
    );
    assert_eq!(scale("2 3 100%"), (2.0, 3.0));
    assert_eq!(scale("calc(.25 * 4)"), (1.0, 1.0));
    assert_eq!(scale("calc(100% / 2)"), (0.5, 0.5));
    assert_eq!(scale("-1"), (-1.0, -1.0), "negative scale mirrors");
}

#[test]
fn scale_leaves_invalid_values_unresolved() {
    for raw in ["none", "2 3 4 5", "abc", "2px", ""] {
        let Some((props, value)) = declaration("scale", raw) else {
            panic!("scale must keep a declaration: {raw}")
        };
        assert_eq!(props, vec![P::Transform]);
        assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
    }
    let Some((_, V::Transforms { operations })) = declaration("scale", "2 3 0.5") else {
        panic!("a 3D scale parses")
    };
    let [m::TransformOperation::Scale(operation)] = operations.as_slice() else {
        panic!("expected one scale operation: {operations:?}")
    };
    assert_eq!(operation.scale.z, Some(0.5));
}

#[test]
fn rotate_parses_2d_angles_z_axis_and_calc() {
    let rotate = |raw: &str| {
        let Some((props, V::Transforms { operations })) = declaration("rotate", raw) else {
            panic!("rotate must parse: {raw}")
        };
        assert_eq!(props, vec![P::Transform]);
        let [m::TransformOperation::Rotate(operation)] = operations.as_slice() else {
            panic!("expected one rotate operation for {raw}: {operations:?}")
        };
        operation.rotate.degrees
    };
    assert_eq!(rotate("0deg"), 0.0);
    assert_eq!(rotate("-90deg"), -90.0);
    assert_eq!(rotate("0.25turn"), 90.0);
    assert_eq!(rotate("100grad"), 90.0);
    assert!((rotate("3.141592653589793rad") - 180.0).abs() < 1e-9);
    assert_eq!(rotate("z 45deg"), 45.0);
    assert_eq!(rotate("45deg z"), 45.0);
    assert_eq!(rotate("0 0 1 30deg"), 30.0);
    assert_eq!(rotate("0 0 -2 30deg"), -30.0);
    assert_eq!(rotate("calc(90deg * -1)"), -90.0);
    assert_eq!(rotate("calc(0.25turn + 45deg)"), 135.0);
}

#[test]
fn rotate_leaves_none_and_invalid_values_unresolved() {
    for raw in ["none", "0", "45px", "abc", ""] {
        let Some((props, value)) = declaration("rotate", raw) else {
            panic!("rotate must keep a declaration: {raw}")
        };
        assert_eq!(props, vec![P::Transform]);
        assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
    }
    for raw in ["x 45deg", "y 45deg", "1 0 0 45deg"] {
        let Some((_, V::Transforms { operations })) = declaration("rotate", raw) else {
            panic!("a 3D rotation parses: {raw}")
        };
        assert!(
            matches!(operations.as_slice(), [m::TransformOperation::Rotate3d(_)]),
            "{raw}: {operations:?}"
        );
    }
}

#[test]
fn translate_and_transform_evaluate_length_math_functions() {
    let calc = "calc(calc(1 / 2 * 100%) * -1)";
    for property in ["translate", "transform"] {
        let raw = if property == "translate" {
            format!("{calc} {calc}")
        } else {
            format!("translate({calc}, {calc})")
        };
        let Some((_, V::Transforms { operations })) = declaration(property, &raw) else {
            panic!("{property} must evaluate calc lengths: {raw}")
        };
        let [m::TransformOperation::Translate(translate)] = operations.as_slice() else {
            panic!("expected one translate operation for {property}: {operations:?}")
        };
        assert_eq!(translate.translate.x.value, -50.0);
        assert_eq!(translate.translate.x.unit, m::LengthUnit::Percent);
        assert_eq!(translate.translate.y.value, -50.0);
        assert_eq!(translate.translate.y.unit, m::LengthUnit::Percent);
    }

    let Some((_, V::Transforms { operations })) = declaration("translate", "0 calc(.25rem * -52)")
    else {
        panic!("translate must evaluate number and length products")
    };
    let [m::TransformOperation::Translate(translate)] = operations.as_slice() else {
        panic!("expected one translate operation: {operations:?}")
    };
    assert_eq!(translate.translate.y.value, -13.0);
    assert_eq!(translate.translate.y.unit, m::LengthUnit::Rem);
}

#[test]
fn word_spacing_keeps_normal_signed_lengths_and_percentages() {
    for raw in ["normal", "NORMAL"] {
        assert!(
            matches!(declaration("word-spacing",raw), Some((props,V::Keyword {value})) if props == [P::WordSpacing] && value == "normal")
        );
    }
    for (raw, expected) in [("0", 0.), ("-3px", -3.), ("calc(2px + 1px)", 3.)] {
        assert!(
            matches!(declaration("word-spacing",raw), Some((props,V::Length {value,unit:m::LengthUnit::Px})) if props == [P::WordSpacing] && value == expected)
        );
    }
    // CSS Text 4 §7.2: percentages are of the font size.
    assert!(
        matches!(declaration("word-spacing","30%"), Some((props,V::Length {value,unit:m::LengthUnit::Percent})) if props == [P::WordSpacing] && value == 30.)
    );
    assert!(
        matches!(declaration("word-spacing","calc(1px + 5%)"), Some((props,V::LengthExpression {..})) if props == [P::WordSpacing])
    );
    assert!(
        matches!(declaration("word-spacing","invalid"), Some((props,V::Unresolved {..})) if props == [P::WordSpacing])
    );
}

#[test]
fn text_indent_parses_lengths_percentages_and_calc() {
    let Some((props, V::Length { value, unit })) = declaration("text-indent", "2.5em") else {
        panic!("text-indent length must parse");
    };
    assert_eq!(props, vec![P::TextIndent]);
    assert!((value - 2.5).abs() < 0.000001);
    assert_eq!(unit, m::LengthUnit::Em);

    let Some((_, V::Length { value, unit })) = declaration("text-indent", "-20%") else {
        panic!("text-indent percentage must parse");
    };
    assert!((value + 20.0).abs() < 0.000001);
    assert_eq!(unit, m::LengthUnit::Percent);

    let Some((_, V::Length { value, unit })) = declaration("text-indent", "calc(2ch + 1ch)") else {
        panic!("text-indent commensurate calc must parse");
    };
    assert!((value - 3.0).abs() < 0.000001);
    assert_eq!(unit, m::LengthUnit::Ch);

    let Some((_, V::Keyword { value })) = declaration("text-indent", "inherit") else {
        panic!("text-indent CSS-wide keyword must parse");
    };
    assert_eq!(value, "inherit");
}

#[test]
fn text_indent_leaves_line_selection_modifiers_and_invalid_values_unresolved() {
    for raw in [
        "2em hanging",
        "each-line 10px",
        "hanging each-line 0",
        "2em 3em",
        "hanging",
        "",
    ] {
        let Some((props, value)) = declaration("text-indent", raw) else {
            panic!("text-indent must keep a declaration: {raw}");
        };
        assert_eq!(props, vec![P::TextIndent]);
        assert!(matches!(value, V::Unresolved { .. }), "{raw}: {value:?}");
    }
    let Some((props, value)) = declaration("text-indent", "calc(1px + 1%)") else {
        panic!("text-indent must keep a percentage calculation");
    };
    assert_eq!(props, vec![P::TextIndent]);
    assert!(
        matches!(value, V::LengthExpression { .. }),
        "calc(1px + 1%): {value:?}"
    );
}

#[test]
fn tab_size_parses_non_negative_numbers_and_lengths() {
    let Some((props, V::Number { value })) = declaration("tab-size", "4") else {
        panic!("tab-size number must parse");
    };
    assert_eq!(props, vec![P::TabSize]);
    assert!((value - 4.0).abs() < 0.000001);

    let Some((props, V::Length { value, unit })) = declaration("tab-size", "16px") else {
        panic!("tab-size length must parse");
    };
    assert_eq!(props, vec![P::TabSize]);
    assert!((value - 16.0).abs() < 0.000001);
    assert_eq!(unit, m::LengthUnit::Px);

    for invalid in ["-2", "50%", "auto"] {
        let Some((props, value)) = declaration("tab-size", invalid) else {
            panic!("invalid tab-size must keep a declaration: {invalid}");
        };
        assert_eq!(props, vec![P::TabSize]);
        assert!(
            matches!(value, V::Unresolved { .. }),
            "{invalid}: {value:?}"
        );
    }
}

#[test]
fn zoom_parses_numbers_percentages_calc_and_legacy_normal() {
    for (raw, expected) in [
        ("2", 2.0),
        ("50%", 0.5),
        ("150%", 1.5),
        ("calc(1 - 0.5)", 0.5),
        ("CALC(1 - 0.5)", 0.5),
        ("Min(200%, 150%)", 1.5),
        ("MAX(1, 1.5)", 1.5),
        ("Clamp(0.5, 1.25, 2)", 1.25),
        ("calc(100% - 50%)", 0.5),
        ("calc(50% * 2)", 1.0),
        ("normal", 1.0),
        ("0", 1.0),
        ("0%", 1.0),
        ("-0", 1.0),
        ("-0%", 1.0),
    ] {
        let Some((props, V::Number { value })) = declaration("zoom", raw) else {
            panic!("zoom must parse as a number: {raw}");
        };
        assert_eq!(props, vec![P::Zoom]);
        assert!((value - expected).abs() < 0.000001, "{raw}: {value}");
    }
    let Some((_, V::Keyword { value })) = declaration("zoom", "inherit") else {
        panic!("zoom CSS-wide keyword must parse");
    };
    assert_eq!(value, "inherit");
}

#[test]
fn zoom_leaves_reset_negative_and_non_numeric_values_unresolved() {
    for (raw, reason) in [
        ("reset", "standardized"),
        ("RESET", "standardized"),
        ("-1", "Negative"),
        ("CALC(-1)", "Negative"),
        ("calc(1px)", "Unsupported"),
        ("CALC(1px)", "Unsupported"),
        ("auto", "Unsupported"),
        ("", "Unsupported"),
    ] {
        let Some((props, value)) = declaration("zoom", raw) else {
            panic!("zoom must keep a declaration: {raw}");
        };
        assert_eq!(props, vec![P::Zoom]);
        let V::Unresolved { reason: actual, .. } = value else {
            panic!("{raw}: expected unresolved, got {value:?}");
        };
        assert!(actual.contains(reason), "{raw}: {actual}");
    }
}

#[test]
fn auto_fit_minimum_preserves_token_boundaries_and_nonnegative_breadths() {
    let name = "grid-template-columns";
    let (_, value) =
        declaration(name, "repeat( auto-fit , minmax( 10% , 1fr ) )").expect("auto-fit");
    assert_eq!(
        crate::properties::projected(name, &value),
        vec![P::GridColumnMinimum]
    );
    for bad in [
        "repeat(auto- fit,minmax(24px,1fr))",
        "repeat(auto-fit,minmax(2 4px,1fr))",
        "repeat(auto-fit,minmax(-24px,1fr))",
        "repeat(auto-fit,minmax(24px,1 fr))",
        "repeat(auto-fit,minmax(24px,1fr), 1fr)",
    ] {
        assert!(declaration(name, bad).is_none(), "{bad}");
    }
    let unknown = V::Unresolved {
        text: "var(--cols)".into(),
        reason: "unknown tracks".into(),
        refinement: None,
    };
    assert_eq!(
        crate::properties::projected(name, &unknown),
        vec![P::GridTemplateColumns, P::GridColumnMinimum]
    );
}

#[test]
fn bare_minmax_grid_columns_are_public_tracks_before_auto_fit_projection() {
    let Some((props, V::Tracks { tracks })) = declaration("grid-template-columns", "minmax(0,1fr)")
    else {
        panic!("bare minmax column list must parse as public tracks");
    };
    assert_eq!(props, vec![P::GridTemplateColumns]);
    assert_eq!(tracks.len(), 1);

    let Some((props, value)) =
        declaration("grid-template-columns", "repeat(auto-fit,minmax(92px,1fr))")
    else {
        panic!("auto-fit minimum projection must keep a declaration");
    };
    assert_eq!(props, vec![P::GridColumnMinimum]);
    assert!(!matches!(value, V::Tracks { .. }));
}

#[test]
fn font_feature_settings_parse_tags_values_and_duplicate_precedence() {
    let Some((props, V::FontFeatures { settings })) = declaration(
        "font-feature-settings",
        "\"tnum\" 1, 'liga' off, \"tnum\" 0",
    ) else {
        panic!("font-feature-settings must parse");
    };
    assert_eq!(props, vec![P::FontFeatures]);
    assert_eq!(settings.len(), 2);
    assert_eq!(settings[0].tag, "liga");
    assert_eq!(settings[0].value, 0);
    assert_eq!(settings[1].tag, "tnum");
    assert_eq!(settings[1].value, 0);
    assert!(matches!(
        declaration("font-feature-settings", "normal").expect("normal").1,
        V::Keyword { ref value } if value == "normal"
    ));
    for invalid in ["tnum", "\"tnum\" -1", "\"tnum\" 1 2", "\"toolong\""] {
        assert!(
            matches!(
                declaration("font-feature-settings", invalid)
                    .expect("kept")
                    .1,
                V::Unresolved { .. }
            ),
            "{invalid}"
        );
    }
}

#[test]
fn font_variation_settings_parse_finite_axis_values() {
    let Some((props, V::FontVariationAxes { axes })) = declaration(
        "font-variation-settings",
        "\"wght\" 700, \"slnt\" calc(1 - 13)",
    ) else {
        panic!("font-variation-settings must parse");
    };
    assert_eq!(props, vec![P::FontVariationAxes]);
    assert_eq!(axes.len(), 2);
    assert_eq!(axes[0].tag, "slnt");
    assert!((axes[0].value + 12.0).abs() < 0.000001);
    assert_eq!(axes[1].tag, "wght");
    assert!((axes[1].value - 700.0).abs() < 0.000001);
    assert!(
        axes.iter()
            .all(|axis| axis.origin == m::FontVariationAxisOrigin::Explicit)
    );
}

#[test]
fn font_variant_numeric_and_ligatures_map_spec_feature_tags() {
    let Some((_, V::FontFeatures { settings })) =
        declaration("font-variant-numeric", "tabular-nums slashed-zero")
    else {
        panic!("font-variant-numeric must parse");
    };
    assert_eq!(
        settings
            .iter()
            .map(|setting| (setting.tag.as_str(), setting.value))
            .collect::<Vec<_>>(),
        vec![("tnum", 1), ("zero", 1)]
    );
    assert!(matches!(
        declaration("font-variant-numeric", "tabular-nums proportional-nums")
            .expect("kept")
            .1,
        V::Unresolved { .. }
    ));

    let Some((_, V::FontFeatures { settings })) =
        declaration("font-variant-ligatures", "no-common-ligatures contextual")
    else {
        panic!("font-variant-ligatures must parse");
    };
    assert_eq!(
        settings
            .iter()
            .map(|setting| (setting.tag.as_str(), setting.value))
            .collect::<Vec<_>>(),
        vec![("calt", 1), ("clig", 0), ("liga", 0)]
    );
    let Some((_, V::FontFeatures { settings })) = declaration("font-variant-ligatures", "none")
    else {
        panic!("none must parse");
    };
    assert!(
        settings
            .iter()
            .any(|setting| setting.tag == "liga" && setting.value == 0)
    );
}

#[test]
fn font_variant_caps_position_east_asian_and_width_map_feature_inputs() {
    for (property, raw, expected) in [
        (
            "font-variant-caps",
            "all-small-caps",
            vec![("c2sc", 1), ("smcp", 1)],
        ),
        ("font-variant-position", "super", vec![("sups", 1)]),
        (
            "font-variant-east-asian",
            "ruby full-width",
            vec![("fwid", 1), ("ruby", 1)],
        ),
    ] {
        let Some((_, V::FontFeatures { settings })) = declaration(property, raw) else {
            panic!("{property} must parse");
        };
        assert_eq!(
            settings
                .iter()
                .map(|setting| (setting.tag.as_str(), setting.value))
                .collect::<Vec<_>>(),
            expected,
            "{property}: {raw}"
        );
    }
    let Some((_, V::FontVariationAxes { axes })) = declaration("font-stretch", "condensed") else {
        panic!("font-stretch alias must parse");
    };
    assert_eq!(axes.len(), 1);
    assert_eq!(axes[0].tag, "wdth");
    assert!((axes[0].value - 75.0).abs() < 0.000001);
}
