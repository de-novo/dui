//! List-marker images (`list-style-image`, `::marker { content: url() }`): painted in the
//! rectangle `dui-layout` gave the marker symbol, and checked for bytes like an `img`.

use crate::RenderEnv;
use dui_core::source_model as sm;
use gpui::{Bounds, Corners, Window, point, px, size};
use serde_json::Value;
use std::collections::BTreeMap;

/// A list-marker image as the props of an `img`, so it loads like one: an archive asset
/// by `assetSrc`, a project path by `src`, and an SVG drawn at its natural width.
pub(super) fn node(image: &Value) -> Option<Value> {
    let reference = image.pointer("/paint/reference")?;
    let literal = |value: &Value| serde_json::json!({"kind": "literal", "value": value});
    let mut props = serde_json::Map::new();
    match reference["kind"].as_str()? {
        "asset" => props.insert("assetSrc".into(), literal(&reference["asset"])),
        "project" => props.insert("src".into(), literal(&reference["path"])),
        _ => return None,
    };
    if let Some(width) = image.get("intrinsicWidth") {
        props.insert("intrinsicWidth".into(), literal(width));
    }
    Some(serde_json::json!({"kind": "element", "tag": "img", "props": props}))
}

/// The marker image of the list item `owner_id` as an `img`, if it has one.
pub(super) fn of(owner: &Value) -> Option<Value> {
    owner.pointer("/marker/content/image").and_then(node)
}

/// `listStyleImage` is drawn through the list item's model marker, whose content is
/// reported on its own (`listMarkerContent`), so the property itself needs no report.
pub(crate) fn support(property: &str) -> Option<Result<(), &'static str>> {
    (property == "listStyleImage").then_some(Ok(()))
}

/// Whether a style property is drawn through the list item's model marker.
pub(crate) fn drawn_by_marker(property: &str) -> bool {
    support(property).is_some()
}

/// The marker symbol's paint as the one fill layer it is drawn as.
fn layer(paint: &sm::FillPaint) -> Value {
    serde_json::json!({ "paint": paint })
}

/// Draws the marker symbol's paint over its rectangle in the marker box `node`. `values`
/// are the list item's, for its image filters and sampling.
pub(super) fn paint(
    node: &dui_layout::BoxNode,
    symbol: &dui_layout::ListMarkerSymbol,
    (opacity, values, env): (f32, &BTreeMap<String, crate::RValue>, &RenderEnv),
    window: &mut Window,
) {
    let Some(layer) = symbol.paint.as_ref().map(layer) else {
        return;
    };
    let rect = Bounds {
        origin: point(
            px((node.x + symbol.x) as f32),
            px((node.y + symbol.y) as f32),
        ),
        size: size(px(symbol.width as f32), px(symbol.height as f32)),
    };
    let tile = (rect, (symbol.width as f32, symbol.height as f32));
    if let Some(image) = crate::fill_layers::sprite(&layer, tile, opacity, (values, env), window) {
        crate::transform::image(window, rect, rect, Corners::default(), image);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marker_paint_is_a_fill_layer_that_can_be_drawn() {
        let paint = serde_json::json!({"kind":"linearGradient","angle":0.0,"stops":[
            {"color":"#ff0000"},{"color":"#0000ff"}]});
        let paint = serde_json::from_value(paint).expect("a gradient");
        let layers = serde_json::json!({"kind":"fillLayers","layers":[layer(&paint)]});
        let found = crate::fill_layers::unsupported_layer(&layers, &RenderEnv::default());
        assert_eq!(found, None);
    }

    #[test]
    fn a_marker_image_loads_like_an_img_from_its_asset_or_project_path() {
        let image = |reference: Value| {
            serde_json::json!({"kind":"image","paint":{"kind":"image","reference":reference},
                "intrinsicWidth":20.0,"intrinsicHeight":10.0})
        };
        let asset = node(&image(
            serde_json::json!({"kind":"asset","asset":"asset-x.svg","sha256":"x","bytes":1}),
        ))
        .expect("asset");
        assert_eq!(
            crate::string_prop(&asset, "assetSrc").as_deref(),
            Some("asset-x.svg")
        );
        assert_eq!(asset["props"]["intrinsicWidth"]["value"], 20.0);
        let project = node(&image(
            serde_json::json!({"kind":"project","path":"images/dot.png"}),
        ))
        .expect("project");
        assert_eq!(
            crate::string_prop(&project, "src").as_deref(),
            Some("images/dot.png")
        );
        assert!(
            node(&image(
                serde_json::json!({"kind":"external","url":"https://x"})
            ))
            .is_none()
        );
    }
}
