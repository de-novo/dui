//! Check the actual compiled-sheet winners, including shorthands that emit
//! more than one model property. A property name alone is not a success.
use crate::support::cases::expand_stylesheet;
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
    json!({"css":property,"template":template,"context":context,"matches":hits,"target":target,"control":control,"invalid":parsed.last()})
}

#[test]
fn compiled_length_inventory() {
    for line in include_str!("absolute_lengths.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
    {
        let (template, names) = line.split_once('|').expect("value | properties");
        for name in names.split_ascii_whitespace() {
            let evidence = row(name, template.trim(), "");
            println!("length-evidence {evidence}");
        }
    }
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
fn mixed_units_in_the_cascade_retain_order_and_use_the_right_context() {
    use crate::support::values::assert_length_px;
    use dui_core::source_model::StyleProperty as P;
    let elements = expand_stylesheet(
        r#"
        main { width:2in; letter-spacing:1pc }
        .a { margin: .25in .635cm 6.35mm 25.4Q; padding: 1pc 2pc; padding-inline-start: .5in }
        .b { --u: .25in; width:calc(var(--u) + 1pc); height:var(--missing, 25.4Q) }
        .c { width:inherit; letter-spacing:unset; padding-left:2pc; padding-left:initial }
        .d { width:1pc; width:1pcx; margin:3pc; margin:4pc 2pp; padding: 6.35mm; padding:-1cm }
        .e { width:8px; height:.25in }
        @media (min-width: 10in) { .e { width:2pc } }
        @media (max-width: 1in) { .e { height:9pc } }
        .f { direction:rtl; padding-inline-start:.25in; padding-inline-end:2pc; padding-right:.5in }
    "#,
        &["a", "b", "c", "d", "e", "f"],
    );
    for property in [P::MarginTop, P::MarginBottom, P::MarginStart, P::MarginEnd] {
        assert_length_px(&elements[0], property, 24.);
    }
    for (i, p, x) in [
        (0, P::PaddingTop, 16.),
        (0, P::PaddingStart, 48.),
        (0, P::PaddingEnd, 32.),
        (1, P::Width, 40.),
        (1, P::Height, 24.),
        (2, P::Width, 192.),
        (2, P::LetterSpacing, 16.),
        (2, P::PaddingStart, 0.),
        (3, P::Width, 16.),
        (3, P::MarginBottom, 48.),
        (3, P::PaddingTop, 24.),
        (4, P::Width, 32.),
        (4, P::Height, 24.),
        (5, P::PaddingStart, 48.),
        (5, P::PaddingEnd, 32.),
    ] {
        assert_length_px(&elements[i], p, x);
    }
}
