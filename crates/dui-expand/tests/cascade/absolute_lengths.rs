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

fn row(property: &str, template: &str) -> Value {
    let mut css = String::new();
    let mut classes = Vec::new();
    for (index, sample) in SAMPLES.iter().enumerate() {
        let class = format!("sample{index}");
        let value = template.replace('@', sample);
        css.push_str(&format!(".{class}{{{property}:{value}}}\n"));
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
    json!({"css":property,"template":template,"matches":hits,"target":target,"control":control,"invalid":parsed.last()})
}

#[test]
fn compiled_length_inventory() {
    for line in include_str!("absolute_lengths.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
    {
        let (template, names) = line.split_once('|').expect("value | properties");
        for name in names.split_ascii_whitespace() {
            let evidence = row(name, template.trim());
            println!("length-evidence {evidence}");
        }
    }
}
