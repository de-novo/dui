//! A box whose transform projects its plane (CSS Transforms 2 perspective) is drawn the way
//! a compositor draws a 3D-transformed layer: its subtree is rasterized flat at the device
//! scale, then that one image is resampled through the projection.
//!
//! Measured in Chrome with half-pixel lines, which show only in a layer of two texels per CSS
//! pixel or more: the layer is rasterized at a whole number of texels per CSS pixel, the
//! nearest to how much the projection stretches the plane, and sampled bilinearly at each
//! device pixel's centre. The stretch is taken at the centres of the layer's corner pixels:
//! at `(x, y)` on the layer, shown at `(X, Y)`, it is the larger of `|∂X/∂x| + |∂X/∂y|` and
//! `|∂Y/∂x| + |∂Y/∂y|`. Boxes of 40×40, 80×40, 40×80, 120×40 and 40×120 turned by 20°, 50° and
//! 75° all go from one texel to two where that is 1.50.
//!
//! A turn around an axis in the plane makes such a layer without perspective too. A plane that
//! is only magnified, such as by `translateZ`, keeps the per-shape path, which already draws it
//! at the magnified scale.

use crate::warp_raster::{self, Sampling};
use dui_layout::{
    BoxNode,
    transform::{BoxTransform, Homography},
};

/// The CPU-group effect name a projected layer is reported under.
pub(super) const PROPERTY: &str = "transform";

/// Whether the box's own transform makes its plane projective or turns it out of the plane
/// of the page, and it draws as one layer: a box that shares its 3D rendering context with planes inside it is sorted by depth
/// plane by plane instead.
pub(super) fn applies(node: &BoxNode) -> bool {
    node.transform.as_ref().is_some_and(|transform| {
        !transform.shares_depth && (projective(&transform.page) || leaves_plane(transform))
    }) && !crate::transform::holds_planes(node)
}

/// The texels per CSS pixel the box's layer is rasterized at, before the device scale.
pub(super) fn raster_scale(node: &BoxNode) -> f32 {
    let Some(transform) = node.transform.as_ref().filter(|_| applies(node)) else {
        return 1.0;
    };
    whole_scale(&transform.page, (node.x, node.y, node.width, node.height))
}

/// The nearest whole number to the largest stretch of the plane at the centres of the corner
/// pixels of `rect`, at least 1. A plane that passes the viewer has no largest stretch.
fn whole_scale(page: &Homography, (x, y, width, height): (f64, f64, f64, f64)) -> f32 {
    let inset = |start: f64, size: f64| {
        let half = (size / 2.0).min(0.5);
        [start + half, start + size - half]
    };
    let mut largest: f64 = 1.0;
    for px in inset(x, width) {
        for py in inset(y, height) {
            let [across, down, w] = page.map(|row| row[0] * px + row[1] * py + row[2]);
            if w <= 0.0 {
                // The plane passes the viewer, and is stretched without bound there.
                return f32::INFINITY;
            } else {
                // How far the shown point moves along one axis of the page for a step along
                // each axis of the layer.
                let moved = |row: [f64; 3], at: f64| {
                    let step = |k: usize| ((row[k] - at / w * page[2][k]) / w).abs();
                    step(0) + step(1)
                };
                largest = largest
                    .max(moved(page[0], across))
                    .max(moved(page[1], down));
            }
        }
    }
    largest.round().max(1.0) as f32
}

/// How the box's group raster is resampled through its paint transform, in a `viewport`
/// of that width and height.
pub(super) fn sampling(node: &BoxNode, viewport: (f64, f64)) -> Sampling {
    match node.transform.as_ref().filter(|_| applies(node)) {
        Some(transform)
            if cropped(
                &transform.page,
                (node.x, node.y, node.width, node.height),
                viewport,
            ) =>
        {
            Sampling::Aliased
        }
        Some(_) => Sampling::Composited,
        None => Sampling::Supersampled,
    }
}

/// Whether the viewport crops the part of the layer `rect` that it shows to a smaller
/// rectangle of whole layer pixels. Measured in Chrome: a 90px card turned by
/// `rotateY(50deg)` under `perspective: 120px` is drawn without edge antialiasing when
/// its near edge passes the viewport's left side (`perspective-origin` 50% or 100%), and
/// with it when only a corner passes the top, because the viewport's top maps to a
/// slanted line of the card that leaves its whole rectangle in view.
fn cropped(page: &Homography, rect: (f64, f64, f64, f64), (width, height): (f64, f64)) -> bool {
    let [x_row, y_row, w_row] = *page;
    let edge = |row: [f64; 3], limit: f64| [0, 1, 2].map(|k| limit * w_row[k] - row[k]);
    let mut shown = warp_raster::in_front(page, &warp_raster::corners(rect));
    // On the page, 0 ≤ x ≤ width and 0 ≤ y ≤ height, as lines of the layer.
    for line in [x_row, edge(x_row, width), y_row, edge(y_row, height)] {
        shown = warp_raster::cut(&shown, line);
    }
    let Some((left, top, right, bottom)) = warp_raster::bounds_of(&shown) else {
        return false;
    };
    let (x, y, w, h) = rect;
    (left - x).floor() > 0.0
        || (top - y).floor() > 0.0
        || (x + w - right).floor() > 0.0
        || (y + h - bottom).floor() > 0.0
}

