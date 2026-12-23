//! Lays a declared overlay over its screen.

use crate::RenderEnv;
use serde_json::{Value, json};

pub(super) fn composite_overlay(screen_root: Value, overlay_root: Value, env: &RenderEnv) -> Value {
    let loc = screen_root
        .get("location")
        .cloned()
        .unwrap_or_else(|| json!({"file":"overlay","line":1,"column":1,"start":0,"end":1}));
    let decl = |property: &str, value: Value| {
        json!({
            "property": property,
            "value": value,
            "from": {"syntax": "inline", "text": "declared-overlay", "location": loc}
        })
    };
    let backdrop = json!({
        "kind": "element",
        "id": "dui:overlay-backdrop",
        "tag": "div",
        "role": "container",
        "location": loc,
        "style": [
            decl("position", json!({"kind": "keyword", "value": "absolute"})),
            decl("top", json!({"kind": "length", "value": 0, "unit": "px"})),
            decl("left", json!({"kind": "length", "value": 0, "unit": "px"})),
            decl("width", json!({"kind": "length", "value": env.width, "unit": "px"})),
            decl("height", json!({"kind": "length", "value": env.height, "unit": "px"})),
            decl("display", json!({"kind": "keyword", "value": "flex"})),
            decl("direction", json!({"kind": "keyword", "value": "column"})),
            decl("alignItems", json!({"kind": "keyword", "value": "center"})),
            decl("justifyContent", json!({"kind": "keyword", "value": "center"})),
            decl("paddingTop", json!({"kind": "length", "value": 24, "unit": "px"})),
            decl("paddingBottom", json!({"kind": "length", "value": 24, "unit": "px"})),
            decl("paddingStart", json!({"kind": "length", "value": 20, "unit": "px"})),
            decl("paddingEnd", json!({"kind": "length", "value": 20, "unit": "px"})),
            decl("boxSizing", json!({"kind": "keyword", "value": "border-box"})),
            decl("background", json!({"kind": "color", "value": "#0f172a99"}))
        ],
        "children": [overlay_root]
    });
    json!({
        "kind": "element",
        "id": "dui:overlay-host",
        "tag": "div",
        "role": "container",
        "location": loc,
        "style": [
            decl("position", json!({"kind": "keyword", "value": "relative"})),
            decl("width", json!({"kind": "length", "value": env.width, "unit": "px"})),
            decl("height", json!({"kind": "length", "value": env.height, "unit": "px"}))
        ],
        "children": [screen_root, backdrop]
    })
}
