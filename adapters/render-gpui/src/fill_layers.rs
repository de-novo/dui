//! Layered box fills: tile size, position, repeat, origin and clip of each layer
//! (CSS Backgrounds 3 §3, <https://www.w3.org/TR/css-backgrounds-3/#backgrounds>).
use crate::vector_image::Natural;
use crate::{
    RValue, RenderEnv, RenderIssue, fill_area, fill_axis_position, fill_length_px, gradient, hsla,
    image_with_opacity, parse_color, pixels_f32, ripple, shared, unsupported,
};
use gpui::{Bounds, Pixels, RenderImage, Window, point, px, size};
use serde_json::Value;
use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

/// Scales the lengths inside a value that the painter reads as data. The box around it is
/// already at the painted scale; percentages follow the box. Without this a card at another
/// zoom, or a box under `scale()`, would keep its tiles and gradient stops at scale 1.
pub(crate) fn scale_value(name: &str, value: &mut RValue, scale: f32, env: &RenderEnv) {
    match (name, value) {
        ("fillLayers" | "maskLayers" | "foregroundLayers", RValue::FillLayers(layers)) => {
            scale_lengths(layers, scale, env);
        }
        // Widths, outsets and slices are scaled where they are resolved; a gradient source
        // resolves its own lengths.
        ("borderImage", RValue::NineSlice(image)) => {
            if let Some(source) = image.get_mut("source") {
                scale_lengths(source, scale, env);
            }
        }
        _ => {}
    }
}

/// The member of an image paint that holds how many painted px one image px takes.
const PIXEL_SIZE: &str = "pixelSize";

