use super::*;

fn parts(name: &str, value: &str) -> Vec<String> {
    expand(name, value)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, value)| format!("{name}: {}", value.as_deref().unwrap_or("initial")))
        .collect()
}

#[test]
fn every_target_is_a_simple_longhand_of_the_same_spec_shorthand() {
    for name in REPEATED
        .iter()
        .chain(OTHER)
        .map(|(name, _)| *name)
        .chain(PAIRS.iter().map(|(name, _)| *name))
    {
        for target in targets(name).unwrap() {
            assert!(
                crate::simple::property(target).is_some()
                    || crate::corner_radius::vertical(target).is_some()
                    || crate::simple::logical_corner_shape(target).is_some()
                    || crate::motion::CSS_PROPERTIES.contains(target),
                "{name}: {target}"
            );
        }
        assert!(crate::simple::property(name).is_none(), "{name}");
    }
}

// CSS UI 4 §5.5.
#[test]
fn caret_splits_into_its_color_and_shape() {
    let split = |value: &str| {
        expand("caret", value).map(|parts| {
            parts
                .into_iter()
                .map(|(_, part)| part.unwrap_or_else(|| "-".into()))
                .collect::<Vec<_>>()
        })
    };
    let words = |a: &str, b: &str| Some(vec![a.to_owned(), b.to_owned()]);
    assert_eq!(split("red"), words("red", "-"));
    assert_eq!(split("block rgb(1 2 3)"), words("rgb(1 2 3)", "block"));
    assert_eq!(split("auto underscore manual"), words("-", "underscore"));
    assert_eq!(split("auto"), words("-", "-"));
    assert_eq!(split("bar block"), None);
}

// Specified values of Chromium 161.
#[test]
fn offset_splits_as_the_browser_does() {
    let path = "path(\"M 0 0 L 200 0\")";
    let split = |value: &str| {
        expand("offset", value).map(|parts| {
            parts
                .into_iter()
                .map(|(_, part)| part.unwrap_or_else(|| "-".into()))
                .collect::<Vec<_>>()
                .join(" ; ")
        })
    };
    for (value, expected) in [
        ("none", "- ; none ; - ; - ; -"),
        (path, "- ; PATH ; - ; - ; -"),
        ("PATH 50%", "- ; PATH ; 50% ; - ; -"),
        ("PATH 50% 45deg", "- ; PATH ; 50% ; 45deg ; -"),
        (
            "PATH reverse 45deg 20px",
            "- ; PATH ; 20px ; reverse 45deg ; -",
        ),
        ("PATH auto 0", "- ; PATH ; 0 ; auto ; -"),
        (
            "PATH calc(10px + 5%) calc(1turn / 4)",
            "- ; PATH ; calc(10px + 5%) ; calc(1turn / 4) ; -",
        ),
        ("PATH 50%/center", "- ; PATH ; 50% ; - ; center"),
        ("10px 20px", "10px 20px ; - ; - ; - ; -"),
        ("10px 20px / 5px 6px", "10px 20px ; - ; - ; - ; 5px 6px"),
        ("auto none", "auto ; none ; - ; - ; -"),
        (
            "left bottom ray(45deg) 10%",
            "left bottom ; ray(45deg) ; 10% ; - ; -",
        ),
        (
            "padding-box circle(50px) 10%",
            "- ; padding-box circle(50px) ; 10% ; - ; -",
        ),
        (
            "5px url(#a) 5px reverse",
            "5px ; url(#a) ; 5px ; reverse ; -",
        ),
    ] {
        assert_eq!(
            split(&value.replace("PATH", path)),
            Some(expected.replace("PATH", path)),
            "{value}"
        );
    }
    for invalid in [
        "PATH 45deg 45deg",
        "PATH 1px 2px",
        "PATH reverse 5px 45deg",
        "/ 5px",
        "path(\"\")",
        "path(evenodd, \"M 0 0\")",
        "50% 45deg",
    ] {
        assert!(split(&invalid.replace("PATH", path)).is_none(), "{invalid}");
    }
    assert_eq!(
        longhand_text("offset", "10px 20px", "offset-anchor").as_deref(),
        Some("auto")
    );
    assert_eq!(
        longhand_text("offset", "inherit", "offset-path").as_deref(),
        Some("inherit")
    );
    assert!(longhand_text("offset", "var(--o)", "offset-path").is_none());
}

