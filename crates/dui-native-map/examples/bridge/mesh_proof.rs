//! Mesh gradients of a view and of a painter, through the converters of an element.
use crate::calendar_proofs::run;
use serde_json::{Value as V, json};

const COLORS: [[u8; 4]; 4] = [
    [255, 0, 0, 255],
    [0, 255, 0, 255],
    [0, 0, 255, 255],
    [255, 255, 255, 255],
];

#[test]
fn a_mesh_gradient_view_fills_its_whole_box() {
    let places = [[0, 0], [1, 0], [0, 1], [1, 1]];
    let view = |mut given: V| {
        given["width"] = json!(2);
        given["height"] = json!(2);
        json!(["emptyControl", [{"platform":"macos","type":"SwiftUICore.MeshGradient",
            "arguments":given,"location":{"file":"test","line":1,"column":1}}]])
    };
    let handles: Vec<_> = places
        .iter()
        .map(|p| json!({"arguments":{"position":p}}))
        .collect();
    let rows = run(vec![
        view(json!({"points":places,"colors":COLORS})),
        view(json!({"locations":{"points":places},"resolvedColors":COLORS})),
        view(json!({"bezierPoints":handles,"colors":COLORS})),
        view(json!({"colors":COLORS})),
    ]);
    let style = rows[0]["style"].as_array().expect("a style");
    let written: Vec<_> = style
        .iter()
        .map(|s| json!([s["property"], s["value"]["value"], s["value"]["unit"]]))
        .collect();
    assert_eq!(
        written,
        [
            json!(["width", 100, "percent"]),
            json!(["height", 100, "percent"]),
            json!(["fillLayers", null, null]),
        ]
    );
    assert_eq!(rows[1]["style"], rows[0]["style"]);
    // Handles at the points themselves bend nothing, but the colors run slowly there.
    let held = &rows[2]["style"][2]["value"]["layers"][0]["paint"];
    assert_eq!(held["points"][0]["right"], json!({"x":0,"y":0}));
    let reason = rows[3]["unresolvedStyle"][0]["reason"].as_str();
    assert!(reason.is_some_and(|r| r.contains("colors")), "{reason:?}");
}

#[test]
fn a_mesh_painter_fills_its_box_at_any_scale() {
    let vertices = json!([{"row":0,"column":0,"position":{"x":0,"y":0},"color":COLORS[0]},
        {"row":0,"column":1,"position":{"x":1,"y":0},"color":COLORS[2]}]);
    let from = json!({"syntax":"modifier","text":"paint",
        "location":{"file":"a","line":1,"column":1,"start":0,"end":5}});
    let painter = json!({"value":{"rows":1,"columns":1,"vertices":vertices}});
    let fact = json!({"platform":"Compose","path":"androidx.compose.ui.draw.PainterModifierKt.paint",
        "value":{"painter":painter},"from":from});
    let rows = run(vec![json!([
        "convertElement",
        [[fact], {"direction":"ltr"}]
    ])]);
    assert_eq!(rows[0]["unresolvedStyle"], json!([]));
    let layer = &rows[0]["style"][0]["value"]["layers"][0];
    assert_eq!(layer["paint"]["kind"], "meshGradient");
    assert_eq!(layer.get("size"), None);
}
