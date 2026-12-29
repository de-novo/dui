//! Convert each measured element with its parent orientation, in tree order.
use super::*;

fn cases() -> V {
    let mut data: V = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../rules/controls/measured/gtk-styles.v1.json"
    )))
    .expect("GTK style measurements");
    data["cases"].take()
}

fn requests(piece: &V, parent: Option<&V>, calls: &mut Vec<V>) {
    assert!(
        piece["tag"].is_string(),
        "expected a measured element: {piece}"
    );
    let location = json!({"file":"host","line":1,"column":1,"start":0,"end":1});
    let facts: V = rows(&piece["facts"])
        .map(|fact| {
            let mut given = json!({"platform":"GTK","direction":"ltr"});
            if let Some(direction) = parent {
                given["parent"] = direction.clone();
            }
            given
                .as_object_mut()
                .expect("input")
                .extend(fact.as_object().expect("fact").clone());
            given["from"] = json!({"syntax":"inline","text":fact["path"],"location":location});
            given
        })
        .collect();
    calls.push(json!(["convertElement",[facts,{"$undefined":true},{"unordered":true}]]));
    for child in rows(&piece["children"]) {
        requests(child, piece.get("orientation"), calls);
    }
}

fn converted(case: &V) -> Vec<V> {
    let mut calls = vec![];
    requests(&case["tree"], None, &mut calls);
    run(calls)
}

// The last declaration on the first element that sets this property.
fn value<'a>(parts: &'a [V], property: &str) -> Option<&'a str> {
    parts
        .iter()
        .find_map(|part| rows(&part["style"]).rfind(|d| d["property"] == property))
        .map(|d| d["value"]["value"].as_str().expect("style keyword"))
}

#[test]
fn every_measured_fact_resolves() {
    let mut calls = vec![];
    let mut names = vec![];
    let cases = cases();
    for (name, case) in cases.as_object().expect("cases") {
        requests(&case["tree"], None, &mut calls);
        names.resize(calls.len(), name);
    }
    for (name, part) in names.into_iter().zip(run(calls)) {
        assert_eq!(part["unresolvedStyle"], json!([]), "{name}");
    }
}

#[test]
fn baseline_rounds_up_and_label_positions_are_whole_points() {
    let cases = cases();
    let tops: V = list(&cases["style-baseline_top"]["parts"]["labels"])
        .iter()
        .map(|label| label["frame"]["y"].clone())
        .collect();
    // Font ascents at 12 and 18 px are 11.625 and 17.4375.
    assert_eq!(tops, json!([18 - 11, 18 - 17]));
    assert_eq!(
        cases["style-baseline_child_1"]["parts"]["labels"][0]["frame"]["y"],
        15 + 18 - 11
    );
}

#[test]
fn hinted_metrics_and_exact_glyph_placement() {
    let cases = cases();
    let whole = &cases["style-advances_whole"];
    assert_eq!(
        whole["geometry"]["frame"],
        json!({"width":221,"height":18+5})
    );
    let parts = converted(whole);
    assert_eq!(value(&parts, "fontMetricsRounding"), Some("whole"));
    assert_eq!(value(&parts, "glyphAdvanceRounding"), Some("whole"));
    let exact = converted(&cases["style-advances_exact"]);
    assert_eq!(value(&exact, "glyphAdvanceRounding"), None);
    assert_eq!(value(&exact, "glyphPlacement"), Some("free"));
}

#[test]
fn tab_stops_preserve_alignment() {
    let parts = converted(&cases()["style-tabs_aligned"]);
    assert_eq!(
        value(&parts, "tabStops"),
        Some("center 40px, end 110px, decimal 180px")
    );
}

#[test]
fn text_tag_background_covers_the_line_with_either_flag() {
    let cases = cases();
    for name in ["style-background_line", "style-background_glyphs"] {
        assert_eq!(
            value(&converted(&cases[name]), "textBackgroundHeight"),
            Some("line"),
            "{name}"
        );
    }
}
