//! Layered box fills: tile size, position, repeat, origin and clip of each layer
//! (CSS Backgrounds 3 §3, <https://www.w3.org/TR/css-backgrounds-3/#backgrounds>).
use crate::{
    RValue, RenderEnv, RenderIssue, fill_area, fill_axis_position, fill_length_px,
    fill_paint_image, gradient, hsla, image_with_opacity, parse_color, pixels_f32, shared,
    unsupported,
};
use gpui::{Bounds, Pixels, Window, point, px, size};
use serde_json::Value;
use std::collections::BTreeMap;

fn is_gradient(paint: &Value) -> bool {
    matches!(
        paint.get("kind").and_then(Value::as_str),
        Some("linearGradient" | "radialGradient" | "conicGradient")
    )
}

fn area_size(area: Bounds<Pixels>) -> (f32, f32) {
    (pixels_f32(area.size.width), pixels_f32(area.size.height))
}

/// The tile's size before `round` adjusts it. An axis left out keeps the image's
/// proportions; a paint without a size of its own fills the positioning area.
fn tile_size(
    layer: &Value,
    area: (f32, f32),
    intrinsic: Option<(f32, f32)>,
    env: &RenderEnv,
) -> (f32, f32) {
    let natural = intrinsic.unwrap_or(area);
    let Some(value) = layer.get("size") else {
        return natural;
    };
    match value.get("kind").and_then(Value::as_str) {
        Some("explicit") => {
            let width = value
                .get("width")
                .map(|width| fill_length_px(Some(width), area.0, env));
            let height = value
                .get("height")
                .map(|height| fill_length_px(Some(height), area.1, env));
            let ratio = intrinsic
                .filter(|size| size.0 > 0.0 && size.1 > 0.0)
                .map(|size| size.0 / size.1);
            match (width, height, ratio) {
                (Some(width), Some(height), _) => (width, height),
                (Some(width), None, Some(ratio)) => (width, width / ratio),
                (None, Some(height), Some(ratio)) => (height * ratio, height),
                (Some(width), None, None) => (width, area.1),
                (None, Some(height), None) => (area.0, height),
                (None, None, _) => natural,
            }
        }
        Some(fit @ ("cover" | "contain")) => {
            let Some((width, height)) = intrinsic.filter(|size| size.0 > 0.0 && size.1 > 0.0)
            else {
                return area;
            };
            let (x, y) = (area.0 / width, area.1 / height);
            let scale = if fit == "cover" { x.max(y) } else { x.min(y) };
            (width * scale, height * scale)
        }
        _ => natural,
    }
}

fn repeat_mode<'a>(layer: &'a Value, axis: &str) -> &'a str {
    layer
        .get("repeat")
        .and_then(|repeat| repeat.get(axis))
        .and_then(Value::as_str)
        .unwrap_or("repeat")
}

/// `round` stretches the tile until a whole number fits the positioning area.
fn round_tile(tile: f32, area: f32) -> f32 {
    if tile <= 0.0 || area <= 0.0 {
        return tile;
    }
    area / (area / tile).round().max(1.0)
}

/// Tile origins on one axis that touch the visible range.
fn tile_origins(
    mode: &str,
    tile: f32,
    (area_start, area_size): (f32, f32),
    position: f32,
    (visible_start, visible_end): (f32, f32),
) -> Vec<f32> {
    let mut origin = area_start + position;
    let mut step = tile;
    match mode {
        "noRepeat" => step = 0.0,
        "space" => {
            let count = (area_size / tile + 1e-3).floor();
            if count >= 2.0 {
                step = tile + (area_size - count * tile) / (count - 1.0);
                origin = area_start;
            } else {
                step = 0.0;
            }
        }
        // `round` sizes the tile beforehand and then repeats like `repeat`.
        _ => {}
    }
    if step <= 0.0 {
        return if origin < visible_end && origin + tile > visible_start {
            vec![origin]
        } else {
            Vec::new()
        };
    }
    let first = ((visible_start - origin - tile) / step).floor() + 1.0;
    let mut out = Vec::new();
    let mut index = first;
    loop {
        let start = origin + index * step;
        if start >= visible_end {
            return out;
        }
        if start + tile > visible_start {
            out.push(start);
        }
        index += 1.0;
    }
}

/// Where one layer's tiles go: the clip area, the tile size and the tile origins that touch
/// the visible part of the clip area.
pub(crate) struct Tiles {
    pub(crate) clip: Bounds<Pixels>,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) xs: Vec<f32>,
    pub(crate) ys: Vec<f32>,
}

