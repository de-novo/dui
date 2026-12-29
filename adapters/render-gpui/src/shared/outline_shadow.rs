//! Outer box shadows of a box whose outline is a polygon, such as the notched outline of an
//! edge cutout ([`super::edge_cutout`]).
//!
//! CSS Borders 4 §`border-shape` makes the box's shadows follow its shape. As for a border box
//! (CSS Backgrounds 3 §7), an outer shadow is the outline moved by its offset and grown by its
//! spread, blurred by a Gaussian of standard deviation half the blur radius and painted only
//! outside the outline. Each row of the polygon is blurred exactly along itself, span by span,
//! then the rows are blurred together, as [`super::box_shadow`] does for a rounded box.

use super::box_shadow::step;
use crate::raster::{Raster, premultiply};
use gpui::{Bounds, Window, point, px, size};
use std::fmt::Write as _;

type Point = (f64, f64);

/// Rows of the polygon sampled per row of the raster.
const ROWS: i32 = 4;

/// The spans of `polygon` on the horizontal line at `y`, by the even-odd rule.
fn spans(polygon: &[Point], y: f64) -> Vec<(f32, f32)> {
    let count = polygon.len();
    let mut crossings: Vec<f64> = (0..count)
        .filter_map(|index| {
            let (a, b) = (polygon[index], polygon[(index + 1) % count]);
            let crosses = (a.1 <= y) != (b.1 <= y);
            crosses.then_some(a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0))
        })
        .collect();
    crossings.sort_by(f64::total_cmp);
    crossings
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[left, right]| (*left as f32, *right as f32))
        .collect()
}

/// How much of every pixel of `raster` `polygon` covers, blurred by `deviation`.
pub(super) fn coverage(polygon: &[Point], deviation: f32, raster: &Raster) -> Vec<f32> {
    let pixel = 1.0 / raster.scale;
    let reach = (3.5 * deviation / pixel).ceil() as i32 + 1;
    let edge = |row: i32| (raster.top as f32 + row as f32 / ROWS as f32) * pixel;
    let rows: Vec<Vec<f32>> = (-reach * ROWS..(raster.height + reach) * ROWS)
        .map(|row| {
            let y = f64::from((edge(row) + edge(row + 1)) / 2.0);
            let spans = spans(polygon, y);
            (0..raster.width)
                .map(|column| {
                    let (x, _) = raster.centre(column, 0);
                    spans
                        .iter()
                        .map(|(left, right)| {
                            step(x - left, deviation, pixel) - step(x - right, deviation, pixel)
                        })
                        .sum()
                })
                .collect()
        })
        .collect();
    // How much a row this many rows away adds; the same for every pixel row.
    let weights: Vec<f32> = (0..=2 * reach * ROWS + ROWS)
        .map(|index| {
            let from = ((index - reach * ROWS) as f32 / ROWS as f32 - 0.5) * pixel;
            let to = from + pixel / ROWS as f32;
            step(to, deviation, pixel) - step(from, deviation, pixel)
        })
        .collect();
    let columns = raster.width as usize;
    let mut out = vec![0.0; raster.pixels.len()];
    for (row, line) in out.chunks_exact_mut(columns).enumerate() {
        for (weight, source) in weights.iter().zip(&rows[row * ROWS as usize..]) {
            if *weight > 0.0 {
                for (out, value) in line.iter_mut().zip(source) {
                    *out += weight * value;
                }
            }
        }
    }
    out
}

