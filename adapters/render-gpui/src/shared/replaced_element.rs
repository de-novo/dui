//! A drawing in place of all its element paints (`replacesElement` in the model), such as the
//! picture that a program of the app made of it. The element keeps what applies to it as a
//! whole, and its own background, borders and shadows are in the picture.

use super::{
    drawing,
    painter::SharedPainter,
    style_values::{Rect, frame},
};
use dui_core::source_model as sm;
use dui_layout::BoxNode;
use gpui::{App, Bounds, Corners, Window, point, px, size};
use serde_json::Value;

const OTHER_SIZE: &str = "the picture of the element was made for a box of another size";

/// The properties that place a box in the page or apply to all it has painted.
const WHOLE: &[&str] = &[
    "display",
    "float",
    "position",
    "top",
    "right",
    "bottom",
    "left",
    "zIndex",
    "order",
    "visibility",
    "placementVisibility",
    "contentVisibility",
    "opacity",
    "opacityCompositing",
    "filter",
    "blurRamp",
    "blendMode",
    "isolation",
    "clipShape",
    "maskLayers",
    "maskBorder",
    "reflection",
    "willChange",
    "topLayer",
    "topLayerScope",
    "transform",
    "transformOriginX",
    "transformOriginY",
    "transformOriginZ",
    "transformReferenceBox",
    "transformDepthMode",
    "perspectiveDistance",
    "perspectiveOriginX",
    "perspectiveOriginY",
    "backFaceVisibility",
    "offsetPath",
    "offsetDistance",
    "offsetRotateMode",
    "offsetRotateAngle",
    "offsetAnchorX",
    "offsetAnchorY",
    "offsetPositionX",
    "offsetPositionY",
];

/// Whether the drawing of a model node stands in place of all the node paints.
pub(crate) fn replaces(node: &Value) -> bool {
    node.pointer("/drawing/replacesElement").is_some()
}

/// Whether a value of such a node still applies.
pub(crate) fn applies(property: &str) -> bool {
    WHOLE.contains(&property)
}

/// Paints the drawing at its place around the border box, one unit a CSS pixel, uncut. Gives
/// false for an element that has no such drawing.
pub(super) fn paint(
    painter: &SharedPainter<'_>,
    (node, entry): (&BoxNode, &Value),
    opacity: f32,
    (window, cx): (&mut Window, &App),
) -> bool {
    let Some(drawing) = drawing::read(entry) else {
        return false;
    };
    let Some(place) = drawing.replaces_element else {
        return false;
    };
    let rect = frame(node);
    if !made_for(rect, place, painter.scale) {
        crate::raster::report("drawing", OTHER_SIZE);
        return true;
    }
    let length = |units: f64| px(units as f32 * painter.scale);
    let draw: Rect = Bounds {
        origin: rect.origin + point(length(place.x), length(place.y)),
        size: size(length(drawing.width), length(drawing.height)),
    };
    let key = format!("{}*element", node.id);
    if let Some(image) = drawing::placed(
        painter,
        (node, &key),
        &drawing,
        (draw, opacity),
        (window, cx),
    ) {
        let image = crate::color_filter::image(image);
        crate::transform::image(window, draw, draw, Corners::default(), image);
    }
    true
}

/// Whether the box has the size the picture was made for, but for the rounding of layout.
fn made_for(rect: Rect, place: sm::ReplacedElement, scale: f32) -> bool {
    let near =
        |length: gpui::Pixels, made: f64| (f64::from(f32::from(length) / scale) - made).abs() < 0.5;
    near(rect.size.width, place.width) && near(rect.size.height, place.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_only_for_a_box_of_its_own_size() {
        let place = sm::ReplacedElement {
            x: -6.0,
            y: 0.0,
            width: 84.0,
            height: 40.0,
        };
        let rect = |width: f32| Bounds::new(point(px(3.0), px(5.0)), size(px(width), px(80.0)));
        assert!(made_for(rect(168.4), place, 2.0));
        assert!(!made_for(rect(170.0), place, 2.0));
        assert!(!made_for(rect(168.0), place, 1.0));
    }

    #[test]
    fn the_own_paint_of_a_replaced_element_is_in_its_picture() {
        let node = |drawing: Value| {
            serde_json::json!({"kind": "element", "tag": "div", "drawing": drawing, "style": [
                {"property": "background", "value": {"kind": "color", "value": "#ff0000"}},
                {"property": "shaderEffect", "value": {"kind": "keyword", "value": "color"}},
                {"property": "opacity", "value": {"kind": "number", "value": 0.5}}
            ]})
        };
        let names = |drawing: Value| {
            let style = crate::compute_style_in(
                &node(drawing),
                &Default::default(),
                &Default::default(),
                &crate::RenderEnv::default(),
                super::super::paint_units::ElementUnits::Nominal,
            );
            style.values.into_keys().collect::<Vec<_>>()
        };
        let place = serde_json::json!({"x": 0, "y": 0, "width": 9, "height": 9});
        assert_eq!(
            names(serde_json::json!({"replacesElement": place})),
            ["opacity"]
        );
        assert!(names(serde_json::json!({})).contains(&"background".to_owned()));
    }
}