/// The tile geometry of one layer. `boxes` are the origin and clip boxes a layer without
/// its own uses; `intrinsic` is the paint's natural size. A clip of `noClip` reaches as far
/// as `visible`.
pub(crate) fn tiles(
    layer: &Value,
    bounds: Bounds<Pixels>,
    values: &BTreeMap<String, RValue>,
    env: &RenderEnv,
    (origin_box, clip_box): (&str, &str),
    intrinsic: Option<(f32, f32)>,
    visible: Bounds<Pixels>,
) -> Option<Tiles> {
    let origin_area = fill_area(bounds, values, layer.get("origin"), origin_box);
    let clip_area = if layer.get("clip").and_then(Value::as_str) == Some("noClip") {
        visible
    } else {
        fill_area(bounds, values, layer.get("clip"), clip_box)
    };
    let area = area_size(origin_area);
    let (mut width, mut height) = tile_size(layer, area, intrinsic, env);
    let (repeat_x, repeat_y) = (repeat_mode(layer, "x"), repeat_mode(layer, "y"));
    // Rounding one axis keeps the proportions of an axis that has no size of its own.
    let automatic = |axis: &str| {
        intrinsic.is_some()
            && layer
                .get("size")
                .is_none_or(|size| size.get(axis).is_none())
    };
    if repeat_x == "round" {
        let rounded = round_tile(width, area.0);
        if repeat_y != "round" && automatic("height") && width > 0.0 {
            height *= rounded / width;
        }
        width = rounded;
    }
    if repeat_y == "round" {
        let rounded = round_tile(height, area.1);
        if repeat_x != "round" && automatic("width") && height > 0.0 {
            width *= rounded / height;
        }
        height = rounded;
    }
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let position = |axis: &str, free: f32, size: f32| {
        fill_axis_position(
            layer
                .get("position")
                .and_then(|position| position.get(axis)),
            free,
            size,
            env,
        )
    };
    let visible = clip_area.intersect(&visible);
    let range = |start: Pixels, size: Pixels| (pixels_f32(start), pixels_f32(start + size));
    let xs = tile_origins(
        repeat_x,
        width,
        (pixels_f32(origin_area.origin.x), area.0),
        position("x", area.0 - width, area.0),
        range(visible.origin.x, visible.size.width),
    );
    let ys = tile_origins(
        repeat_y,
        height,
        (pixels_f32(origin_area.origin.y), area.1),
        position("y", area.1 - height, area.1),
        range(visible.origin.y, visible.size.height),
    );
    (!xs.is_empty() && !ys.is_empty()).then_some(Tiles {
        clip: clip_area,
        width,
        height,
        xs,
        ys,
    })
}

pub(crate) fn paint(
    opacity: f32,
    bounds: Bounds<Pixels>,
    value: &Value,
    values: &BTreeMap<String, RValue>,
    env: &RenderEnv,
    window: &mut Window,
) {
    for layer in value
        .get("layers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(paint) = layer.get("paint") else {
            continue;
        };
        if unsupported_reason(layer, env).is_some() {
            continue;
        }
        let image = (paint.get("kind").and_then(Value::as_str) == Some("image"))
            .then(|| fill_paint_image(paint, env))
            .flatten();
        let intrinsic = image.as_ref().map(|image| {
            let size = image.size(0);
            (size.width.0 as f32, size.height.0 as f32)
        });
        let Some(Tiles {
            clip: clip_area,
            width,
            height,
            xs,
            ys,
        }) = tiles(
            layer,
            bounds,
            values,
            env,
            ("paddingBox", "borderBox"),
            intrinsic,
            crate::transform::local_mask(window),
        )
        else {
            continue;
        };
        // Rasterize each layer once, even for repeated tiles and rounded masks.
        // The filter runs before the opacity, so its cache keys on the stable source image.
        let sprite = if is_gradient(paint) {
            gradient::image(paint, width, height, opacity, env, window)
                .map(crate::color_filter::image)
        } else {
            image
                .map(crate::color_filter::image)
                .and_then(|image| image_with_opacity(image, opacity))
        };
        let color = paint
            .get("color")
            .and_then(Value::as_str)
            .and_then(parse_color)
            .map(|color| hsla(color).opacity(opacity));
        crate::transform::with_mask(window, clip_area, &mut |window| {
            shared::with_clip(
                window,
                bounds,
                shared::elliptical_radii(values, bounds),
                |window| {
                    for &y in &ys {
                        for &x in &xs {
                            let tile = Bounds {
                                origin: point(px(x), px(y)),
                                size: size(px(width), px(height)),
                            };
                            if let Some(image) = &sprite {
                                crate::transform::image(
                                    window,
                                    tile,
                                    tile,
                                    gpui::Corners::default(),
                                    image.clone(),
                                );
                            } else if let Some(color) = color {
                                crate::transform::fill_rect(
                                    window,
                                    tile,
                                    gpui::Corners::default(),
                                    color,
                                );
                            }
                        }
                    }
                },
            );
        });
    }
}