#[test]
fn omitted_parts_follow_the_specifications() {
    assert_eq!(
        parts("column-rule", "solid red"),
        [
            "column-rule-width: initial",
            "column-rule-style: solid",
            "column-rule-color: red"
        ]
    );
    assert!(expand("column-rule", "1px solid red, 2px dotted blue").is_none());
    assert_eq!(
        parts("column-rule-inset", "1px 2px / 3px"),
        [
            "column-rule-inset-cap-start: 1px",
            "column-rule-inset-cap-end: 2px",
            "column-rule-inset-junction-start: 3px",
            "column-rule-inset-junction-end: 3px"
        ]
    );
    assert_eq!(
        parts("text-box", "cap alphabetic"),
        ["text-box-trim: trim-both", "text-box-edge: cap alphabetic"]
    );
    assert_eq!(
        parts("text-box", "trim-start"),
        ["text-box-trim: trim-start", "text-box-edge: auto"]
    );
    assert_eq!(
        parts("font-synthesis", "style small-caps"),
        [
            "font-synthesis-weight: none",
            "font-synthesis-style: auto",
            "font-synthesis-small-caps: auto",
            "font-synthesis-position: none"
        ]
    );
    assert_eq!(
        parts("contain-intrinsic-size", "auto 10px 20px"),
        [
            "contain-intrinsic-width: auto 10px",
            "contain-intrinsic-height: 20px"
        ]
    );
    assert_eq!(
        parts("-webkit-text-stroke", "2px"),
        [
            "-webkit-text-stroke-width: 2px",
            "-webkit-text-stroke-color: initial"
        ]
    );
    assert_eq!(
        parts("corner-shape", "round bevel")[3],
        "corner-bottom-left-shape: bevel"
    );
    assert!(expand("font-synthesis", "style oblique-only").is_none());
    assert_eq!(
        parts("position-try", "most-width flip-block, top"),
        [
            "position-try-order: most-width",
            "position-try-fallbacks: flip-block, top"
        ]
    );
    assert_eq!(
        parts("position-try", "flip-inline"),
        [
            "position-try-order: initial",
            "position-try-fallbacks: flip-inline"
        ]
    );
    assert_eq!(
        parts("corner-inline-start-shape", "bevel scoop"),
        [
            "corner-start-start-shape: bevel",
            "corner-end-start-shape: scoop"
        ]
    );
}

/// The longhands that Chrome for Testing 161.0.8219.4 lists for each declaration.
#[test]
fn corner_shorthands_write_radii_and_shapes() {
    assert_eq!(
        parts("corner", "10px 20px / 5px bevel round"),
        [
            "border-top-left-radius: 10px 5px",
            "border-top-right-radius: 20px 5px",
            "border-bottom-right-radius: 10px 5px",
            "border-bottom-left-radius: 20px 5px",
            "corner-top-left-shape: bevel",
            "corner-top-right-shape: round",
            "corner-bottom-right-shape: bevel",
            "corner-bottom-left-shape: round"
        ]
    );
    assert_eq!(
        parts("corner-top-left", "squircle 10px 20px"),
        [
            "border-top-left-radius: 10px 20px",
            "corner-top-left-shape: squircle"
        ]
    );
    assert_eq!(
        parts("corner-top", "10px"),
        [
            "border-top-left-radius: 10px",
            "border-top-right-radius: 10px",
            "corner-top-left-shape: initial",
            "corner-top-right-shape: initial"
        ]
    );
    assert_eq!(
        parts("corner-inline-end", "4px 8px bevel round"),
        [
            "border-start-end-radius: 4px",
            "border-end-end-radius: 8px",
            "corner-start-end-shape: bevel",
            "corner-end-end-shape: round"
        ]
    );
    for (name, value) in [
        ("corner", "10px bevel 20px"),
        ("corner-top", "1px 2px 3px"),
        ("corner", "/ 2px"),
    ] {
        assert!(expand(name, value).is_none(), "{name}: {value}");
    }
}

#[test]
fn a_compiled_corner_rule_reaches_the_cascade() {
    let css = ".card{corner-top:8px bevel}.tag{corner-block-gap:1px}".to_owned();
    let file = crate::StylesheetFile::parse("dist/site.css", css).expect("stylesheet");
    let table = crate::cascade::parse_file(&file).model;
    let written: Vec<_> = table
        .rules
        .iter()
        .flat_map(|rule| &rule.declarations)
        .flat_map(|declaration| &declaration.longhands)
        .map(|longhand| longhand.css_property.as_str())
        .collect();
    assert_eq!(
        written,
        [
            "border-top-left-radius",
            "border-top-right-radius",
            "corner-top-left-shape",
            "corner-top-right-shape"
        ]
    );
}

#[test]
fn logical_corner_shapes_share_the_physical_grammar() {
    assert_eq!(
        crate::cascade::typed_value("corner-end-end-shape", "superellipse(3)"),
        dui_core::source_model::StyleValue::Number { value: 3.0 }
    );
    assert_eq!(
        crate::simple::logical_corner_shape("corner-start-end-shape"),
        Some("corner-top-right-shape")
    );
    assert_eq!(
        crate::simple::logical_corner_shape("corner-top-shape"),
        None
    );
}
