//! Media queries, device facts and colour schemes.

use crate::cascade::evidence::Tri;
use crate::cascade::media::media_state;

#[test]
fn screen_negation_requires_a_complete_type_or_single_width_feature() {
    let evaluate = |query: &str, width: Option<f64>| {
        let viewport = width.map(|width| crate::options::Viewport {
            width,
            height: None,
            initial_font_size: 20.0,
            color_scheme: None,
            media: crate::options::MediaEnvironment::default(),
        });
        media_state(&dui_css::cascade::media_condition(query), viewport, None).0
    };
    assert_eq!(evaluate("not PRINT", None), Tri::Yes);
    assert_eq!(evaluate("not screen", None), Tri::No);
    assert_eq!(evaluate("not all", None), Tri::No);
    let min = "not all and (min-width:48rem)";
    let max = "not all and (max-width: 960px)";
    for (w, lower, upper) in [
        (959.0, Tri::Yes, Tri::No),
        (960.0, Tri::No, Tri::No),
        (961.0, Tri::No, Tri::Yes),
    ] {
        assert_eq!(evaluate(min, Some(w)), lower);
        assert_eq!(evaluate(max, Some(w)), upper);
    }
    assert_eq!(evaluate(min, None), Tri::Maybe);
    for query in [
        "not print and (hover)",
        "not all and (min-width:48rem) and (hover)",
        "not all and (min-width:48 rem)",
        "not all and (min-width:NaNpx)",
        "not all and (min-width:calc(10px + 1em))",
    ] {
        assert_eq!(evaluate(query, Some(390.0)), Tri::Maybe, "{query}");
    }
}

#[test]
fn flat_media_lists_evaluate_whole_screen_conjunctions() {
    let matches = |query: &str, width| {
        let condition = dui_css::cascade::media_condition(query);
        let viewport = crate::options::Viewport {
            width,
            height: Some(840.),
            initial_font_size: 16.,
            color_scheme: None,
            media: Default::default(),
        };
        media_state(&condition, Some(viewport), None).0
    };
    let list = "ONLY screen and (min-width: 40em) and (max-width: 61em), (max-width: 500px)";
    assert_eq!(matches(list, 390.), Tri::Yes);
    assert_eq!(matches(list, 580.), Tri::No);
    assert_eq!(matches(list, 640.), Tri::Yes);
    assert_eq!(matches(list, 976.), Tri::Yes);
    assert_eq!(matches(list, 1240.), Tri::No);
    assert_eq!(
        matches(
            "(min-width: 900px) and (min-width: 400px), (max-width: 200px)",
            600.
        ),
        Tri::No
    );
    for query in [
        "(min-width: 100px), (width: min(20px,30px))",
        "screen and (max-width: 700px) and bad, (max-width: 400px)",
        "(max-width: 200px), (unknown-feature: fast)",
        "(max-width: 700px),",
    ] {
        assert_eq!(matches(query, 600.), Tri::Maybe, "{query}");
    }
}

#[test]
fn media_preference_is_separate_from_document_scheme_and_unknown_logic() {
    use dui_core::source_model::ColorScheme::{Dark, Light};
    let mut viewport = crate::options::Viewport {
        width: 390.,
        height: Some(844.),
        initial_font_size: 16.,
        color_scheme: None,
        media: Default::default(),
    };
    let query = |text: &str| dui_css::cascade::media_condition(text);
    let dark = query("(prefers-color-scheme:dark)");
    assert_eq!(media_state(&dark, Some(viewport), None).0, Tri::Maybe);
    viewport.media.prefers_color_scheme = Some(Light);
    assert_eq!(media_state(&dark, Some(viewport), Some(Dark)).0, Tri::No);
    assert_eq!(
        media_state(
            &query("not (prefers-color-scheme:dark)"),
            Some(viewport),
            Some(Dark)
        )
        .0,
        Tri::Yes
    );
    viewport.media.prefers_color_scheme = Some(Dark);
    assert_eq!(media_state(&dark, Some(viewport), Some(Light)).0, Tri::Yes);
    assert_eq!(
        media_state(
            &query("(prefers-color-scheme:dark) and (unknown-feature:1)"),
            Some(viewport),
            None
        )
        .0,
        Tri::Maybe
    );
    for text in [
        "(prefers-color-scheme:light) and (prefers-color-scheme:dark)",
        "(prefers-color-scheme:dark) and (prefers-color-scheme:light)",
    ] {
        assert_ne!(media_state(&query(text), Some(viewport), None).0, Tri::Yes);
    }
}