fn unsupported_reason(layer: &Value, env: &RenderEnv) -> Option<&'static str> {
    let Some(paint) = layer.get("paint") else {
        return Some("fill layer is missing paint");
    };
    match paint.get("kind").and_then(Value::as_str) {
        Some("solid") => paint
            .get("color")
            .and_then(Value::as_str)
            .and_then(parse_color)
            .is_none()
            .then_some("solid fill has an invalid color"),
        Some("linearGradient" | "radialGradient" | "conicGradient") => {
            gradient::unsupported_reason(paint, env)
        }
        Some("image") => None,
        _ => Some("unknown fill paint kind"),
    }
}

pub(crate) fn validate(value: &Value, env: &RenderEnv) -> Option<RenderIssue> {
    value
        .get("layers")
        .and_then(Value::as_array)?
        .iter()
        .find_map(|layer| unsupported_reason(layer, env))
        .map(|reason| unsupported("fillLayers", reason))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn repeated_tiles_cover_the_visible_range_from_its_edge() {
        // The first tile starts before the clip edge, not after it.
        assert_eq!(
            tile_origins("repeat", 20.0, (5.0, 60.0), 0.0, (0.0, 50.0)),
            [-15.0, 5.0, 25.0, 45.0]
        );
        assert_eq!(
            tile_origins("noRepeat", 20.0, (5.0, 60.0), 40.0, (0.0, 50.0)),
            [45.0]
        );
        assert!(tile_origins("noRepeat", 20.0, (5.0, 60.0), 40.0, (0.0, 30.0)).is_empty());
    }

    #[test]
    fn space_spreads_whole_tiles_and_round_resizes_them() {
        assert_eq!(
            tile_origins("space", 30.0, (0.0, 100.0), 7.0, (0.0, 100.0)),
            [0.0, 35.0, 70.0]
        );
        // One tile keeps its position.
        assert_eq!(
            tile_origins("space", 60.0, (0.0, 100.0), 7.0, (0.0, 100.0)),
            [7.0]
        );
        assert_eq!(round_tile(30.0, 100.0), 100.0 / 3.0);
        assert_eq!(round_tile(40.0, 100.0), 100.0 / 3.0);
        assert_eq!(round_tile(300.0, 100.0), 100.0);
    }

    #[test]
    fn a_missing_axis_keeps_the_image_proportions() {
        let env = RenderEnv::default();
        let layer = json!({"size":{"kind":"explicit","width":{"value":20,"unit":"px"}}});
        assert_eq!(
            tile_size(&layer, (200.0, 80.0), Some((100.0, 50.0)), &env),
            (20.0, 10.0)
        );
        assert_eq!(tile_size(&layer, (200.0, 80.0), None, &env), (20.0, 80.0));
    }

    #[test]
    fn every_modeled_fill_is_drawable() {
        let env = RenderEnv::default();
        let stops = json!([
            {"color":"#0000ff","start":{"value":0,"unit":"px"}},
            {"color":"#0000ff00","start":{"value":20,"unit":"px"}}
        ]);
        for layer in [
            json!({"paint":{"kind":"solid","color":"#ff0000"},"repeat":{"x":"space","y":"round"}}),
            json!({"paint":{"kind":"linearGradient","angle":90,"stops":stops}}),
            json!({"paint":{"kind":"radialGradient","shape":"circle","extent":"closestSide",
                "center":{"x":{"alignment":0.0,"offset":{"value":4,"unit":"px"}},
                    "y":{"alignment":0.5}},"stops":stops}}),
        ] {
            assert!(validate(&json!({"layers":[layer]}), &env).is_none());
        }
        let unknown = json!({"layers":[{"paint":{"kind":"linearGradient","angle":90,
            "stops":stops,"interpolation":{"space":"future"}}}]});
        assert!(validate(&unknown, &env).is_some_and(|issue| issue.unrenderable));
    }
}
