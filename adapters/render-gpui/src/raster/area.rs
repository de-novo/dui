//! Where a raster's device pixels lie in the coordinates painted into it, and how much of
//! each pixel an area covers.
//!
//! Chrome snaps the edges of a box to whole pixels in the box's own coordinates and then
//! applies the transform around it, so what a transform moves by part of a pixel or scales
//! gets antialiased edges (measured: boxes under `translate(10.3px, 5.4px)`). A raster does
//! the same: its edges are snapped before [`Place`] moves and scales them.

use super::{Pixel, Raster};
use crate::shared::{self, EllipticalRadii, RoundedRows};
use gpui::{Bounds, Pixels, point, px, size};

/// Edges closer than this to a whole pixel are on it: no color can show the difference.
pub(super) const WHOLE: f64 = 1.0 / 128.0;

/// The device pixels of a raster relative to the coordinates painted into it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    /// The device position of the origin.
    pub(crate) x: f64,
    pub(crate) y: f64,
    /// The device pixels one pixel of the grid the edges are snapped to takes.
    pub(crate) zoom: f64,
}

impl Default for Place {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
        }
    }
}

/// A rounded area in device pixels: left, top, right and bottom.
pub(crate) struct Shape {
    edges: [f64; 4],
    /// The area in painted coordinates with its edges snapped, for the corners.
    rounded: RoundedRows,
    /// How far the corners reach from the left, top, right and bottom edges.
    corners: [f64; 4],
}

/// The share of the device pixel at `at` between two device positions.
fn between(at: i32, (start, end): (f64, f64)) -> f64 {
    let at = f64::from(at);
    ((at + 1.0).min(end) - at.max(start)).clamp(0.0, 1.0)
}

impl Shape {
    /// The device pixels the area touches: the first and one past the last of each axis.
    pub(crate) fn touched(&self) -> [i32; 4] {
        let [left, top, right, bottom] = self.edges;
        [
            left.floor() as i32,
            top.floor() as i32,
            right.ceil() as i32,
            bottom.ceil() as i32,
        ]
    }

    /// The share of the device pixel in this column and row that lies in the area.
    pub(crate) fn share(&self, raster: &Raster, column: i32, row: i32) -> f64 {
        let [left, top, right, bottom] = self.edges;
        let straight = between(column, (left, right)) * between(row, (top, bottom));
        if straight <= 0.0 {
            return 0.0;
        }
        let (x, y) = (f64::from(column), f64::from(row));
        let [from_left, from_top, from_right, from_bottom] = self.corners;
        let beside = x < left + from_left || x + 1.0 > right - from_right;
        let ended = y < top + from_top || y + 1.0 > bottom - from_bottom;
        if !(beside && ended) {
            return straight;
        }
        let side = 1.0 / f64::from(raster.scale);
        let at = ((x - raster.place.x) * side, (y - raster.place.y) * side);
        self.rounded.share(at, side)
    }
}

impl Raster {
    /// An empty raster over `area` on the device pixels of this one.
    pub(crate) fn sibling(&self, area: Bounds<Pixels>) -> Option<Self> {
        Self::placed(area, self.scale, self.place)
    }

    /// The device position of a painted coordinate on each axis.
    pub(crate) fn device(&self, x: f32, y: f32) -> (f64, f64) {
        let scale = f64::from(self.scale);
        (
            f64::from(x) * scale + self.place.x,
            f64::from(y) * scale + self.place.y,
        )
    }

    /// The painted coordinate of a device position.
    pub(crate) fn painted(&self, x: f64, y: f64) -> (f32, f32) {
        let scale = f64::from(self.scale);
        (
            ((x - self.place.x) / scale) as f32,
            ((y - self.place.y) / scale) as f32,
        )
    }

    /// The point at the centre of a pixel of the raster.
    pub(crate) fn centre(&self, column: i32, row: i32) -> (f32, f32) {
        self.painted(
            f64::from(self.left + column) + 0.5,
            f64::from(self.top + row) + 0.5,
        )
    }

    /// The pixel of the raster a painted point lies in.
    pub(crate) fn pixel_at(&self, x: f32, y: f32) -> Option<usize> {
        let (x, y) = self.device(x, y);
        let (column, row) = (x.floor() as i32 - self.left, y.floor() as i32 - self.top);
        (column >= 0 && row >= 0 && column < self.width && row < self.height)
            .then(|| (row * self.width + column) as usize)
    }

    pub(crate) fn bounds(&self) -> Bounds<Pixels> {
        let (left, top) = self.painted(f64::from(self.left), f64::from(self.top));
        Bounds {
            origin: point(px(left), px(top)),
            size: size(
                px(self.width as f32 / self.scale),
                px(self.height as f32 / self.scale),
            ),
        }
    }

    /// The device positions of an area's edges once they are snapped.
    pub(crate) fn edges(&self, area: Bounds<Pixels>) -> [f64; 4] {
        let snapped = |value: Pixels, origin: f64| {
            let grid = f64::from(self.scale) / self.place.zoom;
            let at = (f64::from(f32::from(value)) * grid).round() * self.place.zoom + origin;
            let whole = at.round();
            if (at - whole).abs() <= WHOLE {
                whole
            } else {
                at
            }
        };
        [
            snapped(area.left(), self.place.x),
            snapped(area.top(), self.place.y),
            snapped(area.right(), self.place.x),
            snapped(area.bottom(), self.place.y),
        ]
    }