#[test]
fn flat_media_list_matches_either_axis_and_retains_missing_evidence() {
    let query = dui_css::cascade::media_condition("(max-height: 500px),(max-width: 320px)");
    let mut viewport = crate::options::Viewport {
        width: 1440.0,
        height: Some(920.0),
        initial_font_size: 16.0,
        color_scheme: None,
        media: crate::options::MediaEnvironment::default(),
    };
    assert_eq!(media_state(&query, Some(viewport), None).0, Tri::No);
    viewport.width = 390.0;
    assert_eq!(media_state(&query, Some(viewport), None).0, Tri::No);
    viewport.height = Some(500.0);
    assert_eq!(media_state(&query, Some(viewport), None).0, Tri::Yes);
    viewport.height = None;
    assert_eq!(media_state(&query, Some(viewport), None).0, Tri::Maybe);
    viewport.width = 320.0;
    assert_eq!(media_state(&query, Some(viewport), None).0, Tri::Yes);
    let nested = dui_css::cascade::media_condition("(width: min(20px,30px)),(hover)");
    assert_eq!(media_state(&nested, Some(viewport), None).0, Tri::Maybe);
}

#[test]
fn device_media_needs_screen_evidence_and_keeps_viewport_separate() {
    let mut viewport = crate::options::Viewport {
        width: 390.0,
        height: Some(844.0),
        initial_font_size: 16.0,
        color_scheme: None,
        media: crate::options::MediaEnvironment::default(),
    };
    let evaluate =
        |query, v| media_state(&dui_css::cascade::media_condition(query), Some(v), None).0;
    let query = "screen and (min-device-width: 1921px)";
    assert_eq!(evaluate(query, viewport), Tri::Maybe);
    viewport.media.screen_size = Some((1921, 1080));
    for (query, expected) in [
        (query, Tri::Yes),
        ("(max-device-width:1920.5px)", Tri::No),
        ("(device-height:1080px) and (max-width:390px)", Tri::Yes),
        ("(min-device-height:1081px)", Tri::No),
        ("(width:1921px)", Tri::No),
        ("(device-width:1921px) and (unknown:1)", Tri::Maybe),
        ("(device-height:50vh)", Tri::Maybe),
        ("(device-width:1.2.3px)", Tri::Maybe),
        ("not (device-width:1921px)", Tri::Maybe),
        ("(max-device-height:1079px),(device-width:1921px)", Tri::Yes),
    ] {
        assert_eq!(evaluate(query, viewport), expected, "{query}");
    }
}

#[test]
fn desktop_media_baseline_decides_height_and_user_device_features() {
    let condition = dui_core::source_model::BuiltCssMediaCondition {
        query: "(height<=480px) and (hover:hover) and (pointer:fine) and (prefers-reduced-motion:no-preference)".into(),
        min_width: None,
        max_width: None,
        min_height: None,
        max_height: Some(dui_core::source_model::Length {
            value: 480.0,
            unit: dui_core::source_model::LengthUnit::Px,
        }),
        color_scheme: None,
        hover: Some(dui_core::source_model::MediaHover::Hover),
        pointer: Some(dui_core::source_model::MediaPointer::Fine),
        prefers_contrast: None,
        forced_colors: None,
        prefers_reduced_motion: Some(
            dui_core::source_model::MediaReducedMotion::NoPreference,
        ),
        boolean_features: vec![],
        unsupported: vec![],
    };
    let viewport = crate::options::Viewport {
        width: 1440.0,
        height: Some(480.0),
        initial_font_size: 16.0,
        color_scheme: None,
        media: crate::options::MediaEnvironment::default(),
    };
    assert_eq!(media_state(&condition, Some(viewport), None).0, Tri::Yes);
    let mut reduced = viewport;
    reduced.media.prefers_reduced_motion = dui_core::source_model::MediaReducedMotion::Reduce;
    assert_eq!(media_state(&condition, Some(reduced), None).0, Tri::No);
    let mut tall = viewport;
    tall.height = Some(481.0);
    assert_eq!(media_state(&condition, Some(tall), None).0, Tri::No);
}

