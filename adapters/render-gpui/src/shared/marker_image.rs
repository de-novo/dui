//! List-marker images (`list-style-image`, `::marker { content: url() }`), drawn at the
//! rectangle dui-layout gave the marker and loaded like an `img`.
use super::{SharedPainter, image_content};
use dui_layout::BoxNode;
use gpui::{Bounds, Corners, Pixels, Window, point, px, size};
use serde_json::Value;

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

/// Whether a style property is drawn through the list item's model marker, whose content
/// is reported on its own (`listMarkerContent`), so the property itself needs no report.
pub(crate) fn drawn_by_marker(property: &str) -> bool {
    property == "listStyleImage"
}

impl SharedPainter<'_> {
    /// An image marker at the rectangle dui-layout gave it. The image comes from the list
    /// item's model marker. One whose bytes are missing or do not decode stays blank and is
    /// reported by [`super::SharedPaintContext::report_unloaded_images`].
    pub(super) fn paint_marker_image(
        &self,
        node: &BoxNode,
        symbol: &dui_layout::ListMarkerSymbol,
        owner_id: &str,
        opacity: f32,
        window: &mut Window,
    ) {
        if symbol.width <= 0.0 || symbol.height <= 0.0 {
            return;
        }
        let Some(image) = self.context.nodes.get(owner_id).and_then(of) else {
            return;
        };
        let rect = Bounds {
            origin: point(
                px((node.x + symbol.x) as f32),
                px((node.y + symbol.y) as f32),
            ),
            size: size(px(symbol.width as f32), px(symbol.height as f32)),
        };
        let adjust = image_content::FROM_IMAGE;
        let pixels = match self.context.vector_image(&image, self.env) {
            // An SVG is drawn on the device pixels of the marker box, as Chrome does.
            Some(vector) => {
                let device = window.scale_factor() * crate::transform::raster_stretch(rect);
                let side = |length: Pixels| crate::raster::svg_side(f32::from(length), device);
                let sides = (side(rect.size.width), side(rect.size.height));
                self.context.vector_pixels(vector, sides, opacity, adjust)
            }
            None => self
                .context
                .adjusted_image(&image, self.env, opacity, adjust),
        };
        let Some(pixels) = pixels else {
            return;
        };
        let pixels = crate::color_filter::image(pixels);
        crate::transform::image(window, rect, rect, Corners::default(), pixels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
