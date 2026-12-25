//! Vector drawings under a paint transform, drawn at the device pixels where they show.

use super::clip_polygons::circular;
use super::current;
use super::warp_maths::local_rect;
use super::warped_images::{Key, Source, paint_made};
use crate::warp_raster::{self, Region};
use dui_layout::transform as t;
use gpui::{Bounds, Corners, Pixels, Window};
use resvg::tiny_skia::Transform;

/// Paints the drawing in `rect` through the paint transform, cut to the rounded `area`. `draw`
/// gives its straight-alpha BGRA pixels on a canvas of some columns and rows, onto which the
/// transform puts the points of `rect`, counted from its corner. `key` and `source` name what
/// it draws; `true` is that it was painted. `false` under a perspective, which no such transform can say, and without one.
pub(crate) fn drawing(
    window: &mut Window,
    (area, corners): (Bounds<Pixels>, Corners<Pixels>),
    rect: Bounds<Pixels>,
    (mut key, source): (Vec<u64>, Source),
    draw: impl Fn(Transform, (u32, u32)) -> Option<Vec<u8>>,
) -> bool {
    let Some((warp, [a, b, c, d, e, f])) =
        current().and_then(|warp| t::affine(&warp.plane).map(|plane| (warp, plane)))
    else {
        return false;
    };
    let region = Region {
        rounded: Some((local_rect(area), circular(corners).map(|(r, _)| r))),
        ..Region::default()
    };
    let rect = local_rect(rect);
    // No sampling of an image has this number.
    key.push(3);
    paint_made(
        window,
        (Key(key), Some(source)),
        &warp,
        rect,
        region,
        |made| {
            made.tiles(|tile| {
                let [x0, y0, x1, y1] = tile;
                let size = (u32::try_from(x1 - x0).ok()?, u32::try_from(y1 - y0).ok()?);
                let device = made.device;
                let x = (a * rect.0 + c * rect.1 + e) * device - x0 as f64;
                let y = (b * rect.0 + d * rect.1 + f) * device - y0 as f64;
                let [a, b, c, d] = [a, b, c, d].map(|part| (part * device) as f32);
                let onto = Transform::from_row(a, b, c, d, x as f32, y as f32);
                let pixels = draw(onto, size)?;
                warp_raster::cut_out(pixels, size, &warp.plane, made.region, tile, device)
            })
        },
    );
    true
}
