//! Exercise ordered SDK records, live tags and errors through the platform converter.
use super::*;
fn tint(value: V) -> V {
    json!({"platform":"iOS","path":"UIKit.UILabel.textColor","from":{"syntax":"inline","text":"色","location":location()},"value":value})
}
fn location() -> V {
    json!({"file":"画面.swift","line":17,"column":4,"start":1,"end":2})
}
fn observe(facts: V) -> V {
    // JSON.parse in Node can recreate isolated UTF-16 units that Rust strings cannot hold.
    let raw = facts
        .to_string()
        .replace("$highSurrogate", r"\ud800")
        .replace("$lowSurrogate", r"\udc00");
    json!(["observeSdk", [raw]])
}
fn reason(row: &V) -> &str {
    let issues = row["output"]["unresolvedStyle"].as_array().expect("issues");
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0]["location"], location());
    issues[0]["reason"].as_str().expect("reason")
}
#[test]
fn ordered_values_and_nested_tags_match_recordings() {
    let cases = include_str!("../../../tests/sdk_recipes.jsonl")
        .lines()
        .map(|line| json!(["recordedSdk", [line]]))
        .collect();
    let rows = run(cases);
    assert!(!rows.is_empty());
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row[0], row[1], "recipe {}", i + 1)
    }
}
#[test]
fn dynamic_colors_preserve_source_and_ignore_inherited_names() {
    let missing = tint(
        json!({"api":"UIKit.UIColor.init(dynamicProvider:)","args":{"light":{"value":{"api":"UIKit.UIColor.red"}},"dark":{"value":{"api":"UIKit.UIColor.brown"}}}}),
    );
    let mut dark = missing.clone();
    dark["environment"] = json!({"colorScheme":"dark"});
    let mut requests = vec![observe(json!([missing])), observe(json!([dark]))];
    for name in ["__proto__", "constructor", "toString", "色域", "a\0b"] {
        requests.push(observe(json!([tint(json!({"api":"SwiftUICore.Color.init(_:white:opacity:)","args":{"white":{"value":0.5},"colorSpace":{"value":name}}}))])))
    }
    let rows = run(requests);
    assert!(reason(&rows[0]).contains("colorScheme"));
    assert_eq!(rows[1]["output"]["style"][0]["value"]["value"], "#996633ff");
    assert_eq!(rows[1]["output"]["unresolvedStyle"], json!([]));
    for row in &rows[2..] {
        assert!(reason(row).contains("Unresolved arguments"))
    }
}
#[test]
fn gradient_stop_origins_keep_repeated_offsets() {
    let mut stops=[0.8,0.1,0.8].map(|x|json!({"api":"SwiftUICore.Gradient.Stop.init(color:location:)","args":{"location":{"value":x},"color":{"value":{"api":"UIKit.UIColor.red"}}}}));
    let gradient = |items: &[V]| {
        observe(json!([tint(
            json!({"api":"SwiftUICore.Gradient.init(stops:)","args":{"stops":{"value":items}}})
        )]))
    };
    let good = gradient(&stops);
    stops[1] = stops[1]["args"].clone();
    let rows = run(vec![good, gradient(&stops)]);
    let value = &rows[0]["values"][0];
    assert_eq!(value[0]["stops"], json!([0.8, 0.1, 0.8]));
    for i in 0..3 {
        assert!(value[2].as_array().expect("tags").contains(&json!([
            ["colors", i.to_string()],
            "color",
            null
        ])))
    }
    assert!(
        rows[1]["values"][0][2][0][2]
            .as_str()
            .expect("reason")
            .contains("Unresolved arguments")
    )
}
#[test]
fn malformed_utf16_and_bigint_fail_only_the_affected_fact() {
    let good = tint(json!({"api":"UIKit.UIColor.brown"}));
    let mut cases = vec![];
    for key in ["$highSurrogate", "bad$lowSurrogatekey"] {
        for value in [
            json!({"api":key}),
            json!({"api":"UIKit.UIColor.withAlphaComponent(_:)","args":{(key):{"value":1}}}),
        ] {
            cases.push(observe(json!([tint(value), good])))
        }
    }
    for step in [
        json!([{"api":"UIKit.UIColor.Prominence.primary"}]),
        json!({"toString":null}),
        json!({"$bigint":"1"}),
    ] {
        cases.push(observe(json!([tint(json!({"api":"UIKit.UIColor.withProminence(_:)","args":{"self":{"value":{"api":"UIKit.UIColor.red"}},"prominence":{"value":step}}}))])))
    }
    let rows = run(cases);
    for row in &rows[..4] {
        assert_eq!(row["values"][0][2][0][2], "Unreadable SDK value");
        assert_eq!(row["values"][1][2][0][1], "color");
        assert!(!reason(row).is_empty());
        assert_eq!(
            row["output"]["style"]
                .as_array()
                .expect("style")
                .last()
                .expect("brown")["value"]["value"],
            "#996633ff"
        )
    }
    for row in &rows[4..] {
        let why = reason(row);
        assert!(why.contains("Unresolved arguments") || why.contains("Unreadable SDK value"));
        assert_eq!(row["values"][0][2][0][2], why)
    }
}
