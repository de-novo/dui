//! A box whose transform projects its plane (CSS Transforms 2 perspective) is drawn the way
//! a compositor draws a 3D-transformed layer: its subtree is rasterized flat at the device
//! scale, then that one image is resampled through the projection.
//!
//! Measured in Chrome, with 1px lines every 3px across 20px, 40px and 80px boxes turned by
//! `rotateY` under perspectives of 30px to 200px: the layer is rasterized at a whole number
//! of texels per CSS pixel, the nearest whole number to the largest `1 / w²` over the
//! centres of the layer's corner pixels (`w` is the projective divisor, 1 on the page
//! plane), and sampled bilinearly at each device pixel's centre. For example 1 for
//! `perspective: 80px; rotateY(48deg)` on a 40px box (1.4993), 2 at 50deg (1.5208), and
//! 3 for `perspective: 40px; rotateY(50deg)` (2.5476). Not yet matched: a box wider than
//! tall gets a lower scale in Chrome (1 for a 104×54 box under `perspective(200px)
//! rotateY(50deg)`, where this rule gives 2), and a taller one a higher. A plane that is only magnified,
//! such as `translateZ`, is not projective; it keeps the per-shape path, which already
//! draws it at the magnified scale.

use super::BoxNode;
use crate::warp_raster::{self, Sampling};
use dui_layout::transform::Homography;

/// The CPU-group effect name a projected layer is reported under.
pub(super) const PROPERTY: &str = "transform";

/// Whether the box's own transform makes its plane projective and it draws as one layer:
/// a box that shares its 3D rendering context with planes inside it is sorted by depth
/// plane by plane instead.
pub(super) fn applies(node: &BoxNode) -> bool {
    node.transform
        .as_ref()
        .is_some_and(|transform| !transform.shares_depth && projective(&transform.page))
        && !crate::transform::holds_planes(node)
}

/// The texels per CSS pixel the box's layer is rasterized at, before the device scale.
pub(super) fn raster_scale(node: &BoxNode) -> f32 {
    let Some(transform) = node.transform.as_ref().filter(|_| applies(node)) else {
        return 1.0;
    };
    whole_scale(&transform.page, (node.x, node.y, node.width, node.height))
}

/// The nearest whole number to the largest `1 / w²` over the centres of the corner pixels
/// of `rect`, at least 1.
fn whole_scale(page: &Homography, (x, y, width, height): (f64, f64, f64, f64)) -> f32 {
    let inset = |start: f64, size: f64| {
        let half = (size / 2.0).min(0.5);
        [start + half, start + size - half]
    };
    let mut largest: f64 = 1.0;
    for px in inset(x, width) {
        for py in inset(y, height) {
            let w = page[2][0] * px + page[2][1] * py + page[2][2];
            if w > 0.0 {
                largest = largest.max(1.0 / (w * w));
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

    /// The page map of a `size` box at the origin turned by `rotateY(degrees)` around its
    /// centre under `perspective` around the same centre.
    fn turned(size: f64, perspective: f64, degrees: f64) -> Homography {
        let (c, s) = (degrees.to_radians().cos(), degrees.to_radians().sin());
        let half = size / 2.0;
        // w = 1 + (x − half)·s / perspective; only the divisor row matters here.
        let row = [s / perspective, 0.0, 1.0 - half * s / perspective];
        [[c, 0.0, 0.0], [0.0, 1.0, 0.0], row]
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
            let page = turned(size, perspective, degrees);
            let got = whole_scale(&page, (0.0, 0.0, size, size));
            assert_eq!(got, scale, "{size} {perspective} {degrees}");
        }
    }
}
