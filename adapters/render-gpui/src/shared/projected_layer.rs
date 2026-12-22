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
use crate::warp_raster::Sampling;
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

/// How the box's group raster is resampled through its paint transform.
pub(super) fn sampling(node: &BoxNode) -> Sampling {
    if applies(node) {
        Sampling::Composited
    } else {
        Sampling::Supersampled
    }
}

/// Whether a page homography divides by a depth that varies across the plane.
fn projective(page: &Homography) -> bool {
    page[2][0].abs() > 1e-12 || page[2][1].abs() > 1e-12
}

#[cfg(test)]
mod tests {
    use super::*;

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
