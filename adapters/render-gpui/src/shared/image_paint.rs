//! Paints an image fitted into its box, or the mark of a missing one.

use super::{
    clips::with_clip,
    drawing, image_content, image_slice, image_view_box,
    images::Image,
    inline_drawing, native_paint,
    painter::SharedPainter,
    radii::{EllipticalRadii, circular_radii, contour_point, elliptical_radii, inset},
    replaced_element,
    style_values::{Rect, Values, edges, frame, keyword, length_px_value},
    symbol_image,
};
use crate::{RenderEnv, hsla};
use dui_layout::BoxNode;
use gpui::{App, BorderStyle, Bounds, Corners, Window, px, size};
use serde_json::Value;

pub(super) fn fitted_rect(
    area: Rect,
    intrinsic: (f32, f32),
    values: &Values,
    env: &RenderEnv,
    scale: f32,
) -> Option<Rect> {
    let (w, h) = intrinsic;
    if w <= 0. || h <= 0. || area.is_empty() {
        return None;
    }
    let (aw, ah) = (f32::from(area.size.width), f32::from(area.size.height));
    let contain = (aw / w).min(ah / h);
    let scaled = |factor| (w * factor, h * factor);
    let (width, height) = match keyword(values, "replacedContentFit").unwrap_or("fill") {
        "fill" => (aw, ah),
        "contain" => scaled(contain),
        "cover" => scaled((aw / w).max(ah / h)),
        "fit-width" => scaled(aw / w),
        "fit-height" => scaled(ah / h),
        "none" => scaled(scale),
        "scale-down" => scaled(contain.min(scale)),
        _ => return None,
    };
    positioned_rect(area, (width, height), values, env, scale)
}

/// Position a replaced picture after its sizing rule has resolved both axes.
pub(super) fn positioned_rect(
    area: Rect,
    (width, height): (f32, f32),
    values: &Values,
    env: &RenderEnv,
    scale: f32,
) -> Option<Rect> {
    let (aw, ah) = (f32::from(area.size.width), f32::from(area.size.height));
    let axis = |name: &str, free: f32| -> Option<f32> {
        let Some(crate::RValue::Position(pos)) = values.get("replacedContentPosition") else {
            return Some(free * 0.5);
        };
        let axis = pos.get(name)?;
        let align = axis.get("alignment")?.as_f64()? as f32;
        let offset = if let Some(offset) = axis.get("offset") {
            let font_size =
                length_px_value(values, "fontSize").map_or(env.root_font_size, |v| v / scale);
            crate::length_sum::measured(offset, |term| {
                Some(match crate::length_px(term, env, font_size, free)? {
                    crate::LengthValue::Px(v) => v * scale,
                    crate::LengthValue::Fraction(v) => free * v,
                })
            })?
        } else {
            0.
        };
        Some(free * align + offset)
    };
    Some(Bounds {
        origin: area.origin + contour_point(axis("x", aw - width)?, axis("y", ah - height)?),
        size: size(px(width), px(height)),
    })
}

pub(super) fn paint_image_node(
    painter: &SharedPainter<'_>,
    node: &BoxNode,
    model_node: &Value,
    values: &Values,
    opacity: f32,
    (window, cx): (&mut Window, &App),
) {
    if replaced_element::paint(painter, (node, model_node), opacity, (window, cx)) {
        return;
    }
    if native_paint::redacted(values) {
        let (padding, radii) = inset(frame(node), EllipticalRadii::default(), edges(node.border));
        let (area, _) = inset(padding, radii, edges(node.padding));
        native_paint::paint_box(area, values, opacity, window);
        return;
    }
    if model_node.get("symbol").is_some() {
        symbol_image::paint(painter, node, model_node, values, opacity, window);
        return;
    }
    let rect = frame(node);
    let (padding, radii) = inset(rect, elliptical_radii(values, rect), edges(node.border));
    let (area, radii) = inset(padding, radii, edges(node.padding));
    if area.is_empty() {
        return;
    }
    if !drawing::has_drawing(model_node) && !is_svg(model_node) && image_slice::applies(values) {
        image_slice::paint_node(
            painter,
            (node, model_node),
            values,
            (area, radii),
            opacity,
            window,
        );
        return;
    }
    let found = if drawing::has_drawing(model_node) {
        let whole = (node, model_node, drawing::Part::Whole);
        drawing::image(painter, whole, values, (area, opacity), (window, cx))
    } else if is_svg(model_node) {
        if inline_drawing::through_transform(
            painter,
            model_node,
            values,
            (area, radii, opacity),
            window,
        ) {
            return;
        }
        for (image, draw) in
            inline_drawing::picture(painter, model_node, values, (area, opacity), window)
        {
            let image = crate::color_filter::image(image);
            rounded_image(window, (area, radii), draw, &image);
        }
        return;
    } else {
        let scale = window.scale_factor();
        let device = |draw| scale * crate::transform::raster_stretch(draw);
        let sample = |image, covered| {
            let image = painter.context.images.borrow_mut().levels.sample(
                painter.context.web,
                values,
                image,
                covered,
            );
            crate::nearest::sampled(values, image, covered, window)
        };
        let place = (area, opacity);
        fitted_picture(painter, (node, model_node), values, place, device, sample)
    };
    let Some((image, draw)) = found else {
        return;
    };
    rounded_image(
        window,
        (area, radii),
        draw,
        &crate::color_filter::image(image),
    );
}

