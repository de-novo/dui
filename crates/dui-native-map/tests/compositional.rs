//! Compare every measured AppKit layout without a Node runner. Keep duplicates
//! and compare the frame coordinates, z order, section and item of every badge.
use dui_native_map::{FactValue, foundation::number::js_text, placement::Action};
use serde_json::{Value, json};

fn data() -> Value {
    serde_json::from_str(include_str!(
        "../../../fixtures/native-layouts/appkit-compositional.json"
    ))
    .expect("recorded layouts")
}
fn frames(layout: &Value, counts: &Value, view: &Value) -> Value {
    let request: FactValue =
        serde_json::from_value(json!({"layout":layout,"counts":counts,"view":view,"scale":2}))
            .expect("frame request");
    Action::Frames.read(&request).to_json()
}
fn items(value: &Value) -> &[Value] {
    value.as_array().expect("layout entries")
}
fn row(kind: &Value, section: usize, item: usize, v: &Value) -> Value {
    let f = &v["frame"];
    json!([
        kind,
        section,
        item,
        f["x"],
        f["y"],
        f["width"],
        f["height"],
        v.get("z").cloned().unwrap_or(json!(0))
    ])
}
fn sorted(rows: &[Value]) -> Vec<Vec<String>> {
    let mut rows = rows
        .iter()
        .map(|row| {
            items(row)
                .iter()
                .map(|v| v.as_f64().map(js_text).unwrap_or_else(|| v.to_string()))
                .collect()
        })
        .collect::<Vec<Vec<_>>>();
    rows.sort();
    rows
}
#[test]
fn measured_frames_include_headers_and_badges() {
    let input = data();
    let cases = input["cases"].as_object().expect("named layouts");
    assert!(!cases.is_empty());
    for (name, case) in cases {
        let out = frames(&case["layout"], &case["items"], &input["view"]);
        let mut rows = vec![];
        for (section, group) in items(&out["sections"]).iter().enumerate() {
            for (item, v) in items(&group["items"]).iter().enumerate() {
                rows.push(row(&json!("item"), section, item, v));
                for b in items(&v["badges"]) {
                    rows.push(row(&b["kind"], section, item, b))
                }
            }
            for h in items(&group["headers"]) {
                rows.push(row(&h["kind"], section, 0, h))
            }
        }
        for h in items(&out["headers"]) {
            rows.push(row(&h["kind"], 0, 0, h))
        }
        assert_eq!(sorted(&rows), sorted(items(&case["frames"])), "{name}");
    }
}
#[test]
fn estimated_height_needs_the_views_own_size() {
    let mut input = data();
    let layout = &mut input["cases"]["h-repeat"]["layout"];
    layout["arguments"]["section"]["arguments"]["group"]["arguments"]["layoutSize"]["arguments"]
        ["heightDimension"]["type"] = json!("AppKit.NSCollectionLayoutDimension.estimated");
    let out = frames(
        &input["cases"]["h-repeat"]["layout"],
        &json!([1]),
        &input["view"],
    );
    assert!(
        out["error"]
            .as_str()
            .is_some_and(|s| s.contains("asks each view for its own size"))
    );
}