    /// `area` with its edges snapped, in painted coordinates: where a browser puts a picture.
    pub(crate) fn snapped(&self, area: Bounds<Pixels>) -> Bounds<Pixels> {
        let [left, top, right, bottom] = self.edges(area);
        let (from, to) = (self.painted(left, top), self.painted(right, bottom));
        Bounds::from_corners(point(px(from.0), px(from.1)), point(px(to.0), px(to.1)))
    }

    /// `area` rounded by `radii`, for the share each pixel has in it.
    pub(crate) fn shape(&self, area: Bounds<Pixels>, radii: EllipticalRadii) -> Shape {
        let edges = self.edges(area);
        let [left, top, right, bottom] = edges;
        let from = self.painted(left, top);
        let to = self.painted(right, bottom);
        let scale = f64::from(self.scale);
        Shape {
            edges,
            rounded: RoundedRows::new(
                Bounds::from_corners(
                    point(px(from.0), px(from.1)),
                    point(px(to.0.max(from.0)), px(to.1.max(from.1))),
                ),
                radii,
            ),
            corners: shared::corner_reach(radii).map(|reach| f64::from(reach) * scale),
        }
    }

    /// Calls `paint` for each device pixel `area` rounded by `radii` touches, with a point of
    /// the area in it, its centre where that is inside, and the pixel's share in the area.
    pub(crate) fn for_each_in(
        &mut self,
        area: Bounds<Pixels>,
        radii: EllipticalRadii,
        mut paint: impl FnMut(&mut Pixel, (f32, f32), f32),
    ) {
        let shape = self.shape(area, radii);
        let [left, top, right, bottom] = shape.touched();
        let [min_x, min_y, max_x, max_y] = shape.edges;
        for row in top.max(self.top)..bottom.min(self.top + self.height) {
            for column in left.max(self.left)..right.min(self.left + self.width) {
                let share = shape.share(self, column, row) as f32;
                if share <= 0.0 {
                    continue;
                }
                let inside = |at: i32, (start, end): (f64, f64)| {
                    let centre = f64::from(at) + 0.5;
                    if centre < start || centre > end {
                        (start.max(f64::from(at)) + end.min(f64::from(at) + 1.0)) / 2.0
                    } else {
                        centre
                    }
                };
                let at = self.painted(inside(column, (min_x, max_x)), inside(row, (min_y, max_y)));
                let index = (row - self.top) * self.width + column - self.left;
                paint(&mut self.pixels[index as usize], at, share);
            }
        }
    }
}

/// Moves `pixel` toward `ink` by `share`.
pub(crate) fn mix(pixel: &mut Pixel, ink: Pixel, share: f32) {
    if share >= 1.0 {
        *pixel = ink;
        return;
    }
    for (value, ink) in pixel.iter_mut().zip(ink) {
        *value += (ink - *value) * share;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(x), px(y)),
            size: size(px(width), px(height)),
        }
    }

    /// The alpha of the first `count` pixels of a row once `rect` is filled.
    fn row(place: Place, scale: f32, rect: Bounds<Pixels>, (row, count): (i32, usize)) -> Vec<f32> {
        let mut out = Raster::placed(area(0.0, 0.0, 12.0, 6.0), scale, place).expect("raster");
        out.for_each_in(rect, EllipticalRadii::default(), |pixel, _, share| {
            mix(pixel, [1.0; 4], share);
        });
        let start = (row * out.width) as usize;
        out.pixels[start..start + count]
            .iter()
            .map(|pixel| (pixel[3] * 100.0).round() / 100.0)
            .collect()
    }

    #[test]
    fn edges_snap_in_the_boxs_own_pixels_and_then_move() {
        // A box from 1.4 to 3.4 lies on the pixels 1 and 2.
        let rect = area(1.4, 0.0, 2.0, 2.0);
        assert_eq!(
            row(Place::default(), 1.0, rect, (0, 4)),
            [0.0, 1.0, 1.0, 0.0]
        );
        // Moved by 0.3 it covers a part of the first and of the one after its last.
        let moved = Place {
            x: 0.3,
            ..Place::default()
        };
        assert_eq!(row(moved, 1.0, rect, (0, 4)), [0.0, 0.7, 1.0, 0.3]);
        // Under a scale of 1.5 its edges are at 1.5 and 4.5, not at 2.1 and 5.1.
        let scaled = Place {
            zoom: 1.5,
            ..Place::default()
        };
        assert_eq!(
            row(scaled, 1.5, rect, (0, 6)),
            [0.0, 0.5, 1.0, 1.0, 0.5, 0.0]
        );
    }

    #[test]
    fn a_painted_point_finds_its_pixel_and_back() {
        let place = Place {
            x: 2.25,
            y: 0.5,
            zoom: 1.0,
        };
        let raster = Raster::placed(area(1.0, 1.0, 5.0, 5.0), 2.0, place).expect("raster");
        let (x, y) = raster.centre(3, 2);
        assert_eq!(raster.pixel_at(x, y), Some((2 * raster.width + 3) as usize));
        assert_eq!(raster.pixel_at(-10.0, 0.0), None);
        // The noise of `f32` lengths does not add a pixel.
        let noisy = Raster::new(area(1.0009, 0.0, 4.0, 1.0), 1.0).expect("raster");
        assert_eq!((noisy.left, noisy.width), (1, 4));
    }
}
