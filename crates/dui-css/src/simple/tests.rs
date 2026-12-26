use super::words::px;
use super::*;

fn keyword(value: &str) -> V {
    V::Keyword {
        value: value.into(),
    }
}

fn value(css: &str, raw: &str) -> V {
    crate::cascade::typed_value(css, raw)
}

/// MathML Core §4.3 to §4.5.
#[test]
fn math_depths_are_levels_or_steps() {
    assert_eq!(value("math-depth", "2"), V::Number { value: 2.0 });
    for (raw, model) in [
        ("auto-add", "auto-add"),
        ("add( -1 )", "add(-1)"),
        ("ADD(3)", "add(3)"),
    ] {
        assert_eq!(value("math-depth", raw), keyword(model), "{raw}");
    }
    for raw in ["1.5", "add(0.5)", "add()", "normal"] {
        assert!(
            matches!(value("math-depth", raw), V::Unresolved { .. }),
            "{raw}"
        );
    }
}

/// CSS Text 4 `hanging-punctuation`, CSS Line Grid 1 `line-snap` and CSS Text 4
/// `wrap-inside`.
#[test]
fn hanging_punctuation_line_snap_and_wrap_inside_are_read() {
    assert_eq!(
        value("hanging-punctuation", "first allow-end"),
        keyword("first allow-end")
    );
    assert_eq!(value("line-snap", "baseline"), keyword("baseline"));
    assert_eq!(value("wrap-inside", "avoid"), keyword("avoid"));
    for (css, raw) in [
        ("hanging-punctuation", "allow-end force-end"),
        ("line-snap", "lines"),
        ("wrap-inside", "never"),
    ] {
        assert!(
            matches!(value(css, raw), V::Unresolved { .. }),
            "{css}: {raw}"
        );
    }
}

/// CSS Overflow 5 `scroll-target-group` and CSS Grid 3 `fit-tolerance`.
#[test]
fn scroll_target_groups_and_masonry_tolerances_are_read() {
    assert_eq!(value("scroll-target-group", "auto"), keyword("auto"));
    assert_eq!(value("fit-tolerance", "infinite"), keyword("infinite"));
    assert!(matches!(
        value("fit-tolerance", "12px"),
        V::Length { value, .. } if value == 12.0
    ));
    for (css, raw) in [("scroll-target-group", "all"), ("fit-tolerance", "-1px")] {
        assert!(
            matches!(value(css, raw), V::Unresolved { .. }),
            "{css}: {raw}"
        );
    }
}

/// Chrome 161 draws `font-palette: --green` with the palette of the
/// `@font-palette-values --green` rule, and ignores a name without `--`.
#[test]
fn a_font_palette_is_a_keyword_or_the_name_of_a_palette_rule() {
    for raw in ["normal", "dark", "--green", "--Mix"] {
        assert_eq!(value("font-palette", raw), keyword(raw), "{raw}");
    }
    assert!(matches!(
        value("font-palette", "green"),
        V::Unresolved { .. }
    ));
    assert!(matches!(
        value("font-palette", "--a, --b"),
        V::Unresolved { .. }
    ));
}