fn scale_lengths(value: &mut Value, scale: f32, env: &RenderEnv) {
    match value {
        Value::Object(fields) => {
            if fields.get("value").is_some_and(Value::is_number)
                && let Some(unit) = fields.get("unit").and_then(Value::as_str)
            {
                if unit != "percent" {
                    let length = fill_length_px(Some(value), 0.0, env) * scale;
                    *value = serde_json::json!({"value": length, "unit": "px"});
                }
                return;
            }
            if fields.get("kind").and_then(Value::as_str) == Some("image") {
                fields.insert(PIXEL_SIZE.into(), scale.into());
            }
            for field in fields.values_mut() {
                scale_lengths(field, scale, env);
            }
        }
        Value::Array(items) => {
            for item in items {
                scale_lengths(item, scale, env);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// The natural size of an image paint at the painted scale. An image px is a CSS px.
pub(crate) fn natural_size(paint: &Value, (width, height): (f32, f32)) -> (f32, f32) {
    let scale = paint.get(PIXEL_SIZE).and_then(Value::as_f64).unwrap_or(1.0) as f32;
    (width * scale, height * scale)
}

type Translucent = BTreeMap<(usize, u32), (Arc<RenderImage>, Arc<RenderImage>)>;

thread_local! {
    /// Images with an opacity, by source image and opacity. Each entry keeps its source, so
    /// its address stays its own.
    static TRANSLUCENT: RefCell<Translucent> = const { RefCell::new(BTreeMap::new()) };
}
const TRANSLUCENT_IMAGES: usize = 64;

/// An image with an opacity: the same image each time, so caches further on find it again.
fn translucent(
    image: Arc<RenderImage>,
    opacity: f32,
    window: &mut Window,
) -> Option<Arc<RenderImage>> {
    if opacity >= 1.0 {
        return Some(image);
    }
    let key = (Arc::as_ptr(&image) as usize, opacity.to_bits());
    if let Some(made) =
        TRANSLUCENT.with(|cache| cache.borrow().get(&key).map(|(_, made)| made.clone()))
    {
        return Some(made);
    }
    let made = image_with_opacity(image.clone(), opacity)?;
    let dropped = TRANSLUCENT.with(|cache| {
        let mut cache = cache.borrow_mut();
        let dropped = if cache.len() >= TRANSLUCENT_IMAGES {
            std::mem::take(&mut *cache)
        } else {
            BTreeMap::new()
        };
        cache.insert(key, (image, made.clone()));
        dropped
    });
    if !dropped.is_empty() {
        for (_, made) in dropped.into_values() {
            crate::raster::discard(made);
        }
        crate::raster::release_later(window);
    }
    Some(made)
}

/// The image of a gradient or picture paint at one tile size, filtered and with its
/// opacity. `area` is where it is drawn, for the raster's resolution under a transform.
/// The filter runs before the opacity, so its cache keys on the stable source image.
pub(crate) fn sprite(
    layer: &Value,
    (area, (width, height)): (Bounds<Pixels>, (f32, f32)),
    opacity: f32,
    (values, env): (&BTreeMap<String, RValue>, &RenderEnv),
    window: &mut Window,
) -> Option<Arc<RenderImage>> {
    let paint = layer.get("paint")?;
    if is_computed(paint) {
        return gradient::image(paint, width, height, opacity, env, window)
            .map(crate::color_filter::image);
    }
    if paint.get("kind").and_then(Value::as_str) != Some("image") {
        return None;
    }
    let scale = window.scale_factor() * crate::transform::raster_stretch(area);
    let image = crate::raster::tile_image(paint, (width, height), scale, env, window)?;
    let covered = crate::raster::svg_size((width, height), scale);
    let image = crate::nearest::sampled(values, image, covered, window);
    let image = crate::layer_picture::filtered(layer, image, window)?;
    translucent(crate::color_filter::image(image), opacity, window)
}

pub(crate) fn is_gradient(paint: &Value) -> bool {
    gradient::is_gradient(paint.get("kind").and_then(Value::as_str))
}

/// A paint with a color to compute at each point.
pub(crate) fn is_computed(paint: &Value) -> bool {
    is_gradient(paint) || ripple::is_ripple(paint)
}

fn area_size(area: Bounds<Pixels>) -> (f32, f32) {
    (pixels_f32(area.size.width), pixels_f32(area.size.height))
}

/// The tile's size before `round` adjusts it. An axis left out keeps the image's
/// proportions; a paint without a size of its own fills the positioning area.
fn tile_size(
    layer: &Value,
    area: (f32, f32),
    intrinsic: Option<Natural>,
    env: &RenderEnv,
) -> (f32, f32) {
    let natural = intrinsic.map_or(area, |natural| natural.default_size(area));
    let proportions = intrinsic
        .map(|natural| natural.size)
        .filter(|size| size.0 > 0.0 && size.1 > 0.0);
    let Some(value) = layer.get("size") else {
        return natural;
    };
    match value.get("kind").and_then(Value::as_str) {
        Some("explicit") => {
            let width = value
                .get("width")
                .map(|width| fill_length_px(Some(width), area.0, env).max(0.0));
            let height = value
                .get("height")
                .map(|height| fill_length_px(Some(height), area.1, env).max(0.0));
            let ratio = proportions.map(|size| size.0 / size.1);
            match (width, height, ratio) {
                (Some(width), Some(height), _) => (width, height),
                (Some(width), None, Some(ratio)) => (width, width / ratio),
                (None, Some(height), Some(ratio)) => (height * ratio, height),
                (Some(width), None, None) => (width, area.1),
                (None, Some(height), None) => (area.0, height),
                (None, None, _) => natural,
            }
        }
        Some(fit @ ("cover" | "contain" | "scaleDown")) => {
            let Some((width, height)) = proportions else {
                return area;
            };
            let (x, y) = (area.0 / width, area.1 / height);
            let scale = match fit {
                "cover" => x.max(y),
                // One time the intrinsic size at most.
                "scaleDown" => x.min(y).min(natural.0 / width),
                _ => x.min(y),
            };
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
    intrinsic: Option<Natural>,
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
        let is_image = paint.get("kind").and_then(Value::as_str) == Some("image");
        let intrinsic = is_image
            .then(|| crate::layer_picture::natural(layer, env))
            .flatten();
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
        // GPUI draws sprites on whole device pixels, which moves and resizes tiles that do
        // not fit them.
        let uneven = is_computed(paint)
            && xs.len() * ys.len() > 1
            && crate::raster::fractional((width, height), window.scale_factor());
        if (uneven || crate::image_part::of(paint).is_some())
            && !crate::transform::active()
            && paint_exact(opacity, bounds, clip_area, layer, values, env, window).is_some()
        {
            continue;
        }
        // Rasterize each layer once, even for repeated tiles and rounded masks.
        let sprite = sprite(
            layer,
            (clip_area, (width, height)),
            opacity,
            (values, env),
            window,
        );
        let color = paint
            .get("color")
            .and_then(Value::as_str)
            .and_then(parse_color)
            .map(|color| hsla(color).opacity(opacity));
        // The corners of an inner box are the inner corners of the border.
        let kind = layer
            .get("clip")
            .and_then(Value::as_str)
            .unwrap_or("borderBox");
        let (_, radii) = shared::background_area(values, bounds, kind);
        let tile = |x, y| Bounds {
            origin: point(px(x), px(y)),
            size: size(px(width), px(height)),
        };
        if let (Some(image), [x], [y]) = (&sprite, xs.as_slice(), ys.as_slice()) {
            shared::rounded_image(window, (clip_area, radii), tile(*x, *y), image);
            continue;
        }
        shared::with_clip(window, clip_area, radii, |window| {
            for &y in &ys {
                for &x in &xs {
                    let tile = tile(x, y);
                    if let Some(image) = &sprite {
                        crate::transform::tile(window, tile, image.clone());
                    } else if let Some(color) = color {
                        crate::transform::fill_rect(window, tile, gpui::Corners::default(), color);
                    }
                }
            }
        });
    }
}

/// Paints one layer pixel by pixel. `None` when it is too large.
fn paint_exact(
    opacity: f32,
    bounds: Bounds<Pixels>,
    area: Bounds<Pixels>,
    layer: &Value,
    values: &BTreeMap<String, RValue>,
    env: &RenderEnv,
    window: &mut Window,
) -> Option<()> {
    let device = window.scale_factor();
    let radii = shared::elliptical_radii(values, bounds);
    let shown = area.intersect(&bounds);
    let key = format!(
        "tiles:{bounds:?}{shown:?}@{device}*{opacity}/{}x{}/{}:{:?}|{radii:?}|{layer}",
        env.width,
        env.height,
        env.root_font_size,
        ["paddingBox", "contentBox"].map(|kind| fill_area(bounds, values, None, kind)),
    );
    // The key holds the absolute bounds, so the raster is not moved.
    crate::raster::paint_cached(key, gpui::Point::default(), window, || {
        let mut raster = crate::raster::Raster::new(shown, device)?;
        crate::raster::layer(
            &mut raster,
            layer,
            bounds,
            values,
            env,
            ("paddingBox", "borderBox"),
            radii,
            |pixel, source| {
                *pixel = source.map(|value| value * opacity);
            },
        )?;
        Some(raster)
    })
}

const DOT_PROPERTIES: [&str; 4] = ["dotRadius", "dotColor", "tileWidth", "tileHeight"];

/// The older dot pattern of a box as a fill layer: a circle in the middle of each tile. A
/// value left out has the size and color `render-web` gives it. `None` without a pattern,
/// or when a box also has fill layers, which replace it.
pub(crate) fn dot_pattern(values: &BTreeMap<String, RValue>) -> Option<Value> {
    if values.contains_key("fillLayers") || !crate::dot_pattern::has_dots(values) {
        return None;
    }
    let length = |name: &str, default: f32| {
        let (value, unit) = match values.get(name).map(crate::as_length) {
            Some(Some(crate::LengthValue::Px(px))) => (px, "px"),
            Some(Some(crate::LengthValue::Fraction(part))) => (part * 100.0, "percent"),
            Some(None) => return None,
            None => (default, "px"),
        };
        Some(serde_json::json!({"value": value, "unit": unit}))
    };
    let color = match values.get("dotColor") {
        Some(RValue::Color(color)) => *color,
        Some(RValue::Keyword(keyword)) if keyword.eq_ignore_ascii_case("currentcolor") => {
            match values.get("color") {
                Some(RValue::Color(color)) => *color,
                Some(_) | None => 0x000000ff,
            }
        }
        Some(_) => return None,
        None => 0x000000ff,
    };
    let radius = length("dotRadius", 1.0)?;
    let zero = serde_json::json!({"value": 0, "unit": "px"});
    let ink = format!("#{color:08x}");
    Some(serde_json::json!({"layers": [{
        "paint": {
            "kind": "radialGradient",
            "shape": "circle",
            "extent": "farthestCorner",
            "center": {"x": {"alignment": 0.5}, "y": {"alignment": 0.5}},
            "stops": [
                {"color": ink, "start": zero},
                {"color": ink, "start": radius},
                {"color": "#00000000", "start": radius},
            ],
        },
        "size": {
            "kind": "explicit",
            "width": length("tileWidth", 8.0)?,
            "height": length("tileHeight", 8.0)?,
        },
    }]}))
}

/// Whether the painter draws the dot pattern of a box. `None` for other properties.
pub(crate) fn support(
    values: &BTreeMap<String, RValue>,
    property: &str,
) -> Option<Result<(), &'static str>> {
    DOT_PROPERTIES.contains(&property).then(|| {
        let painted = values.contains_key("fillLayers") || dot_pattern(values).is_some();
        if painted || !crate::dot_pattern::has_dots(values) {
            Ok(())
        } else {
            Err("the dot pattern has a size or a color the painter cannot read")
        }
    })
}

fn unsupported_reason(layer: &Value, env: &RenderEnv) -> Option<&'static str> {
    let Some(paint) = layer.get("paint") else {
        return Some("fill layer is missing paint");
    };
    paint_reason(paint, env).or_else(|| crate::layer_picture::unsupported(layer))
}

/// Why the painter cannot draw a fill paint; `None` when it can.
pub(crate) fn paint_reason(paint: &Value, env: &RenderEnv) -> Option<&'static str> {
    match paint.get("kind").and_then(Value::as_str) {
        Some("solid") => paint
            .get("color")
            .and_then(Value::as_str)
            .and_then(parse_color)
            .is_none()
            .then_some("solid fill has an invalid color"),
        kind if gradient::is_gradient(kind) => gradient::unsupported_reason(paint, env),
        Some("ripple") => ripple::unsupported_reason(paint, env),
        Some("image") => crate::paint_images::missing_offline(paint, env),
        _ => Some("unknown fill paint kind"),
    }
}

pub(crate) fn validate(value: &Value, env: &RenderEnv) -> Option<RenderIssue> {
    unsupported_layer(value, env).map(|reason| unsupported("fillLayers", reason))
}

/// Why a layer of a fill layer list is not painted, for the first such layer.
pub(crate) fn unsupported_layer(value: &Value, env: &RenderEnv) -> Option<&'static str> {
    value
        .get("layers")
        .and_then(Value::as_array)?
        .iter()
        .find_map(|layer| unsupported_reason(layer, env))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pixels(width: f32, height: f32) -> Natural {
        Natural {
            size: (width, height),
            sized: true,
        }
    }

    #[test]
    fn dot_values_make_a_layer_with_a_circle_in_each_tile() {
        // The reference page writes `radial-gradient(circle, C R, transparent R) 0 0 / W H`
        // with 1px, black and 8px for the values left out.
        let px = |value: f32| RValue::Length(crate::LengthValue::Px(value));
        assert!(dot_pattern(&BTreeMap::new()).is_none());
        let mut values = BTreeMap::from([
            (
                "dotColor".to_owned(),
                RValue::Keyword("currentcolor".into()),
            ),
            ("color".to_owned(), RValue::Color(0x112233ff)),
            ("tileWidth".to_owned(), px(12.0)),
        ]);
        let pattern = dot_pattern(&values).expect("dots");
        let layer = &pattern["layers"][0];
        let env = RenderEnv::default();
        assert_eq!(tile_size(layer, (80.0, 50.0), None, &env), (12.0, 8.0));
        let color = gradient::sampler(&layer["paint"], 12.0, 8.0, &env).expect("gradient");
        assert_eq!(
            color(6.5, 4.5),
            [17.0 / 255.0, 34.0 / 255.0, 51.0 / 255.0, 1.0]
        );
        assert_eq!(color(7.5, 4.5)[3], 0.0);
        assert_eq!(support(&values, "tileWidth"), Some(Ok(())));
        // A `background-size` without an image paints nothing.
        let tile = BTreeMap::from([("tileWidth".to_owned(), px(4.0))]);
        assert!(dot_pattern(&tile).is_none());
        assert_eq!(support(&tile, "tileWidth"), Some(Ok(())));
        assert_eq!(crate::dot_pattern::dot_pattern_spec(&tile), Ok(None));
        // Fill layers replace the pattern.
        values.insert(
            "fillLayers".into(),
            RValue::FillLayers(json!({"layers": []})),
        );
        assert!(dot_pattern(&values).is_none());
    }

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
    fn a_scaled_box_scales_its_layers() {
        // Chrome, a 100px box with `background: linear-gradient(#0f0, #0f0) 0 0 / 20px 20px
        // no-repeat` under `scale(2)`: the tile is 40px. A `90deg, #0f0 20px, #00f 20px`
        // gradient turns blue 40px from the left edge, a 30px image is 60px wide.
        let env = RenderEnv::default();
        let paint = json!({"kind":"linearGradient","angle":90,"stops":[
            {"color":"#00ff00","start":{"value":20,"unit":"px"}},
            {"color":"#0000ff","start":{"value":20,"unit":"px"}}]});
        let mut value = RValue::FillLayers(json!({"layers":[
            {"paint":paint,
             "size":{"kind":"explicit","width":{"value":20,"unit":"px"},"height":{"value":50,"unit":"percent"}},
             "position":{"x":{"alignment":0.0,"offset":{"value":1,"unit":"rem"}},"y":{"alignment":0.5}}},
            {"paint":{"kind":"image","reference":{"path":"a.png"}}}]}));
        scale_value("fillLayers", &mut value, 2.0, &env);
        let RValue::FillLayers(value) = &value else {
            unreachable!()
        };
        let layer = &value["layers"][0];
        assert_eq!(tile_size(layer, (200.0, 200.0), None, &env), (40.0, 100.0));
        assert_eq!(
            fill_axis_position(layer["position"].get("x"), 160.0, 200.0, &env),
            32.0
        );
        let color = gradient::sampler(&layer["paint"], 200.0, 200.0, &env).expect("gradient");
        assert_eq!(color(39.0, 0.0)[1], 1.0);
        assert_eq!(color(41.0, 0.0)[2], 1.0);
        let image = &value["layers"][1]["paint"];
        assert_eq!(natural_size(image, (30.0, 30.0)), (60.0, 60.0));
        // `cover` and `contain` follow the box and do not scale twice.
        let fit = json!({"paint":image,"size":{"kind":"contain"}});
        assert_eq!(
            tile_size(&fit, (200.0, 200.0), Some(pixels(60.0, 60.0)), &env),
            (200.0, 200.0)
        );
        // The source of a border image scales; its widths are scaled where they are read.
        let mut border = RValue::NineSlice(json!({"source":paint,
            "width":{"top":{"value":4,"unit":"px"}}}));
        scale_value("borderImage", &mut border, 2.0, &env);
        let RValue::NineSlice(border) = &border else {
            unreachable!()
        };
        assert_eq!(border["source"]["stops"][0]["start"]["value"], 40.0);
        assert_eq!(border["width"]["top"]["value"], 4);
    }

    #[test]
    fn a_missing_axis_keeps_the_image_proportions() {
        let env = RenderEnv::default();
        let layer = json!({"size":{"kind":"explicit","width":{"value":20,"unit":"px"}}});
        assert_eq!(
            tile_size(&layer, (200.0, 80.0), Some(pixels(100.0, 50.0)), &env),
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
