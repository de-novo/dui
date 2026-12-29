//! Border images (CSS Backgrounds 3 §6), drawn from the model's nine-slice value.
//!
//! The border image area is the border box grown by `outset`. `slice` cuts the source
//! image into four corners, four edges and a middle; `width` sizes the regions they are
//! drawn into. Corners are scaled to their regions. Edges keep the scale that fits their
//! thickness and are then stretched, tiled from the centre (`repeat`), resized to a whole
//! number of tiles (`round`) or tiled whole with the remaining space shared between them
//! (`space`). The middle uses the scale of the top and left edges and is drawn only with
//! `fill`. An image without its own size, such as a gradient, takes the size of the
//! border image area. The image is not clipped by the border radius. While a border
//! image is drawn it replaces the border styles; an image that cannot be loaded leaves
//! them in place and is reported.
//!
//! Every slice is an image of its own, resampled from its exact part of the source at the
//! size of its tile. GPUI samples a whole image smoothly, which would blend the edge of a
//! slice with its neighbour in the source (§6.2 cuts the image into separate pieces).
//!
//! Only the tiles inside the visible area are drawn, so no tile is dropped however small
//! it is. At a card zoom every length is scaled with the box: absolute widths and
//! outsets, `auto` widths and the image's own pixels. Font-relative and container units
//! (`em`, `ch`, `ex`, `cap`, `ic`, `lh`, `rlh`, `cq*`) need the element's font or
//! container, which the painter does not have; such a border image is reported and the
//! border styles are drawn instead.

use super::style_values::{Rect, Values};

pub(super) mod cpu;
use crate::fill_layers::is_gradient;
use crate::{RValue, RenderEnv, fill_paint_image, gradient, pixels_f32};
use gpui::{Bounds, Corners, RenderImage, Window, point, px, size};
use serde_json::Value;
use std::{cell::RefCell, collections::HashMap, sync::Arc};

/// A rectangle as `[x, y, width, height]` in CSS pixels.
type Area = [f32; 4];

/// Edges in `[top, right, bottom, left]` order.
type Sides = [f32; 4];

/// The start and length of every tile along both axes: columns and rows.
type Tiles<'a> = (&'a [(f32, f32)], &'a [(f32, f32)]);

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// Why a border image is not drawn.
pub(super) const RELATIVE_UNIT: &str = "border-image width or outset uses a font-relative or container unit the painter cannot resolve";
pub(super) const UNDECODABLE: &str = "border image bytes are missing or cannot be decoded";
pub(super) const UNSUPPORTED_SOURCE: &str =
    "border image source is not an image or a drawable gradient";