/// The values Chrome 159 accepts and rejects in `CSS.supports`.
#[test]
fn anchor_placement_values_keep_their_grid_cells_and_names() {
    for (css, raw, expected) in [
        ("anchor-name", "--a, --B", "--a, --B"),
        ("anchor-name", "none", "none"),
        ("anchor-scope", "all", "all"),
        ("anchor-scope", "--a,--b", "--a, --b"),
        ("position-anchor", "--Tip", "--Tip"),
        ("position-anchor", "normal", "normal"),
        ("position-area", "top", "top span-all"),
        ("position-area", "left", "span-all left"),
        ("position-area", "left top", "top left"),
        ("position-area", "center top", "top center"),
        ("position-area", "left center", "center left"),
        ("position-area", "center", "center center"),
        ("position-area", "span-all", "span-all span-all"),
        ("position-area", "start", "block-start inline-start"),
        (
            "position-area",
            "span-start end",
            "span-block-start inline-end",
        ),
        (
            "position-area",
            "inline-end block-start",
            "block-start inline-end",
        ),
        ("position-area", "center span-all", "center span-all"),
        (
            "position-try-fallbacks",
            "flip-block, flip-inline flip-block",
            "flip-block, flip-inline flip-block",
        ),
        (
            "position-try-fallbacks",
            "top, left bottom",
            "top span-all, bottom left",
        ),
        ("position-try-fallbacks", "flip-x", "flip-x"),
        ("position-try-fallbacks", "none", "none"),
        ("position-try-order", "most-width", "most-width"),
    ] {
        assert_eq!(value(css, raw), keyword(expected), "{css}: {raw}");
    }
    for (css, raw) in [
        ("position-anchor", "--a, --b"),
        ("anchor-name", "a"),
        ("position-area", "top inline-start"),
        ("position-area", "top bottom"),
        ("position-area", "start left"),
        // Valid CSS whose axes depend on the writing mode of the containing block.
        ("position-area", "x-start"),
        ("position-try-fallbacks", "flip-start top"),
        ("position-try-fallbacks", "flip-block flip-block"),
        // `@position-try` rules are not in the model.
        ("position-try-fallbacks", "--t flip-block"),
    ] {
        assert!(
            matches!(value(css, raw), V::Unresolved { .. }),
            "{css}: {raw} {:?}",
            value(css, raw)
        );
    }
    assert_eq!(
        value("align-self", "anchor-center"),
        keyword("anchorCenter")
    );
    assert_eq!(
        value("justify-self", "anchor-center"),
        keyword("anchorCenter")
    );
}

#[test]
fn will_change_keeps_the_entries_that_change_a_frame() {
    for (raw, expected) in [
        ("auto", "auto"),
        ("transform, opacity", "transform opacity"),
        ("Opacity,TRANSFORM", "transform opacity"),
        ("scroll-position, contents", "auto"),
        ("left, position", "position"),
        ("backdrop-filter", "backdrop-filter"),
        // Chrome 159 aliases: each acts as the property it maps to.
        ("-webkit-transform", "transform"),
        ("-webkit-transform-style", "transform-style"),
        ("-webkit-perspective", "perspective"),
        ("-webkit-filter", "filter"),
        ("offset", "offset-path"),
        ("offset-position", "offset-path"),
        ("mask-image, -webkit-mask", "mask"),
        ("-webkit-mask-image", "mask"),
        ("-webkit-mask-box-image-source", "mask"),
        ("-webkit-clip-path", "clip-path"),
        ("-webkit-opacity", "opacity"),
        ("view-transition-name", "view-transition-name"),
        ("-webkit-box-reflect", "-webkit-box-reflect"),
        // These make neither a containing block nor a stacking context in Chrome 159.
        (
            "-webkit-backdrop-filter, mask-border, offset-distance",
            "auto",
        ),
    ] {
        assert_eq!(value("will-change", raw), keyword(expected), "{raw}");
    }
    for raw in ["none", "all", "auto, transform", "transform opacity", ""] {
        assert!(
            matches!(value("will-change", raw), V::Unresolved { .. }),
            "{raw}"
        );
    }
}

#[test]
fn every_row_names_a_simple_style_once() {
    for row in SIMPLE_CSS {
        assert!(row.property.simple().is_some(), "{}", row.css_property);
        assert_eq!(property(row.css_property), Some(row.property));
        assert_eq!(css_property(row.property), Some(row.css_property));
    }
}

#[test]
fn spec_facts_agree_with_the_model_table() {
    for row in SIMPLE_CSS {
        let Some(facts) = crate::property_values::facts(row.css_property) else {
            continue;
        };
        let style = row.property.simple().unwrap();
        assert_eq!(
            facts.inherited == "yes",
            style.inherited,
            "{}",
            row.css_property
        );
        assert!(
            !matches!(
                value(row.css_property, &facts.initial),
                V::Unresolved { .. }
            ),
            "{} initial {}",
            row.css_property,
            facts.initial
        );
        assert!(
            style.is_initial(&value(row.css_property, &facts.initial)),
            "{} initial {}",
            row.css_property,
            facts.initial
        );
    }
}

