//! Model builders shared by the crate's unit tests.

use crate::*;
use serde_json::{Value, json};

pub(crate) fn env() -> RenderEnv {
    RenderEnv::default()
}

/// Rasterize `children` in a 32 x 16 drawing at one pixel per unit.
pub(crate) fn svg_pixels(children: Value) -> resvg::tiny_skia::Pixmap {
    let node = json!({"kind":"element","tag":"svg",
        "props":{"width":{"kind":"literal","value":32},"height":{"kind":"literal","value":16}},
        "children":children});
    let svg = serialized_inline_svg(&node, None, &env()).expect("serialize");
    let tree = usvg::Tree::from_str(&svg, &svg_options(&svg)).expect("parse");
    let mut pixels = resvg::tiny_skia::Pixmap::new(32, 16).expect("pixmap");
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut pixels.as_mut(),
    );
    pixels
}

pub(crate) fn svg_el(tag: &str, attrs: Value, style: Value, children: Value) -> Value {
    let props = attrs
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, value)| (name.clone(), json!({"kind":"literal","value":value})))
        .collect::<serde_json::Map<_, _>>();
    let style = style
        .as_object()
        .into_iter()
        .flatten()
        .map(|(property, value)| json!({"property":property,"value":value}))
        .collect::<Vec<_>>();
    json!({"kind":"element","tag":tag,"props":props,"style":style,"children":children})
}

pub(crate) fn decl(property: &str, value: Value) -> Value {
    json!({"property": property, "value": value})
}

pub(crate) fn keyword_value(value: &str) -> Value {
    json!({"kind": "keyword", "value": value})
}

pub(crate) fn proven_model(style: Value) -> Value {
    json!({
        "documentStyle": {
            "rootFontSize": {"value": 16, "unit": "px"},
            "colorScheme": "light"
        },
        "components": [{
            "id": "screen",
            "root": {
                "kind": "element",
                "id": "root",
                "tag": "div",
                "style": style,
                "children": [{
                    "kind": "text",
                    "id": "root/text",
                    "parts": [{"kind": "literal", "value": "aa bb"}]
                }]
            }
        }]
    })
}

pub(crate) fn initial_style() -> Value {
    json!([
        decl("lineHeight", keyword_value("normal")),
        decl("letterSpacing", keyword_value("normal")),
        decl("textTransform", keyword_value("none")),
        decl("backgroundClip", keyword_value("border-box")),
        decl("captionSide", keyword_value("top")),
        decl("listStyleImage", keyword_value("none"))
    ])
}

pub(crate) fn unrenderable_properties(report: &RenderReport) -> Vec<String> {
    report
        .unrenderable
        .iter()
        .map(|item| item.property.clone())
        .collect()
}
