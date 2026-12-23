//! The object bounding box of the basic shapes and of `<image>`.

use super::{
    geometry::{SvgRect, SvgViewport},
    lengths::{
        SvgLengthAxis, svg_ellipse_radius, svg_geometry_from_attribute, svg_geometry_length,
        svg_length_prop, svg_non_negative, svg_numbers, svg_prop_checked,
    },
    path_bbox::svg_path_object_bbox,
};
use dui_core::source_model as sm;

pub(super) fn svg_primitive_bbox(
    element: &sm::Element,
    viewport: Option<SvgViewport>,
) -> Result<Option<SvgRect>, String> {
    let tag = element.tag.to_ascii_lowercase();
    match tag.as_str() {
        "rect" | "image" => {
            // `auto` (the initial value) is 0 for a rect but the image's natural size for an
            // image (SVG 2 §8.12), which this proof does not load.
            if tag == "image"
                && (svg_prop_checked(element, "width")?.is_none()
                    || svg_prop_checked(element, "height")?.is_none())
            {
                return Err("SVG image auto size is not proven".to_owned());
            }
            let width = svg_non_negative(
                svg_geometry_length(element, "width", 0.0, SvgLengthAxis::Horizontal, viewport)?,
                "width",
            )?;
            let height = svg_non_negative(
                svg_geometry_length(element, "height", 0.0, SvgLengthAxis::Vertical, viewport)?,
                "height",
            )?;
            let x = svg_geometry_length(element, "x", 0.0, SvgLengthAxis::Horizontal, viewport)?;
            let y = svg_geometry_length(element, "y", 0.0, SvgLengthAxis::Vertical, viewport)?;
            // SVG 2 §10.2 / §12.2: a zero width or height disables rendering of the element.
            if width == 0.0 || height == 0.0 {
                return Ok(None);
            }
            Ok(Some(SvgRect {
                x,
                y,
                width,
                height,
            }))
        }
        "circle" => {
            let radius = svg_non_negative(
                svg_geometry_length(element, "r", 0.0, SvgLengthAxis::Diagonal, viewport)?,
                "r",
            )?;
            let cx = svg_geometry_length(element, "cx", 0.0, SvgLengthAxis::Horizontal, viewport)?;
            let cy = svg_geometry_length(element, "cy", 0.0, SvgLengthAxis::Vertical, viewport)?;
            // SVG 2 §10.3: a radius of zero disables rendering of the circle.
            if radius == 0.0 {
                return Ok(None);
            }
            Ok(Some(SvgRect {
                x: cx - radius,
                y: cy - radius,
                width: radius * 2.0,
                height: radius * 2.0,
            }))
        }
        "ellipse" => {
            // SVG 2 §10.4: an `auto` (or omitted) radius uses the used value of the other
            // radius; if both are `auto`, both used values are 0 and rendering is disabled.
            let rx_opt = svg_ellipse_radius(element, "rx", SvgLengthAxis::Horizontal, viewport)?;
            let ry_opt = svg_ellipse_radius(element, "ry", SvgLengthAxis::Vertical, viewport)?;
            let cx = svg_geometry_length(element, "cx", 0.0, SvgLengthAxis::Horizontal, viewport)?;
            let cy = svg_geometry_length(element, "cy", 0.0, SvgLengthAxis::Vertical, viewport)?;
            let (rx, ry) = match (rx_opt, ry_opt) {
                (Some(rx), Some(ry)) => (rx, ry),
                (Some(rx), None) => (rx, rx),
                (None, Some(ry)) => (ry, ry),
                (None, None) => (0.0, 0.0),
            };
            if rx == 0.0 || ry == 0.0 {
                return Ok(None);
            }
            Ok(Some(SvgRect {
                x: cx - rx,
                y: cy - ry,
                width: rx * 2.0,
                height: ry * 2.0,
            }))
        }
        "line" => {
            let x1 = svg_length_prop(element, "x1", 0.0, SvgLengthAxis::Horizontal, viewport)?;
            let y1 = svg_length_prop(element, "y1", 0.0, SvgLengthAxis::Vertical, viewport)?;
            let x2 = svg_length_prop(element, "x2", 0.0, SvgLengthAxis::Horizontal, viewport)?;
            let y2 = svg_length_prop(element, "y2", 0.0, SvgLengthAxis::Vertical, viewport)?;
            Ok(Some(SvgRect {
                x: x1.min(x2),
                y: y1.min(y2),
                width: (x2 - x1).abs(),
                height: (y2 - y1).abs(),
            }))
        }
        "polygon" | "polyline" => {
            let Some(points_text) = svg_prop_checked(element, "points")? else {
                return Ok(None);
            };
            let values = svg_numbers(&points_text)
                .ok_or_else(|| "SVG points are not a proven number list".to_owned())?;
            if values.len() % 2 != 0 {
                return Err("SVG points have an odd coordinate count".to_owned());
            }
            if values.is_empty() {
                return Ok(None);
            }
            let mut rect: Option<SvgRect> = None;
            for pair in values.as_chunks::<2>().0 {
                let point = SvgRect {
                    x: pair[0],
                    y: pair[1],
                    width: 0.0,
                    height: 0.0,
                };
                rect = Some(rect.map_or(point, |left| left.union(point)));
            }
            Ok(rect)
        }
        "path" => {
            svg_geometry_from_attribute(element, "d")?;
            let Some(data) = svg_prop_checked(element, "d")? else {
                return Ok(None);
            };
            svg_path_object_bbox(&data)
        }
        "use" => Err("SVG use shadow-tree geometry is not proven".to_owned()),
        "text" | "tspan" | "textpath" => Err("SVG text geometry is not proven".to_owned()),
        "foreignobject" => Err("SVG foreignObject geometry is not proven".to_owned()),
        "switch" => Err("SVG switch geometry is not proven".to_owned()),
        _ => Err(format!(
            "SVG element {} geometry is unsupported",
            element.tag
        )),
    }
}
