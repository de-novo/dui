//! Coverage after the perspective divide. A rectangle parallel to the screen
//! can land between device pixels on both axes. At a corner the area inside
//! the rectangle is the product of the two overlaps. A path's edge samples
//! can instead give the corner the same coverage as a straight edge.

use dui_layout::transform::{Homography, affine};
use gpui::{Bounds, Hsla, Pixels, point, px};

#[derive(Clone, Copy)]
struct Band {
    start: f64,
    end: f64,
    share: f64,
}

/// Split a device interval at the first and last whole pixel boundaries.
/// A span inside one pixel contributes just once, even if neither end is whole.
fn bands(a: f64, b: f64) -> Option<[Band; 3]> {
    if !a.is_finite() || !b.is_finite() || a == b || (a.fract() == 0.0 && b.fract() == 0.0) {
        return None;
    }
    let (lo, hi) = (a.min(b), a.max(b));
    let first = lo.ceil();
    let last = first.max(hi.floor());
    Some(
        [(lo.floor(), first), (first, last), (last, hi.ceil())].map(|(start, end)| Band {
            start,
            end,
            share: (hi.min(end) - lo.max(start)).clamp(0.0, 1.0),
        }),
    )
}

/// Emit at most nine disjoint quads, only when a projected corner splits
/// a pixel on both axes. Otherwise the caller keeps the original path.
pub(super) fn fill(
    plane: &Homography,
    polygon: &[(f64, f64)],
    scale: f64,
    ink: Hsla,
    mut paint: impl FnMut(Bounds<Pixels>, Hsla),
) -> bool {
    let &[a, b, c, d] = polygon else {
        return false;
    };
    let horizontal = a.1 == b.1 && b.0 == c.0 && c.1 == d.1 && d.0 == a.0;
    let vertical = a.0 == b.0 && b.1 == c.1 && c.0 == d.0 && d.1 == a.1;
    if !(horizontal || vertical) || scale <= 0.0 || affine(plane).is_some() {
        return false;
    }
    let Some(columns) = bands(a.0 * scale, c.0 * scale) else {
        return false;
    };
    let Some(rows) = bands(a.1 * scale, c.1 * scale) else {
        return false;
    };
    let at = |v: f64| px((v / scale) as f32);
    for row in rows {
        for column in columns {
            let area = column.share * row.share;
            if area > 0.0 {
                let bounds = Bounds::from_corners(
                    point(at(column.start), at(row.start)),
                    point(at(column.end), at(row.end)),
                );
                paint(bounds, ink.opacity(area as f32));
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::fill;
    use crate::warp_raster::{Vertex, corners, map_all};
    use dui_layout::transform::{self as t, Homography};
    use gpui::{Bounds, Pixels, point, px, rgb};

    fn projection(x: f64, y: f64, depth: f64) -> Homography {
        let parent = t::around(&t::perspective(120.0), x, y, 0.0);
        t::plane(&t::multiply(&parent, &t::translation(4.0, 7.0, depth)))
    }

    fn painted(plane: &Homography, shown: &[Vertex], scale: f64) -> Vec<(Bounds<Pixels>, f32)> {
        let mut quads = Vec::new();
        let used = fill(plane, shown, scale, rgb(0x123456).into(), |bounds, ink| {
            quads.push((bounds, ink.a));
        });
        assert_eq!(used, !quads.is_empty());
        quads
    }

    #[test]
    fn alternate_origins_shift_only_their_axis_and_preserve_area() {
        // At a quarter of the viewer distance, the 9 by 6 box projects to 12 by 8.
        // An origin moved three units pulls the box one unit the other way.
        let rect = corners((0.0, 0.0, 9.0, 6.0));
        for (x, y, left, top) in [
            (0.0, 0.0, 5.0, 9.0),
            (6.0, 0.0, 3.0, 9.0),
            (3.0, 0.0, 4.0, 9.0),
            (0.0, 6.0, 5.0, 7.0),
            (0.0, 3.0, 5.0, 8.0),
        ] {
            let plane = projection(x, y, 30.0);
            let quads = painted(&plane, &map_all(&plane, &rect), 1.0);
            assert_eq!(quads.len(), 9);
            let xs = [left, left + 1.0, left + 12.0, left + 13.0];
            let ys = [top, top + 1.0, top + 8.0, top + 9.0];
            let mut area = 0.0;
            for ((bounds, alpha), ninths) in quads.iter().zip([4., 6., 2., 6., 9., 3., 2., 3., 1.])
            {
                assert!((alpha * 9.0 - ninths).abs() < 1e-5);
                area += f32::from(bounds.size.width) * f32::from(bounds.size.height) * alpha;
            }
            assert!((area - 96.0).abs() < 1e-4);
            for (index, (bounds, _)) in quads.iter().enumerate() {
                let (i, j) = (index % 3, index / 3);
                assert_eq!(bounds.origin, point(px(xs[i]), px(ys[j])));
                assert_eq!(bounds.bottom_right(), point(px(xs[i + 1]), px(ys[j + 1])));
            }
        }
    }

    #[test]
    fn omitted_depth_or_perspective_and_a_whole_axis_keep_the_path() {
        let flat = projection(0.0, 0.0, 0.0);
        assert_eq!(flat, projection(6.0, 3.0, 0.0));
        let rect = corners((0.25, 0.5, 9.0, 6.0));
        for plane in [flat, t::plane(&t::translation(4.0, 7.0, 30.0))] {
            assert!(painted(&plane, &map_all(&plane, &rect), 1.0).is_empty());
        }
        let plane = projection(0.0, 1.0, 30.0);
        let shown = map_all(&plane, &corners((0.0, 0.0, 9.0, 6.0)));
        assert_eq!((shown[0].1, shown[2].1), (9.0, 17.0));
        assert!(painted(&plane, &shown, 1.0).is_empty());
    }

    #[test]
    fn one_device_pixel_receives_the_source_alpha_once() {
        let plane = projection(0.0, 0.0, 30.0);
        let mut shown = corners((-0.375, 0.125, 0.25, 0.25));
        shown.reverse();
        shown.rotate_left(1);
        let ink = gpui::Hsla::from(rgb(0x123456)).opacity(0.5);
        let mut quads = Vec::new();
        assert!(fill(&plane, &shown, 2.0, ink, |bounds, color| {
            quads.push((bounds, color.a));
        }));
        let pixel = Bounds::from_corners(point(px(-0.5), px(0.0)), point(px(0.0), px(0.5)));
        assert_eq!(quads, [(pixel, 0.125)]);
    }

    #[test]
    fn a_skewed_or_clipped_outline_is_not_its_bounding_box() {
        let plane = projection(0.0, 0.0, 30.0);
        let mut shown = corners((0.25, 0.5, 3.0, 2.0));
        shown[1].0 += 0.25;
        assert!(painted(&plane, &shown, 1.0).is_empty());
        assert!(painted(&plane, &shown[..3], 1.0).is_empty());
    }
}
