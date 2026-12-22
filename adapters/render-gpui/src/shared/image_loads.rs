//! Whether the painter has drawable bytes for each content image and list-marker image.
//! The painter leaves an image blank when its bytes are missing (not in the archive, not a
//! project file, or a remote URL) or do not decode; this reports those images by name.
use super::{context::SharedPaintContext, image_content, marker_image};
use crate::RenderEnv;
use serde_json::Value;

const MISSING: &str = "the image bytes are missing or cannot be decoded, so it is left blank";

impl SharedPaintContext {
    /// Whether the `img` `node` has bytes that draw: an SVG document or a raster image.
    fn loads(&self, node: &Value, env: &RenderEnv) -> bool {
        self.vector_image(node, env).is_some()
            || self
                .adjusted_image(node, env, 1.0, image_content::FROM_IMAGE)
                .is_some()
    }

    /// Report each content image and list-marker image the painter would leave blank.
    pub fn report_unloaded_images(&self, env: &RenderEnv, report: &mut crate::RenderReport) {
        for node in self.nodes.values() {
            if let Some(marker) = marker_image::of(node)
                && !self.loads(&marker, env)
            {
                report.push(crate::issue(
                    "listMarkerContent",
                    "list marker image",
                    MISSING,
                    false,
                ));
            }
            let named = crate::string_prop(node, "assetSrc")
                .or_else(|| crate::string_prop(node, "src"))
                .is_some();
            if node["tag"] != "svg"
                && super::context::is_image(node)
                && named
                && !self.loads(node, env)
            {
                report.push(crate::issue("src", "image", MISSING, false));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context(nodes: Vec<Value>) -> SharedPaintContext {
        let mut context = SharedPaintContext {
            archive_only: true,
            ..Default::default()
        };
        for (index, node) in nodes.into_iter().enumerate() {
            context.nodes.insert(format!("n{index}"), node);
        }
        context
    }

    fn reasons(context: &SharedPaintContext) -> Vec<String> {
        let mut report = crate::RenderReport::default();
        context.report_unloaded_images(&RenderEnv::default(), &mut report);
        report
            .unresolved
            .iter()
            .chain(&report.unrenderable)
            .map(|issue| format!("{}: {}", issue.property, issue.reason))
            .collect()
    }

    const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>"#;

    fn marker(asset: &str) -> Value {
        serde_json::json!({"tag": "li", "marker": {"content": {"kind": "image", "image": {
            "paint": {"kind": "image", "reference": {"kind": "asset", "asset": asset}},
            "intrinsicWidth": 20.0, "intrinsicHeight": 10.0}}}})
    }

    fn img(asset: &str) -> Value {
        serde_json::json!({"kind": "element", "tag": "img",
            "props": {"assetSrc": {"kind": "literal", "value": asset}}})
    }

    #[test]
    fn an_svg_marker_and_a_loaded_image_are_drawn() {
        let context = context(vec![marker("asset-a.svg"), img("asset-a.svg")]);
        context.insert_image_asset("asset-a.svg".into(), SVG.into());
        assert!(reasons(&context).is_empty(), "{:?}", reasons(&context));
    }

    #[test]
    fn images_without_bytes_or_that_do_not_decode_are_reported() {
        let context = context(vec![
            marker("asset-missing.png"),
            img("asset-missing.png"),
            img("asset-broken.png"),
        ]);
        context.insert_image_asset("asset-broken.png".into(), b"not an image".as_slice().into());
        assert_eq!(
            reasons(&context),
            [
                format!("listMarkerContent: {MISSING}"),
                format!("src: {MISSING}"),
                format!("src: {MISSING}"),
            ]
        );
    }
}
