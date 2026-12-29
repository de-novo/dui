//! Validate recorded content through the installed converter and schema.
use super::*;
mod controls;
mod dates;
fn length(name: &str) -> bool {
    let k = name.to_ascii_lowercase();
    matches!(
        k.as_str(),
        "top" | "right" | "bottom" | "left" | "gap" | "flexbasis" | "fontsize"
    ) || k.starts_with("margin")
        || k.starts_with("padding")
        || k.ends_with("radius")
        || k.ends_with("width")
        || (k.ends_with("height") && !k.ends_with("lineheight"))
}
fn dimensions(node: &V, title: &str) {
    for style in node["style"].as_array().into_iter().flatten() {
        let name = style["property"].as_str().expect("style property");
        if length(name) {
            assert_ne!(style["value"]["kind"], "number", "{title} {name}")
        }
    }
    for child in node["children"].as_array().into_iter().flatten() {
        dimensions(child, title)
    }
}
fn named(input: &str) -> bool {
    let plain = input
        .split_at_checked(input.len().saturating_sub(8))
        .and_then(|(base, suffix)| {
            (suffix.len() == 8
                && suffix.starts_with('-')
                && suffix
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')))
            .then_some(base)
        })
        .unwrap_or(input);
    let before = plain.split_once('(').map_or(plain, |(prefix, _)| prefix);
    before
        .rsplit(['.', ':'])
        .next()
        .is_some_and(|s| !s.is_empty())
}
fn places(entry: &V, name: &str) {
    for (place, inputs) in entry["proves"].as_object().expect("places") {
        let mut inner = &entry["widget"];
        for part in place.split('/').filter(|s| !s.is_empty()) {
            inner = if inner.is_array() {
                part.parse::<usize>().ok().and_then(|i| inner.get(i))
            } else {
                inner.get(part)
            }
            .unwrap_or_else(|| panic!("{name} {place}: {}", entry["widget"]["type"]));
        }
        for input in inputs.as_array().expect("inputs") {
            assert!(named(input.as_str().expect("input")), "{name}: {input}")
        }
    }
}
#[test]
fn every_recorded_widget_keeps_its_content_units_and_provenance() {
    let files = run(vec![json!(["proofFiles", []])]);
    let names = files[0].as_array().expect("content fixtures");
    assert!(!names.is_empty());
    let rows = run(names
        .iter()
        .map(|name| json!(["recordedContent", [name]]))
        .collect());
    for (name, file) in names.iter().zip(rows) {
        let name = name.as_str().expect("fixture name");
        for item in file.as_array().expect("content records") {
            let entry = &item["entry"];
            let title = format!("{name} {} {}", entry["platform"], entry["widget"]["type"]);
            assert_eq!(item["matches"], true, "{title}: {}", entry["widget"]);
            assert_eq!(item["valid"], true, "{title}: {}", item["node"]);
            dimensions(&item["node"], &title);
            places(entry, name);
        }
    }
}

mod shared_styles;
