//! Exercise the same fact tree used by the measured Flutter style cases.
use super::*;
fn visit<'a>(node: &'a V, out: &mut Vec<&'a V>) {
    out.push(node);
    for child in rows(&node["children"]) {
        visit(child, out);
    }
}
#[test]
fn measured_text_scaling_selection_and_caret_layers() {
    let data = defaults::read("rules/controls/measured/flutter-styles.v1.json");
    let cases = data["cases"].as_object().expect("measured cases");
    let mut calls = vec![json!([
        "adapters/render-gpui/scripts/style-cases.mjs#factTree",
        ["Flutter"]
    ])];
    calls.extend(
        cases
            .values()
            .map(|case| json!(["invoke",[{"$reply":[0]},case]])),
    );
    let replies = run(calls);
    let mut trees = std::collections::BTreeMap::new();
    for (name, root) in cases.keys().zip(&replies[1..]) {
        let mut nodes = vec![];
        visit(root, &mut nodes);
        for node in &nodes {
            assert_eq!(rows(&node["unresolvedStyle"]).count(), 0, "{name}: {node}");
        }
        trees.insert(name.as_str(), nodes);
    }
    let value = |name: &str, property: &str| {
        let key = format!("style.{name}-material3");
        trees[key.as_str()]
            .iter()
            .find_map(|node| {
                node["style"]
                    .as_array()?
                    .iter()
                    .rev()
                    .find(|w| w["property"] == property)
                    .map(|w| &w["value"])
            })
            .unwrap_or_else(|| panic!("{key} {property}"))
    };
    assert_eq!(value("text_scale", "textScale")["kind"], "number");
    for (mode, expected) in [
        ("tight", "glyphs"),
        ("max", "auto"),
        ("includeLineSpacingMiddle", "line"),
        ("includeLineSpacingTop", "line-from-top"),
        ("includeLineSpacingBottom", "line-to-bottom"),
        ("strut", "strut"),
    ] {
        assert_eq!(
            value(
                &format!("selection_height_{mode}"),
                "selectionHighlightHeight"
            )["value"],
            expected
        );
    }
    assert_ne!(
        value("caret_over_text", "caretLayer")["value"],
        value("caret_under_text", "caretLayer")["value"]
    );
    for (leading, distribution) in [
        ("even", json!(0.5)),
        ("proportional", json!("proportional")),
    ] {
        for (variant, factor, scale, height) in [
            ("below", 1.6, 1.0, 132),
            ("above", 1.61, 1.0, 138),
            ("scaled", 1.63, 1.25, 174),
        ] {
            let name = format!("line_{leading}_{variant}");
            assert_eq!(
                value(&name, "fontMetricsRounding")["value"],
                "line-from-bottom"
            );
            assert_eq!(value(&name, "leadingDistribution")["value"], distribution);
            assert_eq!(value(&name, "lineHeight")["value"].as_f64(), Some(factor));
            assert_eq!(value(&name, "textScale")["value"].as_f64(), Some(scale));
            assert_eq!(
                cases[&format!("style.{name}-material3")]["geometry"]["frame"]["height"],
                height
            );
        }
    }
}
