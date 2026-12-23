//! Nine-slice coverage on the CPU raster, for mask borders (CSS Masking 1 §6) and
//! reflection masks drawn in effect groups. The regions, scales and tiles are the ones
//! `border_image::paint` draws; the coverage of a pixel is the alpha of the image at the
//! point of its tile the pixel centre falls on. Outside the nine-slice area it is zero.

use super::{Bases, Layout, Sides, across, amount, fit_widths, is_gradient, pieces, repeat, sides};
use crate::RenderEnv;
use crate::raster::{self, Raster};
use gpui::{Bounds, Pixels};
use serde_json::Value;

/// The alpha of the nine-slice `value` drawn around `border_box` with border widths
/// `border`, for every pixel of `raster`, or `None` when its source cannot be read.
/// Lengths are CSS pixels: `raster`, `border_box` and `border` are in model space.
pub(in crate::shared) fn coverage(
    raster: &Raster,
    value: &Value,
    border_box: Bounds<Pixels>,
    border: Sides,
    env: &RenderEnv,
) -> Option<Vec<f32>> {
    let source = value.get("source")?;
    let frame = [
        f32::from(border_box.origin.x),
        f32::from(border_box.origin.y),
        f32::from(border_box.size.width),
        f32::from(border_box.size.height),
    ];
    let bases = |number: f32, percent: f32, auto: f32| Bases {
        number,
        percent,
        auto,
        scale: 1.0,
    };
    let outset = sides(value, "outset", |amount_value, side| {
        amount(amount_value, bases(border[side], 0.0, 0.0), env)
    })?;
    let area = [
        frame[0] - outset[3],
        frame[1] - outset[0],
        frame[2] + outset[1] + outset[3],
        frame[3] + outset[0] + outset[2],
    ];
    let mut out = vec![0.0; raster.pixels.len()];
    if area[2] <= 0.0 || area[3] <= 0.0 {
        return Some(out);
    }
    let image = if is_gradient(source) {
        (area[2], area[3])
    } else {
        // An image without a natural size takes the border image area (CSS Images 3 §5.3,
        // the default object size).
        let natural = raster::intrinsic(source, env)?;
        if natural.sized {
            natural.size
        } else {
            (area[2], area[3])
        }
    };
    if image.0 <= 0.0 || image.1 <= 0.0 {
        return Some(out);
    }
    let sampler = raster::sampler(source, image.0, image.1, raster.scale, env)?;
    let slice = sides(value, "slice", |amount_value, side| {
        let length = across(side, image);
        amount(amount_value, bases(1.0, length, 0.0), env).map(|slice| slice.min(length))
    })?;
    let widths = sides(value, "width", |amount_value, side| {
        let percent = across(side, (area[2], area[3]));
        amount(amount_value, bases(border[side], percent, slice[side]), env)
    })?;
    let bounds = raster.bounds();
    let layout = Layout {
        unit: 1.0,
        visible: [
            f32::from(bounds.origin.x),
            f32::from(bounds.origin.y),
            f32::from(bounds.size.width),
            f32::from(bounds.size.height),
        ],
        area,
        image,
        slice,
        widths: fit_widths(widths, (area[2], area[3])),
        fill: value.get("fill").and_then(Value::as_bool).unwrap_or(false),
        repeat: (repeat(value, "x"), repeat(value, "y")),
    };
    let across = |value: f32| raster.device(value, 0.0).0.round() as i32 - raster.left;
    let down = |value: f32| raster.device(0.0, value).1.round() as i32 - raster.top;
    for piece in pieces(&layout) {
        let [region_x, region_y, region_width, region_height] = piece.region;
        let [source_x, source_y, source_width, source_height] = piece.source;
        for &(row, row_length) in &piece.rows {
            for &(column, column_length) in &piece.columns {
                let left = across(column.max(region_x));
                let right = across((column + column_length).min(region_x + region_width));
                let top = down(row.max(region_y));
                let bottom = down((row + row_length).min(region_y + region_height));
                for y in top.max(0)..bottom.min(raster.height) {
                    for x in left.max(0)..right.min(raster.width) {
                        let (cx, cy) = raster.centre(x, y);
                        let u = source_x + (cx - column) / column_length * source_width;
                        let v = source_y + (cy - row) / row_length * source_height;
                        let alpha = sampler.sample(u, v, image.0, image.1)[3];
                        let slot = &mut out[(y * raster.width + x) as usize];
                        *slot = slot.max(alpha);
                    }
                }
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};
    use serde_json::json;

    #[test]
    fn a_stretched_gradient_masks_the_border_box() {
        let bounds = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(10.0), px(4.0)),
        };
        let raster = Raster::new(bounds, 1.0).expect("raster");
        // The reference engine's initials: slice `0 fill`, width `auto`.
        let value = json!({"source":{"kind":"linearGradient","angle":90,
                "stops":[{"color":"#000000"},{"color":"#00000000"}]},
            "slice":{"top":0,"right":0,"bottom":0,"left":0},"fill":true,
            "width":{"top":"auto","right":"auto","bottom":"auto","left":"auto"},
            "outset":{"top":0,"right":0,"bottom":0,"left":0},
            "repeat":{"x":"stretch","y":"stretch"}});
        let coverage =
            coverage(&raster, &value, bounds, [0.0; 4], &RenderEnv::default()).expect("coverage");
        assert!(coverage[0] > 0.9);
        assert!(coverage[9] < 0.1);
        // Without the middle slice nothing is left.
        let mut empty = value.clone();
        empty["fill"] = json!(false);
        let none = super::coverage(&raster, &empty, bounds, [0.0; 4], &RenderEnv::default())
            .expect("none");
        assert!(none.iter().all(|alpha| *alpha == 0.0));
    }
}