fn value(values: &Values) -> Option<&Value> {
    match values.get("borderImage") {
        Some(RValue::NineSlice(value)) => Some(value),
        Some(
            RValue::Length(_)
            | RValue::Calculation(_)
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

/// Whether the border image is one this painter draws, without loading its image.
pub(super) fn paints(values: &Values) -> bool {
    support(values, None).is_ok()
}

/// Whether the border image is one this painter draws, and why not. `none` draws nothing,
/// so it is drawn as well. With an environment an image source must also decode.
pub(crate) fn support(values: &Values, env: Option<&RenderEnv>) -> Result<(), &'static str> {
    let value = match values.get("borderImage") {
        Some(RValue::Keyword(keyword)) if keyword == "none" => return Ok(()),
        None => return Ok(()),
        Some(_) => value(values).ok_or(UNSUPPORTED_SOURCE)?,
    };
    let source = value.get("source").ok_or(UNSUPPORTED_SOURCE)?;
    if source.get("kind").and_then(Value::as_str) == Some("image") {
        if env.is_some_and(|env| fill_paint_image(source, env).is_none()) {
            return Err(UNDECODABLE);
        }
    } else if !is_gradient(source)
        || gradient::unsupported_reason(source, env.unwrap_or(&RenderEnv::default())).is_some()
    {
        return Err(UNSUPPORTED_SOURCE);
    }
    let lengths_resolve = ["width", "outset"].iter().all(|key| {
        SIDES.iter().all(
            |side| match value.get(*key).and_then(|edges| edges.get(*side)) {
                Some(length @ Value::Object(_)) => crate::length_sum::measured(length, |term| {
                    absolute_length(term, 0.0, &RenderEnv::default())
                })
                .is_some(),
                Some(_) | None => true,
            },
        )
    });
    if !lengths_resolve {
        return Err(RELATIVE_UNIT);
    }
    Ok(())
}

/// A length object in CSS pixels, if its unit needs nothing but the viewport and the root
/// font. A percentage takes `percent_base`.
fn absolute_length(length: &Value, percent_base: f32, env: &RenderEnv) -> Option<f32> {
    let number = length.get("value").and_then(Value::as_f64)? as f32;
    let unit = length.get("unit").and_then(Value::as_str).unwrap_or("px");
    let px = match unit {
        "px" | "dp" | "sp" => number,
        "percent" => number * percent_base / 100.0,
        "rem" => number * env.root_font_size,
        "vw" | "svw" | "lvw" | "dvw" => number * env.width / 100.0,
        "vh" | "svh" | "lvh" | "dvh" => number * env.height / 100.0,
        "vmin" => number * env.width.min(env.height) / 100.0,
        "vmax" => number * env.width.max(env.height) / 100.0,
        "pt" => number * 4.0 / 3.0,
        "pc" => number * 16.0,
        "in" => number * 96.0,
        "cm" => number * 96.0 / 2.54,
        "mm" => number * 96.0 / 25.4,
        "q" | "Q" => number * 96.0 / 101.6,
        _ => return None,
    };
    Some(px)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tiling {
    Stretch,
    Repeat,
    /// Whole tiles from the start of the region, the last one cut.
    RepeatStart,
    /// Whole tiles up to the end of the region, the first one cut.
    RepeatEnd,
    Round,
    Space,
}

pub(super) fn repeat(value: &Value, axis: &str) -> Tiling {
    match value
        .get("repeat")
        .and_then(|repeat| repeat.get(axis))
        .and_then(Value::as_str)
    {
        Some("repeat") => Tiling::Repeat,
        Some("repeatStart") => Tiling::RepeatStart,
        Some("repeatEnd") => Tiling::RepeatEnd,
        Some("round") => Tiling::Round,
        Some("space") => Tiling::Space,
        _ => Tiling::Stretch,
    }
}

/// The bases one edge amount resolves against.
#[derive(Clone, Copy)]
struct Bases {
    /// What a number multiplies.
    number: f32,
    /// What a percentage refers to, already at the painted scale.
    percent: f32,
    /// The `auto` value, already at the painted scale.
    auto: f32,
    /// The card zoom an absolute length is scaled by.
    scale: f32,
}

/// One edge amount at the painted scale, `None` for a unit the painter cannot resolve.
fn amount(amount: Option<&Value>, bases: Bases, env: &RenderEnv) -> Option<f32> {
    Some(match amount {
        Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0) as f32 * bases.number,
        Some(Value::String(keyword)) if keyword == "auto" => bases.auto,
        Some(length @ Value::Object(_)) => crate::length_sum::measured(length, |term| {
            let percent = term.get("unit").and_then(Value::as_str) == Some("percent");
            let px = absolute_length(term, bases.percent, env)?;
            Some(if percent { px } else { px * bases.scale })
        })?
        .max(0.0),
        Some(_) | None => 0.0,
    })
}

fn sides(
    value: &Value,
    key: &str,
    resolve: impl Fn(Option<&Value>, usize) -> Option<f32>,
) -> Option<Sides> {
    let edges = value.get(key);
    let mut out = [0.0; 4];
    for (side, slot) in out.iter_mut().enumerate() {
        *slot = resolve(edges.and_then(|edges| edges.get(SIDES[side])), side)?.max(0.0);
    }
    Some(out)
}

/// The axis length an edge's percentage refers to: height for top and bottom.
pub(super) fn across(side: usize, (width, height): (f32, f32)) -> f32 {
    if side.is_multiple_of(2) {
        height
    } else {
        width
    }
}

/// Scales every width by the same factor when opposite widths overlap (§6.4).
pub(super) fn fit_widths(widths: Sides, (width, height): (f32, f32)) -> Sides {
    let horizontal = widths[1] + widths[3];
    let vertical = widths[0] + widths[2];
    let mut factor: f32 = 1.0;
    if horizontal > 0.0 {
        factor = factor.min(width / horizontal);
    }
    if vertical > 0.0 {
        factor = factor.min(height / vertical);
    }
    widths.map(|width| width * factor.max(0.0))
}

/// The start and length of each tile along one axis of a region (§6.6 steps 2 and 3)
/// that meets the visible span `visible` (start, end).
fn tiles(mode: Tiling, start: f32, region: f32, tile: f32, visible: (f32, f32)) -> Vec<(f32, f32)> {
    if region <= 0.0 || tile <= 0.0 || !tile.is_finite() {
        return Vec::new();
    }
    let end = start + region;
    let (from, to) = (visible.0.max(start), visible.1.min(end));
    if from >= to {
        return Vec::new();
    }
    // The tiles `origin + index * step` that meet `from..to`, `count` tiles in all.
    let run = |origin: f32, step: f32, length: f32, count: f32| -> Vec<(f32, f32)> {
        let first = ((from - origin - length) / step).floor().max(0.0);
        let last = ((to - origin) / step).ceil().min(count);
        let (first, last) = (first as usize, last.max(0.0) as usize);
        (first..last)
            .map(|index| (origin + index as f32 * step, length))
            .filter(|&(x, length)| x < to && x + length > from)
            .collect()
    };
    // Whole tiles over the region, of which one starts at `first`.
    let whole = |first: f32| {
        let before = ((first - start) / tile).ceil().max(0.0);
        let origin = first - before * tile;
        let count = ((end - origin) / tile).ceil();
        run(origin, tile, tile, count)
    };
    match mode {
        Tiling::Stretch => vec![(start, region)],
        Tiling::Round => {
            let count = (region / tile).round().max(1.0);
            let length = region / count;
            run(start, length, length, count)
        }
        Tiling::Repeat => whole(start + (region - tile) / 2.0),
        Tiling::RepeatStart => whole(start),
        Tiling::RepeatEnd => whole(end - tile),
        Tiling::Space => {
            let count = (region / tile).floor();
            if count < 1.0 {
                return Vec::new();
            }
            let gap = (region - count * tile) / (count + 1.0);
            run(start + gap, tile + gap, tile, count)
        }
    }
}

/// The scale that fits a slice of length `slice` into a region of `width`, if any.
fn factor(width: f32, slice: f32) -> Option<f32> {
    (slice > 0.0 && width > 0.0).then_some(width / slice)
}

/// One region of the border image area: where it is drawn, which part of the image it
/// shows, and the tiles of that part along each axis.
#[derive(Debug, PartialEq)]
struct Piece {
    region: Area,
    source: Area,
    columns: Vec<(f32, f32)>,
    rows: Vec<(f32, f32)>,
}

struct Layout {
    area: Area,
    image: (f32, f32),
    slice: Sides,
    widths: Sides,
    fill: bool,
    repeat: (Tiling, Tiling),
    /// Painted pixels per image unit, for a middle with no edge to take its scale from.
    unit: f32,
    /// The part of the canvas that is visible.
    visible: Area,
}

/// The nine regions of a border image (§6.6). Empty regions are left out.
fn pieces(layout: &Layout) -> Vec<Piece> {
    let [x, y, width, height] = layout.area;
    let [top, right, bottom, left] = layout.widths;
    let (image_width, image_height) = layout.image;
    let slice = layout.slice;
    let [slice_top, slice_right, slice_bottom, slice_left] = slice;
    let middle_width = image_width - slice_left - slice_right;
    let middle_height = image_height - slice_top - slice_bottom;
    let inner_width = width - left - right;
    let inner_height = height - top - bottom;
    // Columns: the left corner, the middle, the right corner.
    let column_regions = [
        (x, left, 0.0, slice_left),
        (x + left, inner_width, slice_left, middle_width),
        (
            x + width - right,
            right,
            image_width - slice_right,
            slice_right,
        ),
    ];
    let row_regions = [
        (y, top, 0.0, slice_top),
        (y + top, inner_height, slice_top, middle_height),
        (
            y + height - bottom,
            bottom,
            image_height - slice_bottom,
            slice_bottom,
        ),
    ];
    // The middle column is drawn at the top edge's scale, else the bottom's, else 1.
    let column_scale = factor(top, slice_top)
        .or_else(|| factor(bottom, slice_bottom))
        .unwrap_or(layout.unit);
    let row_scale = factor(left, slice_left)
        .or_else(|| factor(right, slice_right))
        .unwrap_or(layout.unit);
    let [visible_x, visible_y, visible_width, visible_height] = layout.visible;
    let columns_visible = (visible_x, visible_x + visible_width);
    let rows_visible = (visible_y, visible_y + visible_height);
    let mut out = Vec::new();
    for (row, &(row_start, row_length, source_y, source_height)) in row_regions.iter().enumerate() {
        for (column, &(column_start, column_length, source_x, source_width)) in
            column_regions.iter().enumerate()
        {
            if row == 1 && column == 1 && !layout.fill {
                continue;
            }
            if row_length <= 0.0
                || column_length <= 0.0
                || source_width <= 0.0
                || source_height <= 0.0
            {
                continue;
            }
            // A corner fills its region; an edge or the middle keeps the scale of the
            // neighbouring edge thickness along its own axis.
            let columns = if column == 1 {
                let scale = match row {
                    0 => factor(top, source_height),
                    2 => factor(bottom, source_height),
                    _ => Some(column_scale),
                }
                .unwrap_or(column_scale);
                tiles(
                    layout.repeat.0,
                    column_start,
                    column_length,
                    source_width * scale,
                    columns_visible,
                )
            } else {
                vec![(column_start, column_length)]
            };
            let rows = if row == 1 {
                let scale = match column {
                    0 => factor(left, source_width),
                    2 => factor(right, source_width),
                    _ => Some(row_scale),
                }
                .unwrap_or(row_scale);
                tiles(
                    layout.repeat.1,
                    row_start,
                    row_length,
                    source_height * scale,
                    rows_visible,
                )
            } else {
                vec![(row_start, row_length)]
            };
            out.push(Piece {
                region: [column_start, row_start, column_length, row_length],
                source: [source_x, source_y, source_width, source_height],
                columns,
                rows,
            });
        }
    }
    out
}

fn bounds([x, y, width, height]: Area) -> Rect {
    Bounds {
        origin: point(px(x), px(y)),
        size: size(px(width.max(0.0)), px(height.max(0.0))),
    }
}

/// For each of `count` pixels along one axis, the pixels of the source it is mixed from and
/// their weights. The source part `(start, length)` is drawn into every tile.
fn axis(
    (start, length): (f32, f32),
    tiles: &[(f32, f32)],
    count: u32,
    limit: u32,
) -> Vec<Vec<(u32, f32)>> {
    // A slice that ends on a whole pixel ends there despite float noise.
    let first = (start + 1e-3).floor().clamp(0.0, limit as f32 - 1.0);
    let last = ((start + length - 1e-3).ceil() - 1.0).clamp(first, limit as f32 - 1.0);
    let mut pixels = vec![Vec::new(); count as usize];
    for &(tile, tile_length) in tiles {
        let step = length / tile_length;
        // Shrunk slices average all the pixels they skip over.
        let taps = step.ceil().clamp(1.0, 16.0) as u32;
        let from = tile.floor().max(0.0) as usize;
        let to = ((tile + tile_length).ceil().max(0.0) as usize).min(pixels.len());
        for (index, weights) in pixels.iter_mut().enumerate().take(to).skip(from) {
            let pixel = index as f32;
            let covered = (tile + tile_length).min(pixel + 1.0) - tile.max(pixel);
            let share = covered.clamp(0.0, 1.0) / taps as f32;
            if share <= 0.0 {
                continue;
            }
            for tap in 0..taps {
                let within = (tap as f32 + 0.5) / taps as f32;
                let at = (start + (pixel + within - tile) * step - 0.5).clamp(first, last);
                let low = at.floor();
                let part = at - low;
                weights.push((low as u32, (1.0 - part) * share));
                if part > 0.0 {
                    weights.push(((low + 1.0).min(last) as u32, part * share));
                }
            }
        }
    }
    pixels
}

/// The straight-alpha BGRA pixels of an image.
struct Pixels<'a> {
    bytes: &'a [u8],
    width: u32,
    height: u32,
}

impl Pixels<'_> {
    fn premultiplied(&self, column: u32, row: u32) -> [f32; 4] {
        let index = (row * self.width + column) as usize * 4;
        let Some(&[blue, green, red, alpha]) = self
            .bytes
            .get(index..index + 4)
            .and_then(|pixel| <&[u8; 4]>::try_from(pixel).ok())
        else {
            return [0.0; 4];
        };
        let alpha = f32::from(alpha) / 255.0;
        let [blue, green, red] = [blue, green, red].map(|value| f32::from(value) * alpha);
        [blue, green, red, alpha * 255.0]
    }

    /// The part `[x, y, width, height]` of the image as `columns` × `rows` pixels. Sampling
    /// is smooth but never reads a pixel the part does not touch.
    #[cfg(test)]
    fn slice(&self, part: Area, (columns, rows): (u32, u32), opacity: f32) -> Vec<u8> {
        let whole = |count: u32| [(0.0, count as f32)];
        self.tiled(
            part,
            (columns, rows),
            (&whole(columns), &whole(rows)),
            opacity,
        )
    }

    /// `columns` × `rows` pixels with a copy of the part `[x, y, width, height]` of the image
    /// in every tile, each a start and a length along its axis. A tile that covers a pixel
    /// partly counts for that share of it.
    fn tiled(
        &self,
        part: Area,
        (columns, rows): (u32, u32),
        (tile_columns, tile_rows): Tiles<'_>,
        opacity: f32,
    ) -> Vec<u8> {
        let across = axis((part[0], part[2]), tile_columns, columns, self.width);
        let down = axis((part[1], part[3]), tile_rows, rows, self.height);
        let mut out = Vec::with_capacity(columns as usize * rows as usize * 4);
        for lines in &down {
            for places in &across {
                let mut sum = [0.0; 4];
                for &(row, height) in lines {
                    for &(column, width) in places {
                        for (sum, value) in sum.iter_mut().zip(self.premultiplied(column, row)) {
                            *sum += value * width * height;
                        }
                    }
                }
                let [blue, green, red, alpha] = sum;
                let straight = |value: f32| {
                    if alpha > 0.0 {
                        (value / alpha * 255.0).round().clamp(0.0, 255.0) as u8
                    } else {
                        0
                    }
                };
                out.extend([blue, green, red].map(straight));
                out.push((alpha * opacity).round().clamp(0.0, 255.0) as u8);
            }
        }
        out
    }
}