/// The raster of one outer shadow of `outline`, cast as `shape`, in the coordinates of both.
fn raster(
    outline: &[Point],
    shape: &[Point],
    shadow: &gpui::BoxShadow,
    scale: f32,
) -> Option<Raster> {
    let deviation = f32::from(shadow.blur_radius).max(0.0) / 2.0;
    let reach = f64::from(3.5 * deviation + 1.0);
    let (left, top, right, bottom) = shape.iter().fold(
        (f64::MAX, f64::MAX, f64::MIN, f64::MIN),
        |(l, t, r, b), (x, y)| (l.min(*x), t.min(*y), r.max(*x), b.max(*y)),
    );
    let area = Bounds {
        origin: point(px((left - reach) as f32), px((top - reach) as f32)),
        size: size(
            px((right - left + 2.0 * reach) as f32),
            px((bottom - top + 2.0 * reach) as f32),
        ),
    };
    let mut raster = Raster::new(area, scale)?;
    let cast = coverage(shape, deviation, &raster);
    let cut = coverage(outline, 0.0, &raster);
    let ink = shadow.color.to_rgb();
    for ((pixel, cast), cut) in raster.pixels.iter_mut().zip(cast).zip(cut) {
        let share = (cast * (1.0 - cut)).clamp(0.0, 1.0);
        *pixel = premultiply([ink.r, ink.g, ink.b, ink.a * share]);
    }
    Some(raster)
}

/// Paints the outer shadows of a box whose outline is `outline`, below its background. `cast`
/// tells the shape of a shadow before its blur.
pub(super) fn paint_outer(
    window: &mut Window,
    outline: &[Point],
    cast: &dyn Fn(&gpui::BoxShadow) -> Option<Vec<Point>>,
    shadows: &[gpui::BoxShadow],
) {
    let Some(&(x0, y0)) = outline.first() else {
        return;
    };
    // Measured from the outline's first point, so a box that moves keeps its image.
    let from_first =
        |points: &[Point]| -> Vec<Point> { points.iter().map(|(x, y)| (x - x0, y - y0)).collect() };
    let local = from_first(outline);
    let device = window.scale_factor();
    for shadow in shadows.iter().filter(|shadow| !shadow.inset) {
        let Some(shape) = cast(shadow).map(|shape| from_first(&shape)) else {
            continue;
        };
        let deviation = f32::from(shadow.blur_radius).max(0.0) / 2.0;
        // A wide blur has no detail a pixel would show.
        let scale = if deviation > 0.0 {
            device.min(6.0 / deviation).max(1.0)
        } else {
            device
        };
        let mut key = format!("outline-shadow {scale} {shadow:?}");
        for (x, y) in local.iter().chain(&shape) {
            let _ = write!(key, " {x:.3},{y:.3}");
        }
        let offset = point(px(x0 as f32), px(y0 as f32));
        let draw = || raster(&local, &shape, shadow, scale);
        crate::color_filter::settled(|| crate::raster::paint_cached(key, offset, window, draw));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notch_splits_the_rows_it_crosses() {
        // A 10 by 10 square with a triangular notch down from the middle of its top edge.
        let notched = [
            (0.0, 0.0),
            (3.0, 0.0),
            (5.0, 4.0),
            (7.0, 0.0),
            (10.0, 0.0),
            (10.0, 10.0),
            (0.0, 10.0),
        ];
        assert_eq!(spans(&notched, 2.0), vec![(0.0, 4.0), (6.0, 10.0)]);
        assert_eq!(spans(&notched, 6.0), vec![(0.0, 10.0)]);
    }

    #[test]
    fn a_sharp_shadow_is_cut_where_the_outline_covers_it() {
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let shadow = gpui::BoxShadow {
            color: gpui::black(),
            offset: point(px(4.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
            inset: false,
        };
        let Some(raster) = raster(&square, &square.map(|(x, y)| (x + 4.0, y)), &shadow, 1.0) else {
            panic!("the shadow has a raster");
        };
        let alpha = |x: f32, y: f32| {
            let column = (x * raster.scale) as i32 - raster.left;
            let row = (y * raster.scale) as i32 - raster.top;
            raster.pixels[(row * raster.width + column) as usize][3]
        };
        assert!(alpha(5.5, 5.5) < 1e-6, "under the box");
        assert!((alpha(12.5, 5.5) - 1.0).abs() < 1e-3, "beside it");
        assert!(alpha(14.5, 5.5) < 1e-6, "past the shadow");
    }
}