/// Paints an image into `draw`, cut to the rounded `area`. GPUI smooths circular corners, but
/// rounds the visible intersection: an image that leaves part of the area free is cut to the
/// area's shape instead, and never at its own edges.
pub(crate) fn rounded_image(
    window: &mut Window,
    (area, radii): (Rect, EllipticalRadii),
    draw: Rect,
    image: &Image,
) {
    if area.intersect(&draw) == area
        && let Some(corners) = circular_radii(area, radii)
    {
        crate::transform::with_mask(window, area, &mut |window| {
            crate::transform::image(window, area, draw, corners, image.clone());
        });
    } else {
        with_clip(window, area, radii, |window| {
            crate::transform::image(window, area, draw, Corners::default(), image.clone());
        });
    }
}

fn is_svg(model_node: &Value) -> bool {
    model_node.get("tag").and_then(Value::as_str) == Some("svg")
}

/// The pixels of an image fitted into its content box and where they go. `device` gives the
/// device pixels per layout pixel of the place that the image takes.
pub(super) fn fitted_picture(
    painter: &SharedPainter<'_>,
    (node, model_node): (&BoxNode, &Value),
    values: &Values,
    (area, opacity): (Rect, f32),
    device: impl Fn(Rect) -> f32,
    sample: impl FnOnce(Image, (u32, u32)) -> Image,
) -> Option<(Image, Rect)> {
    let adjust = image_content::adjust(values);
    let vector = painter.context.vector_image(model_node, painter.env);
    let decoded = match &vector {
        Some(_) => None,
        None => painter
            .context
            .adjusted_image(model_node, painter.env, opacity, adjust),
    };
    let unscaled = (
        f32::from(area.size.width) / painter.scale,
        f32::from(area.size.height) / painter.scale,
    );
    let natural = match (&vector, &decoded) {
        (Some((_, vector)), _) => {
            adjust.upright(vector.natural().default_size(adjust.upright(unscaled)))
        }
        (None, Some(image)) => {
            let pixels = image.size(0);
            let resolution = image_content::resolution(values);
            (
                pixels.width.0 as f32 / resolution,
                pixels.height.0 as f32 / resolution,
            )
        }
        (None, None) => return None,
    };
    // `imageCrop`: the view box is fitted like a whole image and the image is drawn
    // around it. Chrome 159 clips it to the content box only, not to the view box.
    let view_box = node.image_view_box.as_ref();
    let shown_natural = image_view_box::natural(natural, view_box);
    let shown = fitted_rect(area, shown_natural, values, painter.env, painter.scale)?;
    let draw = image_view_box::whole(shown, view_box);
    let image = decoded.or_else(|| {
        let size = crate::raster::svg_size(sides(draw), device(draw));
        painter
            .context
            .vector_pixels(vector?, size, opacity, adjust)
    })?;
    let image = sample(image, crate::raster::svg_size(sides(draw), device(draw)));
    if view_box.is_none() {
        return Some((image, draw));
    }
    painter
        .context
        .visible_part(image, draw, area.intersect(&draw))
}

fn sides(area: Rect) -> (f32, f32) {
    (f32::from(area.size.width), f32::from(area.size.height))
}

/// The mark of content this renderer has no picture of. The report says what it is.
pub(super) fn paint_missing(rect: Rect, window: &mut Window) {
    let mut marker = gpui::outline(rect, hsla(0xd97706ff), BorderStyle::Dashed);
    marker.background = hsla(0xd9770622).into();
    crate::transform::paint_quad(window, marker, Some(hsla(0xd9770622)));
}

#[cfg(test)]
mod tests {
    use super::fitted_rect;
    use crate::{
        RValue::{Keyword, Position},
        RenderEnv,
        shared::{radii::contour_point, style_values::Values, tests::rect},
    };
    use gpui::{Bounds, px, size};
    use serde_json::json;

    #[test]
    fn all_image_fits_use_intrinsic_size_and_signed_free_space() {
        let area = rect(100., 100.);
        for (fit, intrinsic, w, h) in [
            ("fill", (80., 40.), 100., 100.),
            ("cover", (80., 40.), 200., 100.),
            ("contain", (80., 40.), 100., 50.),
            ("none", (80., 40.), 80., 40.),
            ("scale-down", (80., 40.), 80., 40.),
            ("scale-down", (400., 200.), 100., 50.),
            ("cover", (20., 50.), 100., 250.),
            ("fit-width", (80., 40.), 100., 50.),
            ("fit-height", (80., 40.), 200., 100.),
        ] {
            let values = Values::from([("replacedContentFit".into(), Keyword(fit.into()))]);
            let draw = fitted_rect(area, intrinsic, &values, &RenderEnv::default(), 1.)
                .expect("valid image");
            assert_eq!(draw.size, size(px(w), px(h)));
            assert_eq!(draw.center(), area.center());
        }
        assert!(fitted_rect(area, (0., 50.), &Values::new(), &RenderEnv::default(), 1.).is_none());
    }

    #[test]
    fn object_position_scales_lengths_and_uses_negative_free_space_for_percentages() {
        let mut values = Values::from([
            ("replacedContentFit".into(), Keyword("cover".into())),
            (
                "replacedContentPosition".into(),
                Position(json!({
                    "kind":"position","x":{"alignment":1,"offset":{"unit":"percent","value":-25}},
                    "y":{"alignment":0,"offset":{"unit":"px","value":-8}}
                })),
            ),
        ]);
        let area = Bounds {
            origin: contour_point(10., 20.),
            ..rect(100., 100.)
        };
        let draw = |values: &Values| {
            fitted_rect(area, (200., 100.), values, &RenderEnv::default(), 0.5).expect("fit")
        };
        assert_eq!(draw(&values).origin, contour_point(-65., 16.));
        values.insert("replacedContentFit".into(), Keyword("fill".into()));
        assert_eq!(draw(&values).origin, contour_point(10., 16.));
        values.insert("replacedContentFit".into(), Keyword("none".into()));
        assert_eq!(draw(&values).size, size(px(100.), px(50.)));
    }
}
