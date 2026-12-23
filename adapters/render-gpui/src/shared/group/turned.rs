//! A group inside a group that its transform turns, skews, stretches or projects.
//!
//! Its steps are drawn flat, in the box's own coordinates, on a raster of its own, and that
//! raster is then resampled through the transform. The boxes inside overlap as they do upright,
//! and what is around fades the whole.
//!
//! - A turn in the page is one shape of vectors for Chrome, whose edges cover each device pixel
//!   by their share of it. The raster has [`FINER`] pixels for each one it is shown on, and each
//!   shown pixel is the mean of as many samples on both axes.
//! - A turn out of the page makes a layer that Chrome samples once
//!   ([`crate::shared::projected_layer`]).

use super::{Drawer, Glyphs, plan::group_area};
use crate::{
    paint_order::{Painted, Step},
    raster::{self, Pixel, Place, Raster},
    shared::{projected_layer, style_values::Rect},
    warp_raster::{self, Layer, Region, Sampling},
};
use dui_layout::transform::Homography;
use gpui::{Bounds, Pixels, Point, point, px, size};

/// The pixels of the flat raster along one shown pixel, and the samples of that one.
const FINER: usize = 4;

fn numbers(rect: Rect) -> warp_raster::Rect {
    let [x, y, width, height] = [
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    ]
    .map(|value| f64::from(f32::from(value)));
    (x, y, width, height)
}

/// The bounds of `rect` seen through `plane`, or `rect` when nothing of it shows.
pub(super) fn bounds(plane: &Homography, rect: Rect) -> Rect {
    let corners = warp_raster::in_front(plane, &warp_raster::corners(numbers(rect)));
    let Some((left, top, right, bottom)) =
        warp_raster::bounds_of(&warp_raster::map_all(plane, &corners))
    else {
        return rect;
    };
    Bounds {
        origin: point(px(left as f32), px(top as f32)),
        size: size(px((right - left) as f32), px((bottom - top) as f32)),
    }
}

/// The colour of `flat` at the device position `(x, y)`, between the centres of its pixels.
fn between(flat: &Raster, (x, y): (f64, f64)) -> Pixel {
    let (x, y) = (
        x - 0.5 - f64::from(flat.left),
        y - 0.5 - f64::from(flat.top),
    );
    let (column, row) = (x.floor(), y.floor());
    let (across, down) = ((x - column) as f32, (y - row) as f32);
    let (column, row) = (column as i32, row as i32);
    let mut sum = [0.0; 4];
    for (step, share) in [
        ((0, 0), (1.0 - across) * (1.0 - down)),
        ((1, 0), across * (1.0 - down)),
        ((0, 1), (1.0 - across) * down),
        ((1, 1), across * down),
    ] {
        let (column, row) = (column + step.0, row + step.1);
        if column < 0 || row < 0 || column >= flat.width || row >= flat.height {
            continue;
        }
        let pixel = flat.pixels[(row * flat.width + column) as usize];
        for (sum, value) in sum.iter_mut().zip(pixel) {
            *sum += value * share;
        }
    }
    sum
}

/// Paints `flat` over the pixels `[left, top, right, bottom]` of `out`, each the mean of its
/// samples. `inverse` takes a device position of `out` to the coordinates painted into `flat`.
fn average(out: &mut Raster, flat: &Raster, inverse: &Homography, area: warp_raster::Extent) {
    let [left, top, right, bottom] = area.map(|edge| edge as i32);
    let step = 1.0 / FINER as f64;
    let share = (step * step) as f32;
    for row in top..bottom {
        for column in left..right {
            let mut sum = [0.0; 4];
            for sample in 0..FINER * FINER {
                let x = f64::from(column) + ((sample % FINER) as f64 + 0.5) * step;
                let y = f64::from(row) + ((sample / FINER) as f64 + 0.5) * step;
                let Some((x, y)) = dui_layout::transform::map_point(inverse, x, y) else {
                    continue;
                };
                let ink = between(flat, flat.device(x as f32, y as f32));
                for (sum, value) in sum.iter_mut().zip(ink) {
                    *sum += value * share;
                }
            }
            over(out, (column, row), sum);
        }
    }
}