/// The source image, what is cut out of it and the tiles it is drawn into.
#[derive(Clone, Hash, PartialEq, Eq)]
struct Cut {
    source: usize,
    part: [u32; 4],
    size: (u32, u32),
    tiles: [Vec<(u32, u32)>; 2],
    opacity: u32,
}

/// A slice, with its source so that its address stays its own.
type Slice = (Arc<RenderImage>, Arc<RenderImage>);

thread_local! {
    static SLICES: RefCell<HashMap<Cut, Slice>> = RefCell::default();
}
const CACHED_SLICES: usize = 256;
/// The longest side and the most pixels of a slice; a larger one is drawn coarser.
const MAX_SIDE: f32 = 4096.0;
const MAX_PIXELS: f32 = 2.0 * 1024.0 * 1024.0;

/// The image of one slice for tiles of `width` × `height` device pixels. `part` is in
/// pixels of the source.
fn slice_image(
    source: &Arc<RenderImage>,
    part: Area,
    (width, height): (f32, f32),
    opacity: f32,
    window: &mut Window,
) -> Option<Arc<RenderImage>> {
    let shrink = (MAX_PIXELS / (width * height)).sqrt().min(1.0);
    let side = |length: f32| (length * shrink).ceil().clamp(1.0, MAX_SIDE) as u32;
    let size = (side(width), side(height));
    let whole = ([(0.0, size.0 as f32)], [(0.0, size.1 as f32)]);
    tiled_image(source, part, size, (&whole.0, &whole.1), opacity, window)
}