#[test]
fn styles_without_a_geometry_effect_are_classified_so() {
    for row in SIMPLE_CSS {
        let style = row.property.simple().unwrap();
        assert!(
            style.affects_geometry
                || !crate::property_effects::classify(row.css_property).affects_layout,
            "{}",
            row.css_property
        );
    }
}

#[test]
fn grammars_with_parts_take_one_canonical_form() {
    for (css, raw, model) in [
        ("contain", "strict", "size layout style paint"),
        ("contain", "paint inline-size", "inline-size paint"),
        ("margin-trim", "block", "block-start block-end"),
        (
            "position-visibility",
            "no-overflow anchor-valid",
            "anchor-valid no-overflow",
        ),
        ("ruby-position", "under alternate", "alternate under"),
        ("ruby-position", "inter-character", "inter-character"),
        ("text-combine-upright", "digits", "digits 2"),
        ("text-box-edge", "text", "text text"),
        ("text-box-trim", "trim-both", "both"),
        ("text-emphasis-style", "sesame open", "open sesame"),
        ("text-emphasis-style", "circle", "filled circle"),
        ("text-emphasis-style", "'x'", "\"x\""),
        ("text-emphasis-position", "under", "under right"),
        ("text-justify", "no-compress ruby", "ruby no-compress"),
        (
            "text-autospace",
            "insert ideograph-numeric",
            "ideograph-numeric insert",
        ),
        (
            "text-spacing-trim",
            "allow-end trim-start",
            "trim-start allow-end",
        ),
        ("image-orientation", "from-image", "from-image"),
        ("image-orientation", "-45deg", "none"),
        ("image-orientation", "0.25turn flip", "flip-rotate-90"),
        ("hyphenate-character", "\"-\"", "\"-\""),
        ("hyphenate-limit-chars", "auto  3", "auto 3"),
        ("transform-style", "preserve-3d", "shared"),
        ("corner-top-left-shape", "superellipse(infinity)", "square"),
    ] {
        assert_eq!(value(css, raw), keyword(model), "{css}: {raw}");
    }
    assert_eq!(
        value("corner-top-left-shape", "squircle"),
        V::Number { value: 2.0 }
    );
    assert_eq!(value("text-size-adjust", "80%"), V::Number { value: 0.8 });
    assert_eq!(value("column-rule-width", "thick"), px(5.0));
    assert_eq!(value("contain-intrinsic-width", "auto 30px"), px(30.0));
    for (css, raw) in [
        ("contain", "size inline-size"),
        ("contain", "none paint"),
        ("text-emphasis-style", "open"),
        ("resize", "block"),
        ("column-rule-width", "1px, 2px"),
        ("orphans", "0"),
        ("orphans", "1.5"),
        ("hyphenate-character", "\"\\2010\""),
        ("text-combine-upright", "digits 5"),
        ("mix-blend-mode", "xor"),
    ] {
        assert!(
            matches!(value(css, raw), V::Unresolved { .. }),
            "{css}: {raw}"
        );
    }
}

