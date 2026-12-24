//! The antialiased edge of a `clipShape` (CSS Masking 1 §5.1). Chrome clips a box by the
//! share of each pixel inside the clip shape; the row clip of [`super::clip_path`] keeps or
//! drops whole pixels. A box whose subtree the CPU group draws is clipped here instead: the
//! group's raster is multiplied by the coverage of every clip area.
//!
//! Measured in Chrome: `clip-path: padding-box` on a box with a 2px border and a 10px
//! radius antialiases the 8px inner corner, where the row clip keeps or drops whole pixels.

use super::{
    clip_path::Area,
    rounded_rows::{RoundedRows, point_at},
};
use crate::raster::Raster;
use gpui::{Pixels, Point};

/// The CPU-group effect name a clip shape is drawn under.
pub(super) const PROPERTY: &str = "clipShape";

/// Multiplies `raster` by the coverage of every area, moved by `-offset`.
pub(super) fn apply(raster: &mut Raster, areas: &[Area], offset: Point<Pixels>) {
    let areas: Vec<Area> = areas.iter().map(|area| moved(area, offset)).collect();
    let covers: Vec<Cover<'_>> = areas.iter().map(Cover::of).collect();
    weigh(raster, |at, side| {
        covers.iter().map(|cover| cover.share(at, side)).product()
    });
}

/// Keeps the part of `raster` inside `area` and outside `hole`, which lies inside it.
pub(super) fn ring(raster: &mut Raster, area: &Area, hole: Option<&Area>, offset: Point<Pixels>) {
    let area = moved(area, offset);
    let hole = hole.map(|hole| moved(hole, offset));
    let (area, hole) = (Cover::of(&area), hole.as_ref().map(Cover::of));
    weigh(raster, |at, side| {
        let hole = hole.as_ref().map_or(0.0, |hole| hole.share(at, side));
        (area.share(at, side) - hole).max(0.0)
    });
}

/// Keeps the part of `raster` outside `area`.
pub(super) fn cut(raster: &mut Raster, area: &Area, offset: Point<Pixels>) {
    let area = moved(area, offset);
    let cover = Cover::of(&area);
    weigh(raster, |at, side| 1.0 - cover.share(at, side));
}

/// Replaces the part of `out` inside `area` by `source`, which lies on the same pixels.
pub(super) fn mix_into(out: &mut Raster, source: &Raster, area: &Area, offset: Point<Pixels>) {
    let area = moved(area, offset);
    let cover = Cover::of(&area);
    for (index, pixel) in source.pixels.iter().enumerate() {
        let (at, side) = square(source, index as i32);
        let row = source.top + index as i32 / source.width - out.top;
        let column = source.left + index as i32 % source.width - out.left;
        if (0..out.height).contains(&row) && (0..out.width).contains(&column) {
            let target = &mut out.pixels[(row * out.width + column) as usize];
            crate::raster::mix(target, *pixel, cover.share(at, side) as f32);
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

/// An area ready to be asked about one pixel after another.
enum Cover<'a> {
    Rounded(Box<RoundedRows>),
    Shape {
        contours: &'a [Vec<(f64, f64)>],
        even_odd: bool,
    },
}

impl<'a> Cover<'a> {
    fn of(area: &'a Area) -> Self {
        match area {
            Area::Rounded(rect, radii) => Self::Rounded(Box::new(RoundedRows::new(*rect, *radii))),
            Area::Shape { contours, even_odd } => Self::Shape {
                contours,
                even_odd: *even_odd,
            },
        }
    }

    /// The share of the pixel square at `(x, y)` with side `side` inside the area: 4×4 samples,
    /// refined to 16×16 where they disagree.
    fn share(&self, at: (f64, f64), side: f64) -> f64 {
        match self {
            Self::Rounded(rows) => rows.share(at, side),
            Self::Shape { contours, even_odd } => {
                let coarse = sampled(contours, *even_odd, at, side, 4);
                if coarse == 0.0 || coarse == 1.0 {
                    return coarse;
                }
                sampled(contours, *even_odd, at, side, 16)
            }
        }
    }
}

fn sampled(
    contours: &[Vec<(f64, f64)>],
    even_odd: bool,
    (x, y): (f64, f64),
    side: f64,
    count: usize,
) -> f64 {
    let step = side / count as f64;
    let inside = (0..count)
        .flat_map(|row| (0..count).map(move |column| (row, column)))
        .filter(|&(row, column)| {
            let (x, y) = (point_at(x, step, column), point_at(y, step, row));
            in_shape(contours, even_odd, x, y)
        })
        .count();
    inside as f64 / (count * count) as f64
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
    use crate::shared::radii::{EllipticalRadii, EllipticalRadius};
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
        let share = Cover::of(&area).share((6.0, 2.0), 1.0);
        assert!((share - 0.191).abs() < 0.01, "{share}");
        assert_eq!(Cover::of(&area).share((40.0, 20.0), 1.0), 1.0);
        assert_eq!(Cover::of(&area).share((1.0, 20.0), 1.0), 0.0);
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
        assert_eq!(Cover::of(&half).share((10.0, 1.0), 1.0), 0.5);
    }
}