#[test]
fn css_point_media_bounds_use_css_pixels_on_both_axes() {
    for (width, height, limit, equal_width, equal_height) in [
        (390.0, 844.0, 310, 292.5, 633),
        (1440.0, 920.0, 1100, 1080.0, 690),
    ] {
        let viewport = crate::options::Viewport {
            width,
            height: Some(height),
            initial_font_size: 20.0,
            color_scheme: None,
            media: Default::default(),
        };
        let check = |query: &str, expected| {
            let condition = dui_css::cascade::media_condition(query);
            assert_eq!(
                media_state(&condition, Some(viewport), None).0,
                expected,
                "{query}"
            );
            assert_eq!(media_state(&condition, None, None).0, Tri::Maybe, "{query}");
        };
        check(&format!("(min-width: {limit}pt)"), Tri::No);
        check(&format!("(max-width: {limit}pt)"), Tri::Yes);
        check(&format!("not all and (min-width: {limit}pt)"), Tri::Yes);
        check(&format!("not (max-width: {limit}pt)"), Tri::No);
        for (axis, pt) in [("width", equal_width), ("height", f64::from(equal_height))] {
            for op in ["=", ">=", "<=", ":"] {
                check(&format!("({axis} {op} {pt}pt)"), Tri::Yes);
            }
            for op in [">", "<"] {
                check(&format!("({axis} {op} {pt}pt)"), Tri::No);
                check(&format!("not ({axis} {op} {pt}pt)"), Tri::Yes);
            }
            check(&format!("(min-{axis}: {}pt)", pt + 0.02), Tri::No);
            check(&format!("(max-{axis}: {}pt)", pt - 0.02), Tri::No);
        }
        let missing = crate::options::Viewport {
            height: None,
            ..viewport
        };
        for query in [
            "(height: 633pt)",
            "not (height > 633pt)",
            "(min-width: 1ch)",
            "(min-width: NaNpt)",
            "not (width > 310 pt)",
            "not (width > 310pt) and (hover)",
        ] {
            let condition = dui_css::cascade::media_condition(query);
            assert_eq!(
                media_state(&condition, Some(missing), None).0,
                Tri::Maybe,
                "{query}"
            );
        }
    }
}

#[test]
fn css_point_range_without_stored_bounds_still_checks_the_viewport() {
    let mut condition = dui_css::cascade::media_condition("(width >= 310pt)");
    condition.min_width = None;
    let viewport = crate::options::Viewport {
        width: 390.0,
        height: None,
        initial_font_size: 16.0,
        color_scheme: None,
        media: Default::default(),
    };
    assert_eq!(media_state(&condition, Some(viewport), None).0, Tri::No);
}