/// The image of `size` device pixels that shows one slice in each of its tiles.
fn tiled_image(
    source: &Arc<RenderImage>,
    part: Area,
    size: (u32, u32),
    tiles: Tiles<'_>,
    opacity: f32,
    window: &mut Window,
) -> Option<Arc<RenderImage>> {
    let cut = Cut {
        source: Arc::as_ptr(source) as usize,
        part: part.map(f32::to_bits),
        size,
        tiles: [tiles.0, tiles.1].map(|tiles| {
            tiles
                .iter()
                .map(|&(start, length)| (start.to_bits(), length.to_bits()))
                .collect()
        }),
        opacity: opacity.to_bits(),
    };
    let cached = SLICES.with(|slices| slices.borrow().get(&cut).map(|slice| slice.1.clone()));
    if cached.is_some() {
        return cached;
    }
    let size = source.size(0);
    let pixels = Pixels {
        bytes: source.as_bytes(0)?,
        width: u32::try_from(size.width.0).ok()?,
        height: u32::try_from(size.height.0).ok()?,
    };
    let data = pixels.tiled(part, cut.size, tiles, opacity);
    let image = crate::render_image(image::RgbaImage::from_raw(cut.size.0, cut.size.1, data)?);
    let dropped = SLICES.with(|slices| {
        let mut slices = slices.borrow_mut();
        let dropped = if slices.len() >= CACHED_SLICES {
            std::mem::take(&mut *slices)
        } else {
            HashMap::new()
        };
        slices.insert(cut, (source.clone(), image.clone()));
        dropped
    });
    if !dropped.is_empty() {
        for (_, image) in dropped.into_values() {
            crate::raster::discard(image);
        }
        crate::raster::release_later(window);
    }
    Some(image)
}