#[test]
fn split_longhands_give_every_part_or_none() {
    let split = |css: &str, raw: &str| split(css, raw);
    assert_eq!(
        split("initial-letter", "3.5"),
        Some(vec![
            (P::InitialLetterSize, V::Number { value: 3.5 }),
            (P::InitialLetterSink, V::Number { value: 3.0 }),
        ])
    );
    assert_eq!(
        split("initial-letter", "raise 3").unwrap()[1],
        (P::InitialLetterSink, V::Number { value: 1.0 })
    );
    assert_eq!(
        split("overflow-clip-margin", "content-box 4px"),
        Some(vec![
            (P::OverflowClipBox, keyword("content-box")),
            (P::OverflowClipMargin, px(4.0)),
        ])
    );
    assert_eq!(
        split("text-decoration-inset", "2px").unwrap()[1],
        (P::TextDecorationInsetEnd, px(2.0))
    );
    assert_eq!(
        split("font-size-adjust", "cap-height 0.8"),
        Some(vec![
            (P::FontSizeAdjust, V::Number { value: 0.8 }),
            (P::FontSizeAdjustMetric, keyword("cap-height")),
        ])
    );
    assert_eq!(
        split("font-size-adjust", "from-font").unwrap()[0],
        (P::FontSizeAdjust, keyword("from-font"))
    );
    assert_eq!(
        split("text-fit", "per-line shrink 80%"),
        Some(vec![
            (P::TextFit, keyword("shrink per-line")),
            (P::TextFitMinimumSize, crate::value::length("80%").unwrap()),
            (P::TextFitMaximumSize, keyword("none")),
        ])
    );
    assert_eq!(
        split("text-fit", "grow 150%").unwrap()[2],
        (P::TextFitMaximumSize, crate::value::length("150%").unwrap())
    );
    for (css, raw) in [
        ("font-size-adjust", "-1"),
        ("font-size-adjust", "ex-height"),
        ("font-size-adjust", "inherit"),
        ("font-size-adjust", "unset"),
        ("text-fit", "per-line"),
        ("text-fit", "none 50%"),
        ("text-fit", "grow -50%"),
        ("initial-letter", "2 1.5"),
        ("overflow-clip-margin", "4px 5px"),
        ("text-decoration-inset", "inherit"),
        ("font-size-adjust", "unset"),
        ("perspective-origin", "var(--x)"),
    ] {
        assert_eq!(split(css, raw), None, "{css}: {raw}");
    }
    for (css, property) in SPLIT_CSS {
        let initial = split(css, "initial").unwrap();
        let (_, value) = initial.iter().find(|(p, _)| p == property).unwrap();
        assert!(property.simple().unwrap().is_initial(value), "{css}");
        assert_eq!(source_css_property(*property), Some(*css));
    }
}

#[test]
fn css_keywords_convert_to_on_screen_meanings() {
    assert_eq!(value("shape-rendering", "crispEdges"), keyword("crisp"));
    // SVG 2 §13.7.2: the `marker` shorthand sets all three longhands; Chrome draws
    // no marker for `marker:none` over `marker-end:url(#m)`.
    for (raw, expected) in [("none", "none"), ("url(#m)", "#m")] {
        let declaration = crate::cascade::expand_declaration(
            "marker",
            raw,
            false,
            dui_core::source_model::StyleSource {
                syntax: dui_core::source_model::StyleSyntax::Stylesheet,
                text: format!("marker:{raw}"),
                location: dui_core::source_model::Location {
                    file: "a.css".into(),
                    line: 1,
                    column: 1,
                    start: 0,
                    end: 1,
                },
            },
        );
        assert_eq!(
            declaration
                .longhands
                .iter()
                .map(|longhand| (longhand.css_property.as_str(), longhand.value.clone()))
                .collect::<Vec<_>>(),
            ["marker-start", "marker-mid", "marker-end"]
                .map(|property| (property, keyword(expected)))
                .to_vec(),
            "{raw}"
        );
    }
    assert_eq!(value("marker-start", "url(#arrow)"), keyword("#arrow"));
    assert_eq!(value("marker-end", "URL( '#a-1' )"), keyword("#a-1"));
    assert_eq!(value("marker-mid", "none"), keyword("none"));
    assert!(matches!(
        value("marker-start", "url(other.svg#arrow)"),
        V::Unresolved { .. }
    ));
    assert_eq!(value("vector-effect", "none"), keyword("scaled"));
    assert_eq!(
        value("vector-effect", "non-scaling-stroke"),
        keyword("fixed")
    );
    assert_eq!(
        value("-webkit-font-smoothing", "antialiased"),
        keyword("grayscale")
    );
    // The model word is not CSS syntax.
    assert!(matches!(
        value("-webkit-font-smoothing", "grayscale"),
        V::Unresolved { .. }
    ));
    assert_eq!(value("fill-rule", "EvenOdd"), keyword("evenodd"));
    assert_eq!(value("fill-rule", "inherit"), keyword("inherit"));
    assert!(matches!(
        value("fill-rule", "var(--rule)"),
        V::Unresolved { .. }
    ));
}