/// Whether the box's own transform turns it around an axis in its plane. Without perspective
/// that only squeezes it, and Chrome still draws it as a layer.
fn leaves_plane(transform: &BoxTransform) -> bool {
    transform.local[2][0].abs() > 1e-12 || transform.local[2][1].abs() > 1e-12
}

/// Whether a page homography divides by a depth that varies across the plane.
fn projective(page: &Homography) -> bool {
    page[2][0].abs() > 1e-12 || page[2][1].abs() > 1e-12
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page map of a 90×60 card at the origin turned by `rotateY(50deg)` around its
    /// centre, under its parent's `perspective: 120px` with the origin at `(x, 60)`.
    fn card(origin_x: f64) -> Homography {
        let (c, s) = (50f64.to_radians().cos(), 50f64.to_radians().sin() / 120.0);
        [
            [c + origin_x * s, 0.0, 45.0 - 45.0 * c - 45.0 * origin_x * s],
            [60.0 * s, 1.0, -45.0 * 60.0 * s],
            [s, 0.0, 1.0 - 45.0 * s],
        ]
    }

    #[test]
    fn a_layer_cropped_by_the_viewport_loses_its_edge_antialiasing() {
        // Chrome, at 390×844: with `perspective-origin` 50% or 100% the near edge passes
        // the left side, and no edge is antialiased; at 0% and -40px every edge is.
        let viewport = (390.0, 844.0);
        let rect = (0.0, 0.0, 90.0, 60.0);
        assert!(cropped(&card(80.0), rect, viewport));
        assert!(cropped(&card(160.0), rect, viewport));
        // The top-left corner passes the top at 0%, but the top of the card still shows.
        assert!(!cropped(&card(0.0), rect, viewport));
        assert!(!cropped(&card(-40.0), rect, viewport));
    }

    #[test]
    fn only_a_varying_depth_makes_a_plane_projective() {
        let turned = [[0.9, 0.0, 2.0], [0.0, 1.0, 0.0], [0.003, 0.0, 1.0]];
        let magnified = [[2.0, 0.0, -70.0], [0.0, 2.0, -70.0], [0.0, 0.0, 1.0]];
        assert!(projective(&turned));
        assert!(!projective(&magnified));
    }

    /// The page map of a box at the origin turned by `rotateY(degrees)` around its centre
    /// under `perspective` around the same centre.
    fn turned((width, height): (f64, f64), perspective: f64, degrees: f64) -> Homography {
        let (c, s) = (degrees.to_radians().cos(), degrees.to_radians().sin());
        let centre = [width / 2.0, height / 2.0];
        // w = 1 + (x − centre)·s / perspective
        let w = [s / perspective, 0.0, 1.0 - centre[0] * s / perspective];
        let around = |row: [f64; 3], at: f64| [0, 1, 2].map(|k| row[k] + at * w[k]);
        [
            around([c, 0.0, -c * centre[0]], centre[0]),
            around([0.0, 1.0, -centre[1]], centre[1]),
            w,
        ]
    }

    #[test]
    fn the_raster_scale_is_the_nearest_whole_number_to_the_largest_magnification() {
        // Chrome: (box, perspective, rotateY) → texels per CSS pixel.
        for (size, perspective, degrees, scale) in [
            (40.0, 80.0, 48.0, 1.0),
            (40.0, 80.0, 50.0, 2.0),
            (40.0, 40.0, 48.6, 2.0),
            (40.0, 40.0, 50.0, 3.0),
            (40.0, 30.0, 41.8, 3.0),
            (40.0, 30.0, 47.0, 4.0),
            (20.0, 40.0, 50.0, 1.0),
            (20.0, 40.0, 51.5, 2.0),
            (80.0, 160.0, 48.6, 2.0),
            (40.0, 100.0, 60.0, 1.0),
        ] {
            let page = turned((size, size), perspective, degrees);
            let got = whole_scale(&page, (0.0, 0.0, size, size));
            assert_eq!(got, scale, "{size} {perspective} {degrees}");
        }
    }

    #[test]
    fn a_wide_box_is_rasterized_coarser_and_a_tall_one_finer_than_a_square_one() {
        // Chrome: the share of the distance that the near edge comes closer where the layer
        // goes from one texel per CSS pixel to two.
        for (width, height, degrees, share) in [
            (40.0, 40.0, 50.0, 0.1884),
            (80.0, 40.0, 50.0, 0.2363),
            (80.0, 40.0, 20.0, 0.2111),
            (40.0, 80.0, 50.0, 0.1338),
            (120.0, 40.0, 75.0, 0.2598),
            (120.0, 40.0, 20.0, 0.2102),
            (40.0, 120.0, 20.0, 0.1044),
        ] {
            let scale = |share: f64| {
                let distance = f64::to_radians(degrees).sin() * width / 2.0 / share;
                let page = turned((width, height), distance, degrees);
                whole_scale(&page, (0.0, 0.0, width, height))
            };
            let near = [scale(share - 0.002), scale(share + 0.002)];
            assert_eq!(near, [1.0, 2.0], "{width}x{height} {degrees}");
        }
    }
}
