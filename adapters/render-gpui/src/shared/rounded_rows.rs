//! How much of each pixel lies inside a rounded rectangle, for pixels taken row by row.
//!
//! A pixel counts 4×4 points, and 16×16 where those disagree. The corners take time to measure,
//! continuous ones most of all, and they only depend on how far down a point is. So the lines
//! of points of the last row of pixels are kept for the next pixel of that row.

use super::{
    radii::{EllipticalRadii, corner_inset},
    style_values::Rect,
};
use std::{cell::RefCell, ops::RangeInclusive};

/// The points along a side of a pixel at first, and where those disagree.
const COARSE: usize = 4;
const FINE: usize = 16;

type Lines<const N: usize> = [RangeInclusive<f64>; N];

/// The lines of points of one row of pixels.
struct Row {
    top: f64,
    side: f64,
    coarse: Lines<COARSE>,
    fine: Option<Lines<FINE>>,
}

/// A rectangle with rounded corners, corner shapes included.
pub(crate) struct RoundedRows {
    rect: Rect,
    radii: EllipticalRadii,
    last: RefCell<Option<Row>>,
}

impl RoundedRows {
    pub(crate) fn new(rect: Rect, radii: EllipticalRadii) -> Self {
        Self {
            rect,
            radii,
            last: RefCell::new(None),
        }
    }

    /// The share of the pixel square at `(x, y)` with side `side` inside the rectangle.
    pub(crate) fn share(&self, (x, y): (f64, f64), side: f64) -> f64 {
        let mut last = self.last.borrow_mut();
        let known = last.take().filter(|row| row.top == y && row.side == side);
        let row = last.insert(known.unwrap_or_else(|| Row {
            top: y,
            side,
            coarse: self.lines(y, side),
            fine: None,
        }));
        let coarse = inside(&row.coarse, x, side);
        if coarse == 0.0 || coarse == 1.0 {
            return coarse;
        }
        let fine = row.fine.get_or_insert_with(|| self.lines(y, side));
        inside(fine, x, side)
    }

    fn lines<const N: usize>(&self, top: f64, side: f64) -> Lines<N> {
        std::array::from_fn(|index| self.line(point_at(top, side / N as f64, index)))
    }

    /// The part of the horizontal line at `y` inside the rectangle.
    fn line(&self, y: f64) -> RangeInclusive<f64> {
        let (rect, radii) = (self.rect, self.radii);
        let [left, top, right, bottom] =
            [rect.left(), rect.top(), rect.right(), rect.bottom()].map(|v| f64::from(f32::from(v)));
        if y < top || y > bottom {
            return f64::INFINITY..=f64::NEG_INFINITY;
        }
        let (from_top, from_bottom) = ((y - top) as f32, (bottom - y) as f32);
        let start = corner_inset(radii.top_left, from_top)
            .max(corner_inset(radii.bottom_left, from_bottom));
        let end = corner_inset(radii.top_right, from_top)
            .max(corner_inset(radii.bottom_right, from_bottom));
        left + f64::from(start)..=right - f64::from(end)
    }
}

/// The middle of the step `index` from `start` on.
pub(super) fn point_at(start: f64, step: f64, index: usize) -> f64 {
    start + (index as f64 + 0.5) * step
}

/// The share of the points of a pixel at `x` that lie inside the lines.
fn inside<const N: usize>(lines: &Lines<N>, x: f64, side: f64) -> f64 {
    let points: [f64; N] = std::array::from_fn(|index| point_at(x, side / N as f64, index));
    let count: usize = lines
        .iter()
        .map(|line| points.iter().filter(|x| line.contains(x)).count())
        .sum();
    count as f64 / (N * N) as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::radii::EllipticalRadius;
    use gpui::{Bounds, point, px};

    #[test]
    fn a_kept_row_answers_only_for_its_own_pixels() {
        let corner = EllipticalRadius {
            horizontal: 20.0,
            vertical: 14.0,
            ..Default::default()
        };
        let radii = EllipticalRadii {
            top_left: corner,
            bottom_right: corner,
            ..Default::default()
        };
        let rect = Bounds::from_corners(point(px(1.5), px(2.0)), point(px(61.0), px(40.25)));
        let kept = RoundedRows::new(rect, radii);
        let shares = |rows: &dyn Fn((f64, f64), f64) -> f64| -> Vec<f64> {
            // Two sizes of pixels, and each row again after another one.
            [(3, 1.0), (4, 1.0), (3, 1.0), (3, 0.5), (39, 1.0), (4, 1.0)]
                .into_iter()
                .flat_map(|(row, side)| {
                    (0..62).map(move |column| ((f64::from(column), f64::from(row)), side))
                })
                .map(|(at, side)| rows(at, side))
                .collect()
        };
        let fresh = shares(&|at, side| RoundedRows::new(rect, radii).share(at, side));
        assert_eq!(shares(&|at, side| kept.share(at, side)), fresh);
        assert!(fresh.iter().any(|share| (0.1..0.9).contains(share)));
    }
}
