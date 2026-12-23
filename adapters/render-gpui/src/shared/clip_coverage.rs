//! The antialiased edge of a `clipShape` (CSS Masking 1 §5.1). Chrome clips a box by the
//! share of each pixel inside the clip shape; the row clip of [`super::clip_path`] keeps or
//! drops whole pixels. A box whose subtree the CPU group draws is clipped here instead: the
//! group's raster is multiplied by the coverage of every clip area.
//!
//! Measured in Chrome: `clip-path: padding-box` on a box with a 2px border and a 10px
//! radius antialiases the 8px inner corner, where the row clip keeps or drops whole pixels.

use super::{
    clip_path::Area,
    radii::{EllipticalRadii, corner_inset},
};
use crate::raster::Raster;
use gpui::{Pixels, Point};
use std::ops::RangeInclusive;

/// The CPU-group effect name a clip shape is drawn under.
pub(super) const PROPERTY: &str = "clipShape";

/// Multiplies `raster` by the coverage of every area, moved by `-offset`.
pub(super) fn apply(raster: &mut Raster, areas: &[Area], offset: Point<Pixels>) {
    let areas: Vec<Area> = areas.iter().map(|area| moved(area, offset)).collect();
    weigh(raster, |at, side| {
        areas.iter().map(|area| covered(area, at, side)).product()
    });
}

/// Keeps the part of `raster` inside `area` and outside `hole`, which lies inside it.
pub(super) fn ring(raster: &mut Raster, area: &Area, hole: Option<&Area>, offset: Point<Pixels>) {
    let area = moved(area, offset);
    let hole = hole.map(|hole| moved(hole, offset));
    weigh(raster, |at, side| {
        let hole = hole.as_ref().map_or(0.0, |hole| covered(hole, at, side));
        (covered(&area, at, side) - hole).max(0.0)
    });
}

/// Keeps the part of `raster` outside `area`.
pub(super) fn cut(raster: &mut Raster, area: &Area, offset: Point<Pixels>) {
    let area = moved(area, offset);
    weigh(raster, |at, side| 1.0 - covered(&area, at, side));
}

/// Replaces the part of `out` inside `area` by `source`, which lies on the same pixels.
pub(super) fn mix_into(out: &mut Raster, source: &Raster, area: &Area, offset: Point<Pixels>) {
    let area = moved(area, offset);
    for (index, pixel) in source.pixels.iter().enumerate() {
        let (at, side) = square(source, index as i32);
        let row = source.top + index as i32 / source.width - out.top;
        let column = source.left + index as i32 % source.width - out.left;
        if (0..out.height).contains(&row) && (0..out.width).contains(&column) {
            let target = &mut out.pixels[(row * out.width + column) as usize];
            crate::raster::mix(target, *pixel, covered(&area, at, side) as f32);
        }
    }
}

/// The corner and the side of a pixel of `raster`, in the coordinates it is painted in.
fn square(raster: &Raster, index: i32) -> ((f64, f64), f64) {
    let side = 1.0 / f64::from(raster.scale);
    let x = f64::from(raster.left + index % raster.width) - raster.place.x;
    let y = f64::from(raster.top + index / raster.width) - raster.place.y;
    ((x * side, y * side), side)
}

/// Multiplies every pixel by its share, which `share` tells for the square at a place with a
/// side.
fn weigh(raster: &mut Raster, share: impl Fn((f64, f64), f64) -> f64) {
    for index in 0..raster.pixels.len() {
        let (at, side) = square(raster, index as i32);
        let share = share(at, side) as f32;
        raster.pixels[index] = raster.pixels[index].map(|value| value * share);
    }
}

/// `area` moved by `-offset`.
fn moved(area: &Area, offset: Point<Pixels>) -> Area {
    let (dx, dy) = (
        f64::from(f32::from(offset.x)),
        f64::from(f32::from(offset.y)),
    );
    match area {
        Area::Rounded(rect, radii) => Area::Rounded(
            *rect - gpui::point(gpui::px(dx as f32), gpui::px(dy as f32)),
            *radii,
        ),
        Area::Shape { contours, even_odd } => Area::Shape {
            contours: contours
                .iter()
                .map(|contour| contour.iter().map(|&(x, y)| (x - dx, y - dy)).collect())
                .collect(),
            even_odd: *even_odd,
        },
    }
}

/// The share of the pixel square at `(x, y)` with side `side` inside a rounded rectangle.
pub(crate) fn rounded_share(
    (rect, radii): (super::style_values::Rect, EllipticalRadii),
    (x, y): (f64, f64),
    side: f64,
) -> f64 {
    covered(&Area::Rounded(rect, radii), (x, y), side)
}