/// Paints the border image of a box and reports whether it did. `border_box` is the box's
/// frame and `border` its used border widths, both at the painted scale; `scale` is the
/// card zoom.
pub(super) fn paint(
    window: &mut Window,
    border_box: Rect,
    border: Sides,
    values: &Values,
    env: &RenderEnv,
    (opacity, scale): (f32, f32),
) -> bool {
    let Some(value) = value(values) else {
        return false;
    };
    if support(values, None).is_err() {
        return false;
    }
    let Some(source) = value.get("source") else {
        return false;
    };
    let frame = [
        pixels_f32(border_box.origin.x),
        pixels_f32(border_box.origin.y),
        pixels_f32(border_box.size.width),
        pixels_f32(border_box.size.height),
    ];
    let Some(outset) = sides(value, "outset", |amount_value, side| {
        let bases = Bases {
            number: border[side],
            percent: 0.0,
            auto: 0.0,
            scale,
        };
        amount(amount_value, bases, env)
    }) else {
        return false;
    };
    let area = [
        frame[0] - outset[3],
        frame[1] - outset[0],
        frame[2] + outset[1] + outset[3],
        frame[3] + outset[0] + outset[2],
    ];
    let (area_width, area_height) = (area[2], area[3]);
    if area_width <= 0.0 || area_height <= 0.0 {
        return false;
    }
    let raster_source = source.get("kind").and_then(Value::as_str) == Some("image");
    let raster = raster_source
        .then(|| fill_paint_image(source, env))
        .flatten();
    let image = match &raster {
        Some(raster) => {
            let size = raster.size(0);
            (size.width.0 as f32, size.height.0 as f32)
        }
        None if is_gradient(source) => (area_width, area_height),
        None => return false,
    };
    if image.0 <= 0.0 || image.1 <= 0.0 {
        return false;
    }
    let sprite: Option<Arc<RenderImage>> = match raster {
        Some(raster) => Some(raster),
        None => gradient::image(source, image.0, image.1, 1.0, env, window),
    };
    let Some(sprite) = sprite else {
        return false;
    };
    // A raster's units are its own pixels, a CSS pixel each; a gradient is already drawn
    // at the painted size, so a number slice of it is scaled instead.
    let (unit, slice_number) = if raster_source {
        (scale, 1.0)
    } else {
        (1.0, scale)
    };
    // Slices larger than the image are the whole image (§6.3).
    let Some(slice) = sides(value, "slice", |amount_value, side| {
        let length = across(side, image);
        let bases = Bases {
            number: slice_number,
            percent: length,
            auto: 0.0,
            scale: slice_number,
        };
        amount(amount_value, bases, env).map(|slice| slice.min(length))
    }) else {
        return false;
    };
    let Some(widths) = sides(value, "width", |amount_value, side| {
        let bases = Bases {
            number: border[side],
            percent: across(side, (area_width, area_height)),
            auto: slice[side] * unit,
            scale,
        };
        amount(amount_value, bases, env)
    }) else {
        return false;
    };
    let layout = Nine {
        area,
        image,
        slice,
        widths: fit_widths(widths, (area_width, area_height)),
        fill: value.get("fill").and_then(Value::as_bool).unwrap_or(false),
        repeat: (repeat(value, "x"), repeat(value, "y")),
        unit,
    };
    draw(window, &sprite, &layout, opacity);
    true
}

/// A nine-slice drawing: the area, the source's size in its own units, the slices in those
/// units, the widths of the regions at the painted scale, and the painted pixels per unit
/// for a middle with no edge to take its scale from.
pub(super) struct Nine {
    pub(super) area: Area,
    pub(super) image: (f32, f32),
    pub(super) slice: Sides,
    pub(super) widths: Sides,
    pub(super) fill: bool,
    pub(super) repeat: (Tiling, Tiling),
    pub(super) unit: f32,
}

