//! A rasterized layer drawn through a projection the way a compositor draws it: the
//! layer's texture is sampled once, bilinearly, at each device pixel's centre.
//!
//! Measured in Chrome: a 1px line in a `rotateY(20deg…70deg)` layer under
//! `perspective: 100px` matches a centre bilinear sample of its raster, and the pixels
//! along the projected outline keep the exact share of their area inside it: a projected
//! vertical edge at x = 18.62 covers its pixel by 0.38, and the right edge of a turned
//! 94px card at x = 59.39 by 0.39.
//!
//! Not yet matched: Chrome draws some textured layers under a parent's `perspective`
//! without edge antialiasing (a 94px card turned by `rotateY(50deg)` under
//! `perspective: 120px` at the viewport's left edge); the condition is not known yet.

use super::{Homography, Layer, Region, Vertex, apply, corners, cut, in_front, map_all, sample};

/// The layer's projected outline in device pixels.
pub(super) fn outline(layer: &Layer<'_>, to_screen: &Homography, scale: f64) -> Vec<Vertex> {
    map_all(to_screen, &in_front(to_screen, &corners(layer.rect)))
        .into_iter()
        .map(|(x, y)| (x * scale, y * scale))
        .collect()
}

/// The premultiplied colour of the device pixel whose top-left corner is `(x, y)`.
pub(super) fn pixel(
    layer: &Layer<'_>,
    (from_screen, outline): (&Homography, &[Vertex]),
    region: &Region,
    (x, y): Vertex,
    scale: f64,
) -> [f64; 4] {
    let area = covered(outline, x, y);
    if area <= 0.0 {
        return [0.0; 4];
    }
    let Some((lx, ly)) = apply(from_screen, (x + 0.5) / scale, (y + 0.5) / scale) else {
        return [0.0; 4];
    };
    // A centre just outside the outline still samples the layer's edge texels, and is
    // inside the region when that edge is: the outline already gave the edge its share.
    let (left, top, width, height) = layer.rect;
    let (lx, ly) = (lx.clamp(left, left + width), ly.clamp(top, top + height));
    if !region.contains(lx, ly) {
        return [0.0; 4];
    }
    sample(layer, lx, ly).map(|value| value * area)
}

/// The share of the unit pixel at `(x, y)` that a convex polygon covers.
fn covered(polygon: &[Vertex], x: f64, y: f64) -> f64 {
    let mut part = polygon.to_vec();
    for line in [
        [1.0, 0.0, -x],
        [-1.0, 0.0, x + 1.0],
        [0.0, 1.0, -y],
        [0.0, -1.0, y + 1.0],
    ] {
        if part.is_empty() {
            return 0.0;
        }
        part = cut(&part, line);
    }
    let mut twice = 0.0;
    for (index, &(ax, ay)) in part.iter().enumerate() {
        let (bx, by) = part[(index + 1) % part.len()];
        twice += ax * by - bx * ay;
    }
    (twice / 2.0).abs().min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edge_covers_its_pixel_by_the_share_inside() {
        // Chrome: a projected edge at x = 18.62 leaves 0.38 of pixel 18 inside.
        let square = [(18.62, 0.0), (40.0, 0.0), (40.0, 10.0), (18.62, 10.0)];
        assert!((covered(&square, 18.0, 2.0) - 0.38).abs() < 1e-9);
        assert_eq!(covered(&square, 20.0, 2.0), 1.0);
        assert_eq!(covered(&square, 17.0, 2.0), 0.0);
    }

    #[test]
    fn a_line_in_a_turned_layer_is_sampled_at_the_pixel_centres() {
        // Chrome, a 1px black line at x = 12 in a 40px layer under rotateY(20deg) and
        // perspective 100px around (20, 20), at row 20: red 69 at x 12 and 189 at x 13.
        let mut pixels = [255u8, 255, 255, 255].repeat(40 * 40);
        for row in 0..40 {
            let index = (row * 40 + 12) * 4;
            pixels[index..index + 3].copy_from_slice(&[0, 0, 0]);
        }
        let layer = Layer {
            pixels: &pixels,
            width: 40,
            height: 40,
            rect: (0.0, 0.0, 40.0, 40.0),
            sampling: super::super::Sampling::Composited,
        };
        let (c, s) = (20f64.to_radians().cos(), 20f64.to_radians().sin());
        // x' = 20 + 100·(x−20)·c / (100 + (x−20)·s), as a homography of (x, y, 1).
        let to_screen: Homography = [
            [
                100.0 * c + 20.0 * s,
                0.0,
                20.0 * 100.0 - 2000.0 * c - 400.0 * s,
            ],
            [20.0 * s, 100.0, 2000.0 - 400.0 * s - 2000.0],
            [s, 0.0, 100.0 - 20.0 * s],
        ];
        let to_screen = to_screen.map(|row| row.map(|v| v / (100.0 - 20.0 * s)));
        let from = super::super::invert(&to_screen).expect("invertible");
        let edge = outline(&layer, &to_screen, 1.0);
        let red = |x: f64| pixel(&layer, (&from, &edge), &Region::default(), (x, 20.0), 1.0)[2];
        assert!((red(12.0) - 69.0).abs() <= 2.0, "{}", red(12.0));
        assert!((red(13.0) - 189.0).abs() <= 2.0, "{}", red(13.0));
    }
}