// Chrome for Testing 161.0.8219.4, both @media and matchMedia, with each
// operand order. The probe in transform-em/boundaries.html records the bits.
#[test]
fn css_media_precision_keeps_strict_ranges_distinct_from_inclusive_limits() {
    for (width, height) in [(390.0, 844.0), (1440.0, 920.0)] {
        let viewport = crate::options::Viewport {
            width,
            height: Some(height),
            initial_font_size: 16.0,
            color_scheme: None,
            media: Default::default(),
        };
        for (axis, actual) in [("width", width), ("height", height)] {
            for (delta, bits) in [
                (-0.015626, "101100000011"),
                (-0.015625, "111110110111"),
                (-0.001, "111110110111"),
                (0.0, "111010110101"),
                (0.001, "111011111101"),
                (0.015625, "111011111101"),
                (0.015626, "010001111000"),
            ] {
                let px = actual + delta;
                for length in [
                    format!("{}pt", px * 0.75),
                    format!("{px}px"),
                    format!("{}em", px / 16.0),
                ] {
                    let ops = [">=", ">", "=", "<", "<="];
                    let queries = [
                        format!("(min-{axis}:{length})"),
                        format!("(max-{axis}:{length})"),
                    ]
                    .into_iter()
                    .chain(ops.map(|op| format!("({axis}{op}{length})")))
                    .chain(ops.map(|op| format!("({length} {op} {axis})")));
                    for (query, bit) in queries.zip(bits.bytes()) {
                        let condition = dui_css::cascade::media_condition(&query);
                        let expected = bit == b'1';
                        assert!(condition.unsupported.is_empty(), "{query}");
                        assert_eq!(
                            media_state(&condition, Some(viewport), None).0,
                            if expected { Tri::Yes } else { Tri::No },
                            "{query}"
                        );
                        assert_eq!(
                            crate::media_query::media_query_matches(&query, viewport),
                            Some(expected),
                            "{query}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn reversed_media_ranges_handle_both_directions_and_unknowns() {
    let viewport = crate::options::Viewport {
        width: 390.0,
        height: Some(844.0),
        initial_font_size: 16.0,
        media: Default::default(),
        color_scheme: None,
    };
    for (query, expected) in [
        ("(292pt < width <= 292.51pt)", Some(true)),
        ("(292.51pt >= width > 292pt)", Some(true)),
        ("(292.5pt > width > 292pt)", Some(false)),
        ("not all and (292.5pt >= width)", Some(false)),
        ("not (292.5pt > width)", Some(true)),
        ("(292pt < width > 310pt)", None),
        ("(292pt == width)", None),
        ("(292pt <= unknown)", None),
    ] {
        assert_eq!(
            crate::media_query::media_query_matches(query, viewport),
            expected,
            "{query}"
        );
    }
}

#[test]
fn extracted_media_ranges_keep_every_bound_until_the_viewport_is_known() {
    let viewport = crate::options::Viewport {
        width: 390.,
        height: Some(844.),
        initial_font_size: 16.,
        color_scheme: None,
        media: Default::default(),
    };
    for (query, expected) in [
        ("(292.5pt >= width)", Tri::Yes),
        ("(291.75pt < width <= 292.50975pt)", Tri::Yes),
        ("(293.25pt > width > 292.5pt)", Tri::No),
        ("(633.00975pt = height)", Tri::Yes),
        ("(-1pt < width <= 293.25pt)", Tri::Yes),
        ("(min-width:293.25pt) and (min-width:291.75pt)", Tri::No),
        ("(min-width:291.75pt) and (min-width:293.25pt)", Tri::No),
        ("(max-height:632.25pt) and (max-height:844px)", Tri::No),
        ("(min-width:293.25pt) and (min-width:24.375em)", Tri::No),
        ("(width > 390px) and (min-width:292.50975pt)", Tri::No),
        ("(min-width:calc(292.5pt + 1px))", Tri::No),
        ("(calc(1px + 292.5pt) > width)", Tri::Yes),
        ("(min-width:calc(292.5pt + 1em))", Tri::Maybe),
        ("(292.5pt < width > 300pt)", Tri::Maybe),
    ] {
        let css = format!("main{{color:red}}@media {query}{{main{{color:blue}}}}");
        let file = dui_css::StylesheetFile::parse("built.css", css).expect("parse");
        let rules = dui_css::parse_file(&file).model.rules;
        assert_eq!(rules.len(), 2, "{query}");
        let condition = &rules[1].when[0];
        assert_eq!(condition.query, query);
        let (state, reasons) = media_state(condition, Some(viewport), None);
        assert_eq!(state, expected, "{query}: {reasons:?}");
        assert_eq!(media_state(condition, None, None).0, Tri::Maybe, "{query}");
    }
}