/// Draws the visible tiles of a nine-slice drawing of `sprite`, whose pixels may be denser
/// than the units of `nine.image`.
pub(super) fn draw(window: &mut Window, sprite: &Arc<RenderImage>, nine: &Nine, opacity: f32) {
    let mask = crate::transform::local_mask(window);
    let visible = [
        pixels_f32(mask.origin.x),
        pixels_f32(mask.origin.y),
        pixels_f32(mask.size.width),
        pixels_f32(mask.size.height),
    ];
    let layout = Layout {
        unit: nine.unit,
        visible,
        area: nine.area,
        image: nine.image,
        slice: nine.slice,
        widths: nine.widths,
        fill: nine.fill,
        repeat: nine.repeat,
    };
    let image = nine.image;
    let area = nine.area;
    // A gradient has its own resolution; its parts are measured in its pixels.
    let pixels = sprite.size(0);
    let (dense_x, dense_y) = (
        pixels.width.0 as f32 / image.0,
        pixels.height.0 as f32 / image.1,
    );
    let device = window.scale_factor() * crate::transform::raster_stretch(bounds(area));
    for piece in pieces(&layout) {
        // The tiles of a piece have one size.
        let (Some(&(_, width)), Some(&(_, height))) = (piece.columns.first(), piece.rows.first())
        else {
            continue;
        };
        let [x, y, source_width, source_height] = piece.source;
        let part = [
            x * dense_x,
            y * dense_y,
            source_width * dense_x,
            source_height * dense_y,
        ];
        let spaced = nine.repeat.0 == Tiling::Space || nine.repeat.1 == Tiling::Space;
        if spaced && draw_spaced(window, sprite, (part, &piece), opacity) {
            continue;
        }
        let Some(slice) = slice_image(
            sprite,
            part,
            (width * device, height * device),
            opacity,
            window,
        ) else {
            continue;
        };
        let slice = crate::color_filter::image(slice);
        crate::transform::with_mask(window, bounds(piece.region), &mut |window| {
            for &(row, _) in &piece.rows {
                for &(column, _) in &piece.columns {
                    let tile = bounds([column, row, width, height]);
                    crate::transform::image(window, tile, tile, Corners::default(), slice.clone());
                }
            }
        });
    }
}