#[test]
fn paint_order_is_completed_to_the_full_order() {
    for (raw, full) in [
        ("normal", "fill stroke markers"),
        ("stroke", "stroke fill markers"),
        ("markers stroke", "markers stroke fill"),
    ] {
        assert_eq!(value("paint-order", raw), keyword(full));
    }
    for raw in ["stroke stroke", "normal stroke", "outline"] {
        assert!(matches!(value("paint-order", raw), V::Unresolved { .. }));
    }
}

#[test]
fn vector_geometry_accepts_user_units() {
    assert_eq!(
        value("cx", "12"),
        V::Length {
            value: 12.0,
            unit: dui_core::source_model::LengthUnit::Px
        }
    );
    assert_eq!(value("rx", "auto"), keyword("auto"));
    assert!(matches!(value("r", "-1px"), V::Unresolved { .. }));
    assert_eq!(value("x", "3"), value("x", "3px"));
}

#[test]
fn colors_and_opacities_use_the_shared_grammars() {
    assert_eq!(
        value("-webkit-text-fill-color", "transparent"),
        V::Color {
            value: "#00000000".into(),
            css: None
        }
    );
    assert_eq!(value("stop-color", "currentColor"), keyword("currentcolor"));
    assert_eq!(value("stop-opacity", "40%"), V::Number { value: 0.4 });
    assert_eq!(value("stop-opacity", "3"), V::Number { value: 1.0 });
}

#[test]
fn decoration_insets_keep_function_arguments_and_reject_partial_pairs() {
    let parse = |s| split("text-decoration-inset", s);
    let clamp = crate::value::length("clamp(1px, 2px, 3px)").expect("bounded length");
    let start = P::TextDecorationInsetStart;
    let end = P::TextDecorationInsetEnd;
    assert_eq!(
        parse("clamp(1px, 2px, 3px) -7px"),
        Some(vec![(start, clamp.clone()), (end, px(-7.0))])
    );
    assert_eq!(
        parse("clamp(1px, 2px, 3px)"),
        Some(vec![(start, clamp.clone()), (end, clamp)])
    );
    assert_eq!(
        parse("auto"),
        Some(vec![(start, keyword("auto")), (end, keyword("auto"))])
    );
    for invalid in [
        "auto 1px",
        "2px auto",
        "1px 2px 3px",
        "1px clamp(2px, 3px, 4px",
    ] {
        assert_eq!(parse(invalid), None);
    }
}

#[test]
fn hyphenation_counts_have_integer_syntax_and_keep_their_positions() {
    let limit = |s| value("hyphenate-limit-chars", s);
    for (raw, canonical) in [
        ("+015", "15"),
        ("000015", "15"),
        ("AUTO 06", "auto 6"),
        ("auto +6 auto", "auto 6 auto"),
        ("auto 6 02", "auto 6 2"),
        ("calc(12 + 3) auto calc(2.5)", "15 auto 3"),
    ] {
        assert_eq!(limit(raw), keyword(canonical), "{raw}");
    }
    for bad in [
        "0",
        "+0",
        "-1",
        "-0",
        "1 0 0",
        "auto 0 6",
        "6.0",
        "1e1",
        "++6",
        "auto 5 2 2",
        "calc(6px)",
        "1 !",
    ] {
        assert!(matches!(limit(bad), V::Unresolved { .. }), "{bad}");
    }
}
