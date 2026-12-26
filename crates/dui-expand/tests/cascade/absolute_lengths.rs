//! Check the actual compiled-sheet winners, including shorthands that emit
//! more than one model property. A property name alone is not a success.
use crate::support::{cases::expand_stylesheet, values::assert_length_px};
use dui_core::source_model::StyleProperty as P;
use dui_core::source_model::{Element, StyleSyntax, StyleValue};
use serde_json::{Value, json};

const SAMPLES: &[&str] = &[
    "24px", "8px", ".25in", ".635cm", "6.35mm", "25.4Q", "1.5pc", "2.4e1PX", "24pzz",
];

fn winners(element: &Element) -> Option<Vec<Value>> {
    let mut result = Vec::new();
    for d in &element.style {
        if d.from.syntax == StyleSyntax::UserAgent {
            continue;
        }
        if d.from.syntax != StyleSyntax::Stylesheet
            || matches!(d.value, StyleValue::Unresolved { .. })
        {
            return None;
        }
        assert_eq!(d.from.location.file, "styles/app.css");
        result.push(json!([d.property, d.value]));
    }
    (!result.is_empty()
        && element.unmodeled_style.is_empty()
        && element.unresolved_style.is_empty())
    .then_some(result)
}

fn row(property: &str, template: &str, context: &str) -> Value {
    let mut css = String::new();
    let mut classes = Vec::new();
    for (index, sample) in SAMPLES.iter().enumerate() {
        let class = format!("sample{index}");
        let value = template.replace('@', sample);
        css.push_str(&format!(".{class}{{{context}{property}:{value}}}\n"));
        classes.push(class);
    }
    let names = classes.iter().map(String::as_str).collect::<Vec<_>>();
    let elements = expand_stylesheet(&css, &names);
    assert_eq!(elements.len(), SAMPLES.len());
    let parsed = elements.iter().map(winners).collect::<Vec<_>>();
    let target = &parsed[0];
    let control = &parsed[1];
    let distinct = target.is_some() && control.is_some() && target != control;
    let hits = SAMPLES
        .iter()
        .zip(&parsed)
        .filter_map(|(input, found)| (distinct && found == target).then_some(*input))
        .collect::<Vec<_>>();
    if distinct || !context.is_empty() {
        assert_eq!(
            hits,
            [
                "24px", ".25in", ".635cm", "6.35mm", "25.4Q", "1.5pc", "2.4e1PX"
            ],
            "{property}: {parsed:?}"
        );
        assert_ne!(
            &parsed[SAMPLES.len() - 1],
            target,
            "{property} invalid unit"
        );
        assert_ne!(
            &parsed[SAMPLES.len() - 1],
            control,
            "{property} invalid unit"
        );
    }
    json!({"css":property,"template":template,"context":context,"matches":hits,"target":target,"control":control,"invalid":parsed.last()})
}

#[test]
fn compiled_length_inventory() {
    let mut distinct = 0;
    for line in include_str!("absolute_lengths.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
    {
        let (template, names) = line.split_once('|').expect("value | properties");
        for name in names.split_ascii_whitespace() {
            let evidence = row(name, template.trim(), "");
            if evidence["matches"]
                .as_array()
                .is_some_and(|hits| !hits.is_empty())
            {
                distinct += 1;
            }
            println!("length-evidence {evidence}");
        }
    }
    assert_eq!(distinct, 138, "standalone properties with distinct winners");
}

// With no border style, a border width computes to zero. With no image
// there may be no paint layer to carry position, sizing or nine-slice data.
#[test]
fn compiled_length_companions() {
    for (context, template, properties) in [
        (
            "border-style:solid;",
            "@",
            "border-top-width border-right-width border-bottom-width border-left-width border-inline-start-width border-inline-end-width border-block-start-width border-block-end-width",
        ),
        ("border-style:solid;", "@ 5px 7px 9px", "border-width"),
        (
            "border-style:solid;",
            "@ 5px",
            "border-inline-width border-block-width",
        ),
        (
            "border-image-source:linear-gradient(red,blue);",
            "@ 5px 7px 9px",
            "border-image-width border-image-outset",
        ),
        (
            "background-image:linear-gradient(red,blue);",
            "@ 5px",
            "background-position",
        ),
        (
            "mask-image:linear-gradient(red,blue);",
            "@ 5px",
            "mask-position mask-size",
        ),
    ] {
        for name in properties.split_ascii_whitespace() {
            let evidence = row(name, template, context);
            println!("length-companion {evidence}");
        }
    }
}

#[test]
fn mixed_units_in_shorthands_and_substituted_values() {
    let elements = expand_stylesheet(
        ".a { margin:.25in .635cm 6.35mm 25.4Q; padding:1pc 2pc; padding-inline-start:.5in }
         .b { --u:.25in; width:calc(var(--u) + 1pc); height:var(--missing, 25.4Q) }",
        &["a", "b"],
    );
    for property in [P::MarginTop, P::MarginBottom, P::MarginStart, P::MarginEnd] {
        assert_length_px(&elements[0], property, 24.);
    }
    assert_length_px(&elements[0], P::PaddingTop, 16.);
    assert_length_px(&elements[0], P::PaddingStart, 48.);
    assert_length_px(&elements[0], P::PaddingEnd, 32.);
    assert_length_px(&elements[1], P::Width, 40.);
    assert_length_px(&elements[1], P::Height, 24.);
}

#[test]
fn absolute_lengths_inherit_reset_and_preserve_a_valid_prior_declaration() {
    let elements = expand_stylesheet(
        "main { width:2in; letter-spacing:1pc }
         .reset { width:inherit; letter-spacing:unset; padding-left:2pc; padding-left:initial }
         .invalid { width:1pc; width:1pcx; margin:3pc; margin:4pc 2pp; padding:6.35mm; padding:-1cm }
         .signed { padding:1pc; padding:2pc -1%; margin:-.25in }",
        &["reset","invalid","signed"],
    );
    assert_length_px(&elements[0], P::Width, 192.);
    assert_length_px(&elements[0], P::LetterSpacing, 16.);
    assert_length_px(&elements[0], P::PaddingStart, 0.);
    assert_length_px(&elements[1], P::Width, 16.);
    assert_length_px(&elements[1], P::MarginBottom, 48.);
    assert_length_px(&elements[1], P::PaddingTop, 24.);
    assert_length_px(&elements[2], P::PaddingTop, 16.);
    assert_length_px(&elements[2], P::MarginTop, -24.);
}

#[test]
fn absolute_media_bounds_use_the_css_reference_pixel() {
    let elements = expand_stylesheet(
        ".target { width:8px; height:.25in }
         @media (min-width: 10in) { .target { width:2pc } }
         @media (max-width: 1in) { .target { height:9pc } }",
        &["target"],
    );
    assert_length_px(&elements[0], P::Width, 32.);
    assert_length_px(&elements[0], P::Height, 24.);
}

#[test]
fn logical_and_physical_lengths_compete_in_the_inherited_direction() {
    let elements = expand_stylesheet(
        "main {direction:rtl}
         .target {padding-inline-start:.25in; padding-inline-end:2pc; padding-right:.5in}",
        &["target"],
    );
    assert_length_px(&elements[0], P::PaddingStart, 48.);
    assert_length_px(&elements[0], P::PaddingEnd, 32.);
}