/// Draws the tiles of a piece as one image. The gaps of `space` put tiles at fractions of a
/// pixel, where Chrome keeps them: a pixel at the edge of a tile shows the part of the tile
/// that covers it. Reports whether it drew them; a warped or very large piece is left.
fn draw_spaced(
    window: &mut Window,
    sprite: &Arc<RenderImage>,
    (part, piece): (Area, &Piece),
    opacity: f32,
) -> bool {
    if crate::transform::active() {
        return false;
    }
    let device = window.scale_factor();
    // The first device pixel the tiles touch, how many they reach over, and the tiles from it.
    let along = |tiles: &[(f32, f32)]| {
        let start = (tiles.first()?.0 * device + 1e-3).floor();
        let end = tiles
            .last()
            .map(|tile| ((tile.0 + tile.1) * device - 1e-3).ceil())?;
        let tiles: Vec<_> = tiles
            .iter()
            .map(|&(at, length)| (at * device - start, length * device))
            .collect();
        (end - start <= MAX_SIDE).then_some((start, (end - start).max(1.0), tiles))
    };
    let (Some((left, width, columns)), Some((top, height, rows))) =
        (along(&piece.columns), along(&piece.rows))
    else {
        return false;
    };
    if width * height > MAX_PIXELS {
        return false;
    }
    let size = (width as u32, height as u32);
    let Some(image) = tiled_image(sprite, part, size, (&columns, &rows), opacity, window) else {
        return false;
    };
    let area = bounds([left, top, width, height].map(|value| value / device));
    crate::transform::image(
        window,
        area,
        area,
        Corners::default(),
        crate::color_filter::image(image),
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(widths: Sides, fill: bool, repeat: (Tiling, Tiling)) -> Layout {
        Layout {
            area: [0.0, 0.0, 100.0, 60.0],
            image: (30.0, 30.0),
            slice: [10.0; 4],
            widths,
            fill,
            repeat,
            unit: 1.0,
            visible: EVERYWHERE,
        }
    }

    const EVERYWHERE: Area = [-1.0e6, -1.0e6, 2.0e6, 2.0e6];
    const ALL: (f32, f32) = (-1.0e6, 1.0e6);

    #[test]
    fn a_slice_never_shows_its_neighbour() {
        // Regression: the image was stretched whole, so a corner faded into the next edge.
        // Chrome, a 3px image (red corners, blue edges, green middle) in 30px borders.
        let (red, blue, green) = ([0, 0, 255, 255], [255, 0, 0, 255], [0, 128, 0, 255]);
        let bytes = [red, blue, red, blue, green, blue, red, blue, red].concat();
        let image = Pixels {
            bytes: &bytes,
            width: 3,
            height: 3,
        };
        let all = |part: Area, size: (u32, u32), color: [u8; 4]| {
            let pixels = image.slice(part, size, 1.0);
            assert_eq!(pixels.len(), (size.0 * size.1 * 4) as usize);
            assert!(pixels.chunks(4).all(|pixel| pixel == color), "{part:?}");
        };
        all([0.0, 0.0, 1.0, 1.0], (30, 30), red);
        all([1.0, 0.0, 1.0, 1.0], (60, 30), blue);
        all([1.0, 1.0, 1.0, 1.0], (60, 30), green);
        // `slice: 40%` cuts inside a pixel: the corner reaches 1.2px into the image, and
        // Chrome fades there from red to 62% blue. The middle of 0.6px is all one pixel.
        let row = image.slice([0.0, 0.0, 1.2, 1.2], (30, 30), 1.0);
        let blues: Vec<u8> = row[..120].chunks(4).map(|pixel| pixel[0]).collect();
        assert!(blues[..12].iter().all(|blue| *blue == 0));
        for (column, chrome) in [(16, 0x1f), (20, 0x4f), (25, 0x7f), (28, 0x9f)] {
            assert!(blues[column].abs_diff(chrome) <= 16, "{column}: {blues:?}");
        }
        all([1.2, 0.0, 0.6, 0.4], (60, 30), blue);
        // The opacity of the box thins the slice.
        assert_eq!(image.slice([0.0, 0.0, 1.0, 1.0], (1, 1), 0.5)[3], 128);
        // A shrunk slice is the average of its pixels.
        let shrunk = image.slice([0.0, 0.0, 3.0, 1.0], (1, 1), 1.0);
        assert_eq!(shrunk, [85, 0, 170, 255]);
    }

    #[test]
    fn a_tile_covers_the_pixels_at_its_ends_partly() {
        // Two tiles of three pixels, the second at 4.25.
        let bytes = [[0, 0, 255, 255], [0, 0, 255, 255]].concat();
        let image = Pixels {
            bytes: &bytes,
            width: 2,
            height: 1,
        };
        let part = [0.0, 0.0, 2.0, 1.0];
        let columns = [(0.0, 3.0), (4.25, 3.0)];
        let row = image.tiled(part, (8, 1), (&columns, &[(0.0, 1.0)]), 1.0);
        let alphas: Vec<u8> = row.chunks(4).map(|pixel| pixel[3]).collect();
        assert_eq!(alphas, [255, 255, 255, 0, 191, 255, 255, 64]);
        // The color of a pixel does not fade with its share.
        assert_eq!(row[4 * 4..4 * 4 + 3], [0, 0, 255]);
    }

    #[test]
    fn nine_regions_cover_the_area_and_the_middle_needs_fill() {
        let stretch = (Tiling::Stretch, Tiling::Stretch);
        let without = pieces(&layout([10.0; 4], false, stretch));
        assert_eq!(without.len(), 8);
        let with = pieces(&layout([10.0; 4], true, stretch));
        assert_eq!(with.len(), 9);
        let middle = &with[4];
        assert_eq!(middle.region, [10.0, 10.0, 80.0, 40.0]);
        assert_eq!(middle.source, [10.0, 10.0, 10.0, 10.0]);
        assert_eq!(middle.columns, [(10.0, 80.0)]);
        // A corner takes its whole region.
        assert_eq!(with[2].region, [90.0, 0.0, 10.0, 10.0]);
        assert_eq!(with[2].source, [20.0, 0.0, 10.0, 10.0]);
    }

    #[test]
    fn edges_tile_at_the_scale_of_their_thickness() {
        // Top edge 20px thick: the 10px slice doubles to 20px tiles along 60px.
        let layout = layout(
            [20.0, 20.0, 20.0, 20.0],
            false,
            (Tiling::Repeat, Tiling::Round),
        );
        let top = &pieces(&layout)[1];
        assert_eq!(top.region, [20.0, 0.0, 60.0, 20.0]);
        assert_eq!(top.columns, [(20.0, 20.0), (40.0, 20.0), (60.0, 20.0)]);
        // The left edge rounds its 20px tiles into the 20px middle height.
        let left = &pieces(&layout)[3];
        assert_eq!(left.rows, [(20.0, 20.0)]);
    }

    /// Measured with a numbered image, cut 5 points in and drawn 27 points wide: UIKit starts
    /// the 10 points of its middle anew from the left and the top, AppKit from the bottom.
    #[test]
    fn tiles_run_from_the_start_or_the_end() {
        assert_eq!(
            tiles(Tiling::RepeatStart, 5.0, 17.0, 10.0, ALL),
            [(5.0, 10.0), (15.0, 10.0)]
        );
        assert_eq!(
            tiles(Tiling::RepeatEnd, 5.0, 17.0, 10.0, ALL),
            [(2.0, 10.0), (12.0, 10.0)]
        );
        assert_eq!(
            tiles(Tiling::RepeatEnd, 0.0, 4.0, 10.0, ALL),
            [(-6.0, 10.0)]
        );
    }

    #[test]
    fn repeat_centres_space_spreads_and_round_fits_whole_tiles() {
        assert_eq!(
            tiles(Tiling::Repeat, 0.0, 50.0, 20.0, ALL),
            [(-5.0, 20.0), (15.0, 20.0), (35.0, 20.0)]
        );
        assert_eq!(
            tiles(Tiling::Space, 0.0, 55.0, 15.0, ALL),
            [(2.5, 15.0), (20.0, 15.0), (37.5, 15.0)]
        );
        assert!(tiles(Tiling::Space, 0.0, 10.0, 20.0, ALL).is_empty());
        assert_eq!(
            tiles(Tiling::Round, 0.0, 50.0, 22.0, ALL),
            [(0.0, 25.0), (25.0, 25.0)]
        );
        assert_eq!(tiles(Tiling::Stretch, 4.0, 50.0, 20.0, ALL), [(4.0, 50.0)]);
        assert!(tiles(Tiling::Repeat, 0.0, 50.0, 0.0, ALL).is_empty());
    }

    #[test]
    fn overlapping_widths_shrink_by_one_factor() {
        assert_eq!(
            fit_widths([40.0, 10.0, 40.0, 10.0], (100.0, 40.0)),
            [20.0, 5.0, 20.0, 5.0]
        );
        assert_eq!(fit_widths([1.0; 4], (100.0, 40.0)), [1.0; 4]);
    }

    #[test]
    fn amounts_follow_their_kind() {
        let env = RenderEnv::default();
        let number = serde_json::json!(2);
        let percent = serde_json::json!({"value": 25, "unit": "percent"});
        let auto = serde_json::json!("auto");
        let bases = Bases {
            number: 4.0,
            percent: 80.0,
            auto: 9.0,
            scale: 1.0,
        };
        assert_eq!(amount(Some(&number), bases, &env), Some(8.0));
        assert_eq!(amount(Some(&percent), bases, &env), Some(20.0));
        assert_eq!(amount(Some(&auto), bases, &env), Some(9.0));
        assert_eq!(amount(None, bases, &env), Some(0.0));
    }

    #[test]
    fn a_long_edge_of_small_tiles_is_tiled_to_its_end() {
        // Regression: at most 512 tiles were drawn, so a 1438px edge of 1px tiles stopped
        // after 512px.
        let spans = tiles(Tiling::Repeat, 1.0, 1438.0, 1.0, ALL);
        // Tiles are centred, so half tiles end the edge on both sides.
        assert_eq!(spans.first().map(|span| span.0), Some(0.5));
        assert_eq!(spans.last().map(|(x, length)| x + length), Some(1439.5));
        assert_eq!(spans.len(), 1439);
        // Only the visible tiles are computed.
        let visible = tiles(Tiling::Repeat, 1.0, 1438.0, 1.0, (700.5, 710.0));
        assert_eq!(visible.first(), Some(&(700.5, 1.0)));
        assert_eq!(visible.last(), Some(&(709.5, 1.0)));
        assert_eq!(
            tiles(Tiling::Round, 0.0, 100.0, 10.0, (55.0, 65.0)),
            [(50.0, 10.0), (60.0, 10.0)]
        );
        assert_eq!(
            tiles(Tiling::Space, 0.0, 55.0, 15.0, (19.0, 21.0)),
            [(20.0, 15.0)]
        );
    }

    #[test]
    fn absolute_lengths_and_auto_scale_with_the_card() {
        // Regression: at half zoom a 10px width and outset stayed 10px.
        let env = RenderEnv::default();
        let ten = serde_json::json!({"value": 10, "unit": "px"});
        let half = Bases {
            number: 2.0,
            percent: 80.0,
            auto: 3.0,
            scale: 0.5,
        };
        assert_eq!(amount(Some(&ten), half, &env), Some(5.0));
        let whole = Bases { scale: 1.0, ..half };
        assert_eq!(amount(Some(&ten), whole, &env), Some(10.0));
        // A percentage takes a base that is already at the painted scale.
        let percent = serde_json::json!({"value": 50, "unit": "percent"});
        assert_eq!(amount(Some(&percent), half, &env), Some(40.0));
        // A middle with no edge takes the raster's unit at the card scale.
        let mut zoomed = layout([0.0; 4], true, (Tiling::Repeat, Tiling::Repeat));
        zoomed.unit = 0.5;
        zoomed.slice = [0.0; 4];
        let middle = pieces(&zoomed);
        assert_eq!(middle.len(), 1);
        assert_eq!(middle[0].columns.first().map(|tile| tile.1), Some(15.0));
    }

    #[test]
    fn a_font_relative_width_is_reported_not_drawn() {
        // Regression: `ch` and the other font-relative units were read as pixels.
        for unit in ["ch", "ex", "cap", "ic", "lh", "rlh", "cqw", "em"] {
            let mut values = Values::new();
            values.insert(
                "borderImage".into(),
                RValue::NineSlice(serde_json::json!({
                    "source": {"kind": "linearGradient", "stops": [
                        {"color": "#ff0000"}, {"color": "#0000ff"}
                    ]},
                    "width": {"top": {"value": 2, "unit": unit}},
                })),
            );
            assert_eq!(support(&values, None), Err(RELATIVE_UNIT), "{unit}");
        }
    }

    #[test]
    fn an_image_that_does_not_decode_is_reported() {
        // Regression: a border image with missing bytes was counted as drawn.
        let mut values = Values::new();
        values.insert(
            "borderImage".into(),
            RValue::NineSlice(serde_json::json!({
                "source": {"kind": "image", "reference": {"kind": "url", "url": "missing.png"}},
            })),
        );
        assert_eq!(support(&values, None), Ok(()));
        assert_eq!(
            support(&values, Some(&RenderEnv::default())),
            Err(UNDECODABLE)
        );
    }

    #[test]
    fn slices_wider_than_the_image_empty_the_edges_between_them() {
        let mut wide = layout([10.0; 4], true, (Tiling::Stretch, Tiling::Stretch));
        wide.slice = [10.0, 15.0, 10.0, 15.0];
        // Top, middle and bottom columns have no image left; corners and side edges stay.
        assert_eq!(pieces(&wide).len(), 6);
    }
}
