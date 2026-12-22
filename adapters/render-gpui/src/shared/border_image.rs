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
//! them in place.

use super::{Rect, Values};

pub(super) mod cpu;
use crate::{RValue, RenderEnv, fill_paint_image, gradient, image_with_opacity, pixels_f32};
use gpui::{Bounds, ContentMask, Corners, Window, point, px, size};
use serde_json::Value;
use std::sync::Arc;

/// A rectangle as `[x, y, width, height]` in CSS pixels.
type Area = [f32; 4];

/// Edges in `[top, right, bottom, left]` order.
type Sides = [f32; 4];

const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// The most tiles drawn along one axis of one region, so a tiny tile stays bounded.
const MAX_TILES: usize = 512;

fn value(values: &Values) -> Option<&Value> {
    match values.get("borderImage") {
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
            | RValue::Position(_),
        )
        | None => None,
    }
}

fn is_gradient(paint: &Value) -> bool {
    matches!(
        paint.get("kind").and_then(Value::as_str),
        Some("linearGradient" | "radialGradient" | "conicGradient")
    )
}

/// Whether the border image is one this painter draws. `none` draws nothing, so it is
/// drawn as well.
pub(super) fn paints(values: &Values) -> bool {
    match values.get("borderImage") {
        Some(RValue::Keyword(keyword)) => keyword == "none",
        Some(_) => value(values)
            .and_then(|value| value.get("source"))
            .is_some_and(|source| {
                source.get("kind").and_then(Value::as_str) == Some("image")
                    || is_gradient(source)
                        && gradient::unsupported_reason(source, &RenderEnv::default()).is_none()
            }),
        None => true,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tiling {
    Stretch,
    Repeat,
    Round,
    Space,
}

fn repeat(value: &Value, axis: &str) -> Tiling {
    match value
        .get("repeat")
        .and_then(|repeat| repeat.get(axis))
        .and_then(Value::as_str)
    {
        Some("repeat") => Tiling::Repeat,
        Some("round") => Tiling::Round,
        Some("space") => Tiling::Space,
        _ => Tiling::Stretch,
    }
}

/// One edge amount in CSS pixels. A number multiplies `number_base`, a percentage takes
/// `percent_base`, and `auto` is `auto_value`.
fn amount(
    amount: Option<&Value>,
    number_base: f32,
    percent_base: f32,
    auto_value: f32,
    env: &RenderEnv,
) -> f32 {
    match amount {
        Some(Value::Number(number)) => number.as_f64().unwrap_or(0.0) as f32 * number_base,
        Some(Value::String(keyword)) if keyword == "auto" => auto_value,
        Some(length @ Value::Object(_)) => crate::fill_length_px(Some(length), percent_base, env),
        Some(_) | None => 0.0,
    }
}

fn sides(value: &Value, key: &str, resolve: impl Fn(Option<&Value>, usize) -> f32) -> Sides {
    let edges = value.get(key);
    std::array::from_fn(|side| {
        resolve(edges.and_then(|edges| edges.get(SIDES[side])), side).max(0.0)
    })
}

/// The axis length an edge's percentage refers to: height for top and bottom.
fn across(side: usize, (width, height): (f32, f32)) -> f32 {
    if side.is_multiple_of(2) {
        height
    } else {
        width
    }
}

/// Scales every width by the same factor when opposite widths overlap (§6.4).
fn fit_widths(widths: Sides, (width, height): (f32, f32)) -> Sides {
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

/// The start and length of each tile along one axis of a region (§6.6 steps 2 and 3).
fn tiles(mode: Tiling, start: f32, region: f32, tile: f32) -> Vec<(f32, f32)> {
    if region <= 0.0 || tile <= 0.0 || !tile.is_finite() {
        return Vec::new();
    }
    match mode {
        Tiling::Stretch => vec![(start, region)],
        Tiling::Round => {
            let count = (region / tile).round().max(1.0);
            let length = region / count;
            (0..(count as usize).min(MAX_TILES))
                .map(|index| (start + index as f32 * length, length))
                .collect()
        }
        Tiling::Repeat => {
            let first = start + (region - tile) / 2.0;
            let before = ((first - start) / tile).ceil().max(0.0);
            let origin = first - before * tile;
            (0..MAX_TILES)
                .map(|index| origin + index as f32 * tile)
                .take_while(|&x| x < start + region)
                .map(|x| (x, tile))
                .collect()
        }
        Tiling::Space => {
            let count = (region / tile).floor();
            if count < 1.0 {
                return Vec::new();
            }
            let gap = (region - count * tile) / (count + 1.0);
            (0..(count as usize).min(MAX_TILES))
                .map(|index| (start + gap + index as f32 * (tile + gap), tile))
                .collect()
        }
    }
}

/// The scale that fits a slice of length `slice` into a region of `width`, if any.
fn factor(width: f32, slice: f32) -> Option<f32> {
    (slice > 0.0 && width > 0.0).then(|| width / slice)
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
        .unwrap_or(1.0);
    let row_scale = factor(left, slice_left)
        .or_else(|| factor(right, slice_right))
        .unwrap_or(1.0);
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

/// Paints the border image of a box and reports whether it did. `border_box` is the box's
/// frame and `border` its used border widths.
pub(super) fn paint(
    window: &mut Window,
    border_box: Rect,
    border: Sides,
    values: &Values,
    env: &RenderEnv,
    opacity: f32,
) -> bool {
    let Some(value) = value(values) else {
        return false;
    };
    let Some(source) = value.get("source") else {
        return false;
    };
    let frame = [
        pixels_f32(border_box.origin.x),
        pixels_f32(border_box.origin.y),
        pixels_f32(border_box.size.width),
        pixels_f32(border_box.size.height),
    ];
    let outset = sides(value, "outset", |amount_value, side| {
        amount(amount_value, border[side], 0.0, 0.0, env)
    });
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
    let raster = (source.get("kind").and_then(Value::as_str) == Some("image"))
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
    let sprite: Option<Arc<gpui::RenderImage>> = match raster {
        Some(raster) => image_with_opacity(raster, opacity),
        None => gradient::image(source, image.0, image.1, opacity, env, window),
    };
    let Some(sprite) = sprite else {
        return false;
    };
    // Slices larger than the image are the whole image (§6.3).
    let slice = sides(value, "slice", |amount_value, side| {
        let length = across(side, image);
        amount(amount_value, 1.0, length, 0.0, env).min(length)
    });
    let widths = sides(value, "width", |amount_value, side| {
        amount(
            amount_value,
            border[side],
            across(side, (area_width, area_height)),
            slice[side],
            env,
        )
    });
    let layout = Layout {
        area,
        image,
        slice,
        widths: fit_widths(widths, (area_width, area_height)),
        fill: value.get("fill").and_then(Value::as_bool).unwrap_or(false),
        repeat: (repeat(value, "x"), repeat(value, "y")),
    };
    for piece in pieces(&layout) {
        let [source_x, source_y, source_width, source_height] = piece.source;
        window.with_content_mask(
            Some(ContentMask {
                bounds: bounds(piece.region),
            }),
            |window| {
                for &(row, row_length) in &piece.rows {
                    for &(column, column_length) in &piece.columns {
                        // The whole image, scaled so the slice lands on this tile.
                        let scale_x = column_length / source_width;
                        let scale_y = row_length / source_height;
                        let whole = [
                            column - source_x * scale_x,
                            row - source_y * scale_y,
                            image.0 * scale_x,
                            image.1 * scale_y,
                        ];
                        window.with_content_mask(
                            Some(ContentMask {
                                bounds: bounds([column, row, column_length, row_length]),
                            }),
                            |window| {
                                let whole = bounds(whole);
                                let _ = window.paint_image(
                                    whole,
                                    whole,
                                    Corners::default(),
                                    sprite.clone(),
                                    0,
                                    false,
                                );
                            },
                        );
                    }
                }
            },
        );
    }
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
        }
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

    #[test]
    fn repeat_centres_space_spreads_and_round_fits_whole_tiles() {
        assert_eq!(
            tiles(Tiling::Repeat, 0.0, 50.0, 20.0),
            [(-5.0, 20.0), (15.0, 20.0), (35.0, 20.0)]
        );
        assert_eq!(
            tiles(Tiling::Space, 0.0, 55.0, 15.0),
            [(2.5, 15.0), (20.0, 15.0), (37.5, 15.0)]
        );
        assert!(tiles(Tiling::Space, 0.0, 10.0, 20.0).is_empty());
        assert_eq!(
            tiles(Tiling::Round, 0.0, 50.0, 22.0),
            [(0.0, 25.0), (25.0, 25.0)]
        );
        assert_eq!(tiles(Tiling::Stretch, 4.0, 50.0, 20.0), [(4.0, 50.0)]);
        assert!(tiles(Tiling::Repeat, 0.0, 50.0, 0.0).is_empty());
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
        assert_eq!(amount(Some(&number), 4.0, 80.0, 9.0, &env), 8.0);
        assert_eq!(amount(Some(&percent), 4.0, 80.0, 9.0, &env), 20.0);
        assert_eq!(amount(Some(&auto), 4.0, 80.0, 9.0, &env), 9.0);
        assert_eq!(amount(None, 4.0, 80.0, 9.0, &env), 0.0);
    }

    #[test]
    fn slices_wider_than_the_image_empty_the_edges_between_them() {
        let mut wide = layout([10.0; 4], true, (Tiling::Stretch, Tiling::Stretch));
        wide.slice = [10.0, 15.0, 10.0, 15.0];
        // Top, middle and bottom columns have no image left; corners and side edges stay.
        assert_eq!(pieces(&wide).len(), 6);
    }
}
