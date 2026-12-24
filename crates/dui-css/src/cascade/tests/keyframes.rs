//! `@keyframes` rules.

use crate::cascade::stylesheet::parse_file;

#[test]
fn initial_translation_requires_one_explicit_unconditional_start() {
    let file = crate::parse_stylesheet("bundle.css", r#"
            @keyframes a { 0% { transform:translateY(.75rem) } to { transform:translateY(0) } }
            @keyframes b { from { transform:translateX(5%) } to { transform:translateX(0) } }
            @keyframes c { from { transform:translateY(1px) } 0% { transform:translateY(2px) } to { transform:translateY(0) } }
            @media print { @keyframes d { from { transform:translateY(2px) } to { transform:translateY(0) } } }
            @keyframes e { from { transform:rotate(1deg) } to { transform:translateY(0) } }
        "#.into(), &mut tree_sitter::Parser::new()).expect("parse");
    let frames = parse_file(&file).model.keyframes;
    assert_eq!(frames.len(), 5);
    let start = frames[0]
        .unconditional_start_translation
        .as_ref()
        .expect("explicit start");
    assert_eq!(start.y.unit, dui_core::source_model::LengthUnit::Rem);
    assert_eq!(start.y.value, 0.75);
    assert!(
        frames[1..]
            .iter()
            .all(|frame| frame.unconditional_start_translation.is_none())
    );
}

// Chromium 161, a 100x60 box in a parent with `perspective: 200px`: the first end state
// draws at -30,-30,200,120 and the second at -50,-30,200,120, not at a flat offset.
#[test]
fn keyframe_translations_with_depth_are_not_flat_endpoints() {
    let file = crate::parse_stylesheet("bundle.css", r#"
            @keyframes a { from { transform:translateX(1px) } to { transform:translate3d(10px, 0, 100px) } }
            @keyframes b { to { transform:translateZ(100px) } }
            @keyframes c { from { transform:translateZ(5px) } to { transform:translateX(1px) } }
            @keyframes d { from { transform:translate3d(1px, 0, 0) } to { transform:translate3d(10px, 0, 0) } }
        "#.into(), &mut tree_sitter::Parser::new()).expect("parse");
    let frames = parse_file(&file).model.keyframes;
    assert!(frames[0].unconditional_end_translation.is_none());
    assert!(frames[0].unconditional_start_translation.is_none());
    assert!(frames[1].unconditional_end_translation.is_none());
    assert!(frames[2].unconditional_start_translation.is_none());
    assert!(frames[2].unconditional_end_translation.is_some());
    assert!(frames[3].unconditional_start_translation.is_some());
    assert!(frames[3].unconditional_end_translation.is_some());
}

#[test]
fn only_unconditional_single_px_endpoints_are_retained() {
    let file = crate::parse_stylesheet("bundle.css", "@keyframes a{from{opacity:0}to{transform:translateY(2000px)}} @keyframes b{100%{transform:translateX(0px)}} @media print{@keyframes c{to{transform:translateX(2px)}}} @keyframes d{to{transform:translateY(3%)}} @keyframes e{to{transform:translateX(1px)}to{transform:translateX(2px)}}".into(), &mut tree_sitter::Parser::new()).expect("parse");
    let frames = parse_file(&file).model.keyframes;
    assert_eq!(frames.len(), 5);
    assert_eq!(
        frames[0]
            .unconditional_end_translation
            .as_ref()
            .map(|v| v.y.value),
        Some(2000.0)
    );
    assert_eq!(
        frames[1]
            .unconditional_end_translation
            .as_ref()
            .map(|v| v.x.value),
        Some(0.0)
    );
    assert!(
        frames[2..]
            .iter()
            .all(|f| f.unconditional_end_translation.is_none())
    );
}

#[test]
fn keyframes_extract_sorted_expanded_properties_and_unknown_custom_values() {
    let css = "@keyframes fade{from{opacity:0;margin:1px}50%{inset:2px}to{transform:translateX(1px)}}\
            @keyframes custom{to{--distance:var(--x);width:var(--distance)}}\
            @keyframes borderimage{to{border-image:url(a.png) 1}}\
            @keyframes opaque-borderimage{to{border-image:var(--image)}}\
            @keyframes outline{to{outline:1px solid red}}";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    let table = parse_file(&file).model;
    assert_eq!(table.keyframes.len(), 5, "{:#?}", table.keyframes);
    let fade = &table.keyframes[0];
    assert_eq!(fade.name, "fade");
    assert!(!fade.properties_unknown);
    for property in [
        "opacity",
        "margin-top",
        "margin-right",
        "margin-bottom",
        "margin-left",
        "top",
        "right",
        "bottom",
        "left",
        "transform",
    ] {
        assert!(
            fade.properties.iter().any(|p| p == property),
            "missing {property} in {:?}",
            fade.properties
        );
    }
    let custom = &table.keyframes[1];
    assert_eq!(custom.name, "custom");
    // `var()` in a longhand value keeps the value pending but the property set is
    // still exactly the declared longhand (CSS Variables 1 §3.2).
    assert!(!custom.properties_unknown);
    assert!(custom.properties.iter().any(|p| p == "width"));
    // The border-image shorthand decomposes locally into its five longhands (CSS
    // Backgrounds 3 §6.6), with or without `var()` in the value.
    for frames in &table.keyframes[2..4] {
        assert!(!frames.properties_unknown, "{frames:#?}");
        for (property, _) in crate::border_image::LONGHANDS {
            assert!(
                frames.properties.iter().any(|p| p == property),
                "{frames:#?}"
            );
        }
    }
    // The outline shorthand decomposes locally into its three longhands (CSS Basic
    // User Interface 4 §3.1), so the animated property set is exactly enumerated.
    let outline = &table.keyframes[4];
    assert!(!outline.properties_unknown, "{outline:#?}");
    for property in ["outline-width", "outline-style", "outline-color"] {
        assert!(
            outline.properties.iter().any(|p| p == property),
            "missing {property} in {:?}",
            outline.properties
        );
    }
    assert!(
        !outline.properties.iter().any(|p| p == "outline-offset"),
        "the outline shorthand never writes outline-offset: {:?}",
        outline.properties
    );
}

#[test]
fn grouped_keyframe_selectors_preserve_known_property_targets() {
    for (selectors, known) in [
        ("from, to", true),
        ("20%,80%", true),
        ("10%, 50%, to", true),
        ("20%,", false),
        (",to", false),
        ("20%,,to", false),
        ("20%,unknown", false),
        ("20%,40px", false),
        ("20%,101%", false),
    ] {
        let file = crate::StylesheetFile::parse(
            "bundle.css",
            format!("@keyframes change{{{selectors}{{opacity:0;transform:scale(2)}}}}"),
        )
        .expect("sheet");
        let table = parse_file(&file).model;
        let proven = table.keyframes.first().is_some_and(|frame| {
            !frame.properties_unknown && frame.properties == ["opacity", "transform"]
        });
        assert_eq!(proven, known, "{selectors}: {:?}", table.keyframes);
    }
}

#[test]
fn keyframe_variable_values_do_not_change_custom_write_targets() {
    let file = crate::StylesheetFile::parse(
        "bundle.css",
        "@keyframes reveal{from{--Gap:0px}to{--Gap:var(--size,var(--fallback,10px));opacity:1}}\
             @keyframes opaque{to{margin:var(--spacing)}}"
            .into(),
    )
    .expect("stylesheet");
    let table = parse_file(&file).model;
    assert_eq!(table.keyframes[0].properties, ["--Gap", "opacity"]);
    assert!(!table.keyframes[0].properties_unknown);
    // A shorthand `var()` writes a pending-substitution value into each longhand
    // expansion enumerates, so the animated property set stays known.
    assert_eq!(
        table.keyframes[1].properties,
        ["margin-bottom", "margin-left", "margin-right", "margin-top"]
    );
    assert!(!table.keyframes[1].properties_unknown);
}

/// A minified sheet leaves out every space that the grammar does not need.
#[test]
fn a_minified_rule_says_what_it_animates() {
    let mut wrong = Vec::new();
    for (rule, expected) in [
        ("{0%,50%{opacity:1}51%,to{opacity:0}}", &["opacity"][..]),
        (
            "{0%,to{transform:scaleY(1)}50%{transform:scaleY(2)}}",
            &["transform"],
        ),
        ("{from,to{opacity:1}}", &["opacity"]),
        (
            "{0%{box-shadow:0 0 0 2px var(--c, #e03131)}to{box-shadow:none}}",
            &["box-shadow"],
        ),
        ("{0%{box-shadow:0 0 0 2px var(--c)}}", &["box-shadow"]),
        ("{0%{color:var(--c, #e03131)}}", &["color"]),
        (
            "{0%{background-position:100% 0}to{background-position:var(--p)}}",
            &[
                "background-position",
                "background-position-x",
                "background-position-y",
            ],
        ),
    ] {
        let css = format!("a{{color:red}}@keyframes x{rule}b{{color:red}}");
        let file = crate::StylesheetFile::parse("bundle.css", css).expect("sheet");
        let table = parse_file(&file).model;
        let frames = &table.keyframes[0];
        if frames.properties != expected || frames.properties_unknown {
            wrong.push((rule, frames.clone()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// CSS Cascade 5 §3.2 and CSS Animations 2 §4: these shorthands also reset properties that they
/// cannot set, so their longhands are not everything they write.
#[test]
fn a_shorthand_with_other_resets_keeps_its_rule_open() {
    for declaration in ["all:unset", "animation:none"] {
        let css = format!("@keyframes x{{to{{{declaration}}}}}");
        let file = crate::StylesheetFile::parse("bundle.css", css).expect("sheet");
        let frames = parse_file(&file).model.keyframes;
        assert!(frames[0].properties_unknown, "{declaration}: {frames:#?}");
    }
}
