//! The nine-part cut of a content image (`imageSlice`: UIKit cap insets, Core Animation
//! `contentsCenter`, Flutter `centerSlice`).
//!
//! The slice cuts the shown image (after `imageCrop`) as a border image's slice does:
//! numbers are image pixels and percentages are of the image's size. The image fills the
//! content box. Its corners keep their natural size, scaled by the card zoom; the edges
//! keep their thickness and fill their side as `repeat` says, and the middle fills what is
//! left. Corners that do not fit shrink by one factor, as a border image's widths do.

use super::{
    border_image::{self, Nine},
    clips::with_clip,
    image_content, image_view_box,
    images::Image,
    painter::SharedPainter,
    radii::EllipticalRadii,
    style_values::{Rect, Values},
};
use crate::{RValue, pixels_f32};
use dui_layout::BoxNode;
use gpui::{Bounds, Window, point, px, size};
use serde_json::Value;

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

pub(super) const VALUE: &str = "image slice is not none or an image slice value";

fn value(values: &Values) -> Option<&Value> {
    match values.get("imageSlice") {
        Some(RValue::NineSlice(value)) => Some(value),
        Some(
            RValue::Length(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::FillLayers(_)
            | RValue::TextShadows(_)
            | RValue::Position(_)
            | RValue::Image(_),
        )
        | None => None,
    }
}

/// Whether `imageSlice` is drawn, and why not. `None` for other properties.
pub(crate) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    (property == "imageSlice").then(|| match values.get(property) {
        None | Some(RValue::NineSlice(_)) => Ok(()),
        Some(RValue::Keyword(keyword)) if keyword == "none" => Ok(()),
        Some(_) => Err(VALUE),
    })
}

/// Whether the image is drawn cut into nine parts.
pub(super) fn applies(values: &Values) -> bool {
    value(values).is_some()
}

/// The four slices in pixels of `sprite`, which shows `image_pixels` image pixels.
fn slices(value: &Value, sprite: (f32, f32), image_pixels: (f32, f32)) -> [f32; 4] {
    let mut out = [0.0; 4];
    for (side, slot) in out.iter_mut().enumerate() {
        let length = border_image::across(side, sprite);
        let per_pixel = length / border_image::across(side, image_pixels).max(f32::MIN_POSITIVE);
        let amount = value.get("slice").and_then(|slice| slice.get(SIDES[side]));
        let slice = match amount {
            Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0) as f32 * per_pixel,
            Some(Value::Object(length_value)) => {
                let percent = length_value
                    .get("value")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0) as f32;
                percent * length / 100.0
            }
            Some(_) | None => 0.0,
        };
        *slot = slice.clamp(0.0, length);
    }
    out
}

/// Draws the content image of `node` cut into nine parts over its content box `area`,
/// clipped to the content box's `radii`.
pub(super) fn paint_node(
    painter: &SharedPainter<'_>,
    (node, model_node): (&BoxNode, &Value),
    values: &Values,
    (area, radii): (Rect, EllipticalRadii),
    opacity: f32,
    window: &mut Window,
) {
    let adjust = image_content::adjust(values);
    let resolution = image_content::resolution(values);
    // The whole image in its pixels, its size in image pixels and its natural size.
    let (whole, image_pixels, natural) = match painter.context.vector_image(model_node, painter.env)
    {
        Some(vector) => {
            let unscaled = (
                f32::from(area.size.width) / painter.scale,
                f32::from(area.size.height) / painter.scale,
            );
            let natural = adjust.upright(vector.1.natural().default_size(adjust.upright(unscaled)));
            let device =
                window.scale_factor() * crate::transform::raster_stretch(area) * painter.scale;
            let side = |length: f32| crate::raster::svg_side(length, device);
            let pixels = (side(natural.0), side(natural.1));
            let Some(image) = painter
                .context
                .vector_pixels(vector, pixels, opacity, adjust)
            else {
                return;
            };
            (image, natural, natural)
        }
        None => {
            let Some(image) =
                painter
                    .context
                    .adjusted_image(model_node, painter.env, opacity, adjust)
            else {
                return;
            };
            let pixels = image.size(0);
            let texels = (pixels.width.0 as f32, pixels.height.0 as f32);
            (
                image,
                texels,
                (texels.0 / resolution, texels.1 / resolution),
            )
        }
    };
    // `imageCrop`: the slice cuts the part that is shown.
    let view_box = node.image_view_box.as_ref();
    let (sprite, image_pixels, natural) = match view_box {
        Some(view) => {
            let frame = Bounds {
                origin: point(px(0.0), px(0.0)),
                size: size(px(natural.0), px(natural.1)),
            };
            let shown = Bounds {
                origin: point(px(natural.0 * view.x as f32), px(natural.1 * view.y as f32)),
                size: size(
                    px(natural.0 * view.width as f32),
                    px(natural.1 * view.height as f32),
                ),
            };
            let Some((part, _)) = painter.context.visible_part(whole, frame, shown) else {
                return;
            };
            (
                part,
                image_view_box::natural(image_pixels, view_box),
                image_view_box::natural(natural, view_box),
            )
        }
        None => (whole, image_pixels, natural),
    };
    with_clip(window, area, radii, |window| {
        paint(
            window,
            area,
            &sprite,
            (image_pixels, natural),
            values,
            painter.scale,
        );
    });
}

/// Draws `sprite`, the shown image in its own pixels, cut into nine parts over `area`.
/// `image_pixels` is the shown image's size in image pixels and `natural` its natural size
/// in CSS pixels; `scale` is the card zoom.
fn paint(
    window: &mut Window,
    area: Rect,
    sprite: &Image,
    (image_pixels, natural): ((f32, f32), (f32, f32)),
    values: &Values,
    scale: f32,
) {
    let Some(value) = value(values) else {
        return;
    };
    let pixels = sprite.size(0);
    let size = (pixels.width.0 as f32, pixels.height.0 as f32);
    if size.0 <= 0.0 || size.1 <= 0.0 || natural.0 <= 0.0 || natural.1 <= 0.0 {
        return;
    }
    let slice = slices(value, size, image_pixels);
    // Painted pixels per sprite pixel along each axis.
    let unit = (natural.0 * scale / size.0, natural.1 * scale / size.1);
    let widths = [
        slice[0] * unit.1,
        slice[1] * unit.0,
        slice[2] * unit.1,
        slice[3] * unit.0,
    ];
    let box_area = [
        pixels_f32(area.origin.x),
        pixels_f32(area.origin.y),
        pixels_f32(area.size.width),
        pixels_f32(area.size.height),
    ];
    let nine = Nine {
        area: box_area,
        image: size,
        slice,
        widths: border_image::fit_widths(widths, (box_area[2], box_area[3])),
        fill: true,
        repeat: (
            border_image::repeat(value, "x"),
            border_image::repeat(value, "y"),
        ),
        unit: unit.0,
    };
    border_image::draw(window, sprite, &nine, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_are_image_pixels_and_percentages_are_of_the_image() {
        let value = json!({
            "slice": {
                "top": 3,
                "right": {"value": 25, "unit": "percent"},
                "bottom": 30,
                "left": 0,
            }
        });
        // A 12x12 image rasterized at 24x24 pixels: one image pixel is two sprite pixels.
        assert_eq!(
            slices(&value, (24.0, 24.0), (12.0, 12.0)),
            [6.0, 6.0, 24.0, 0.0]
        );
    }
}