/// The share of the pixel square at `(x, y)` with side `side` inside `area`: 4×4 samples,
/// refined to 16×16 where they disagree.
fn covered(area: &Area, (x, y): (f64, f64), side: f64) -> f64 {
    let coarse = sampled(area, (x, y), side, 4);
    if coarse == 0.0 || coarse == 1.0 {
        return coarse;
    }
    sampled(area, (x, y), side, 16)
}

fn sampled(area: &Area, (x, y): (f64, f64), side: f64, count: u32) -> f64 {
    let step = side / f64::from(count);
    let at = |start: f64, index: u32| start + (f64::from(index) + 0.5) * step;
    let mut inside = 0u32;
    for row in 0..count {
        let level = at(y, row);
        let columns = (0..count).map(|column| at(x, column));
        inside += match area {
            // The corners take time to measure, and all points of a row share them.
            Area::Rounded(rect, radii) => {
                let within = rounded_row(*rect, *radii, level);
                columns.filter(|x| within.contains(x)).count()
            }
            Area::Shape { contours, even_odd } => columns
                .filter(|&x| in_shape(contours, *even_odd, x, level))
                .count(),
        } as u32;
    }
    f64::from(inside) / f64::from(count * count)
}

/// The part of the horizontal line at `y` inside a rectangle rounded by `radii`, corner shapes
/// included.
fn rounded_row(
    rect: super::style_values::Rect,
    radii: EllipticalRadii,
    y: f64,
) -> RangeInclusive<f64> {
    let [left, top, right, bottom] =
        [rect.left(), rect.top(), rect.right(), rect.bottom()].map(|v| f64::from(f32::from(v)));
    if y < top || y > bottom {
        return f64::INFINITY..=f64::NEG_INFINITY;
    }
    let (from_top, from_bottom) = ((y - top) as f32, (bottom - y) as f32);
    let start =
        corner_inset(radii.top_left, from_top).max(corner_inset(radii.bottom_left, from_bottom));
    let end =
        corner_inset(radii.top_right, from_top).max(corner_inset(radii.bottom_right, from_bottom));
    left + f64::from(start)..=right - f64::from(end)
}

/// Whether a point is inside contours by the even-odd or the non-zero rule.
fn in_shape(contours: &[Vec<(f64, f64)>], even_odd: bool, x: f64, y: f64) -> bool {
    let mut winding = 0;
    for contour in contours {
        for (a, b) in contour.iter().zip(contour.iter().cycle().skip(1)) {
            if (a.1 <= y) != (b.1 <= y) {
                let crossing = a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0);
                if crossing > x {
                    winding += if a.1 <= y { 1 } else { -1 };
                }
            }
        }
    }
    if even_odd {
        winding % 2 != 0
    } else {
        winding != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::radii::EllipticalRadius;
    use gpui::{Bounds, point, px};

    fn round(radius: f32) -> EllipticalRadii {
        let corner = EllipticalRadius {
            horizontal: radius,
            vertical: radius,
            ..Default::default()
        };
        EllipticalRadii {
            top_left: corner,
            top_right: corner,
            bottom_right: corner,
            bottom_left: corner,
        }
    }

    #[test]
    fn a_rounded_clip_covers_its_corner_pixels_by_their_area() {
        // 19.1% of pixel (6, 2) lies inside the 8px corner of a box at (2, 2).
        let area = Area::Rounded(
            Bounds::from_corners(point(px(2.), px(2.)), point(px(82.), px(52.))),
            round(8.0),
        );
        let share = covered(&area, (6.0, 2.0), 1.0);
        assert!((share - 0.191).abs() < 0.01, "{share}");
        assert_eq!(covered(&area, (40.0, 20.0), 1.0), 1.0);
        assert_eq!(covered(&area, (1.0, 20.0), 1.0), 0.0);
    }

    #[test]
    fn shapes_follow_their_fill_rule() {
        let square = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        let inner = vec![(2.0, 2.0), (8.0, 2.0), (8.0, 8.0), (2.0, 8.0)];
        let contours = vec![square, inner];
        assert!(!in_shape(&contours, true, 5.0, 5.0));
        assert!(in_shape(&contours, false, 5.0, 5.0));
        assert!(in_shape(&contours, true, 1.0, 5.0));
        let half = Area::Shape {
            contours: vec![vec![(0.0, 0.0), (10.5, 0.0), (10.5, 4.0), (0.0, 4.0)]],
            even_odd: false,
        };
        assert_eq!(covered(&half, (10.0, 1.0), 1.0), 0.5);
    }
}