/// Paints one premultiplied colour over a pixel of `out`.
fn over(out: &mut Raster, (column, row): (i32, i32), ink: Pixel) {
    if ink[3] > 0.0 {
        let index = (row - out.top) * out.width + column - out.left;
        raster::over(&mut out.pixels[index as usize], ink);
    }
}

/// Paints `flat` over `out` as a compositor draws a layer through the projection `plane`.
fn compose(
    out: &mut Raster,
    flat: &Raster,
    (plane, sampling): (&Homography, Sampling),
    area: warp_raster::Extent,
) -> Option<()> {
    let layer = Layer {
        pixels: &flat.straight(),
        width: flat.width as u32,
        height: flat.height as u32,
        rect: numbers(flat.bounds()),
        sampling,
    };
    let shown = warp_raster::warp(&layer, plane, &Region::default(), area, 1.0)?;
    let [left, top, ..] = area.map(|edge| edge as i32);
    for (index, pixel) in shown.pixels.as_chunks::<4>().0.iter().enumerate() {
        let index = index as i32;
        let width = shown.width as i32;
        let [blue, green, red, alpha] = pixel.map(|value| f32::from(value) / 255.0);
        let ink = raster::premultiply([red, green, blue, alpha]);
        over(out, (left + index % width, top + index / width), ink);
    }
    Some(())
}

impl Drawer<'_, '_> {
    /// Draws the group of `of` through `plane`, the map of its own coordinates to those around.
    pub(super) fn turned(
        &self,
        out: &mut Raster,
        (of, steps, base): (&Painted<'_>, &[Step<'_>], f32),
        plane: &Homography,
        glyphs: &mut dyn Glyphs,
    ) -> Option<()> {
        let node = of.node;
        let hidden = node
            .transform
            .as_ref()
            .is_some_and(|transform| transform.back_face_hidden);
        let device = f64::from(out.scale);
        let (x, y) = out.device(f32::from(self.shift.x), f32::from(self.shift.y));
        let place = [[device, 0.0, x], [0.0, device, y], [0.0, 0.0, 1.0]];
        let plane = warp_raster::compose(&place, plane);
        let Some(inverse) = warp_raster::invert(&plane).filter(|_| !hidden) else {
            // Seen from behind or on its edge, nothing of it shows.
            return Some(());
        };
        let area = group_area(self.painter, node, steps);
        let screen = (
            f64::from(out.left),
            f64::from(out.top),
            f64::from(out.width),
            f64::from(out.height),
        );
        let Some(shown) = warp_raster::extent(numbers(area), &plane, screen, 1.0) else {
            return Some(());
        };
        let projected = projected_layer::applies(node);
        let least = if projected {
            projected_layer::raster_scale(node) * out.scale
        } else {
            warp_raster::stretch(&plane, numbers(area), screen) as f32
        };
        let wanted = if projected {
            least
        } else {
            least * FINER as f32
        };
        let scale = raster::finest_scale(area).map(|finest| finest.min(wanted))?;
        if scale < least.min(wanted) / 2.0 {
            return None;
        }
        let zoom = out.place.zoom * f64::from(scale / out.scale);
        let mut flat = Raster::placed(
            area,
            scale,
            Place {
                x: 0.0,
                y: 0.0,
                zoom,
            },
        )?;
        let drawer = Drawer {
            painter: self.painter,
            shift: Point::<Pixels>::default(),
            page: None,
            cull: None,
            resampled: !projected,
        };
        drawer.untransformed(&mut flat, of, steps, base, glyphs)?;
        if projected {
            let viewport = (
                f64::from(self.painter.env.width),
                f64::from(self.painter.env.height),
            );
            let sampling = projected_layer::sampling(node, viewport);
            return compose(out, &flat, (&plane, sampling), shown);
        }
        average(out, &flat, &inverse, shown);
        Some(())
    }
}
