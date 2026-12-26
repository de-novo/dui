//! If a transform maps each texel to exactly one device pixel, four
//! bilinear samples would blur interior edges, even on a half turn.
//! Keep the four coverage samples for clips, but take the color once.
use super::{Homography, Layer, Region, SAMPLES, Vertex, apply, sample};

pub(super) fn exact(layer: &Layer<'_>, matrix: &Homography, scale: f64) -> bool {
    let [[a, b, c], [d, e, f], [g, h, w]] = *matrix;
    if g != 0. || h != 0. || w != 1. || layer.width == 0 || layer.height == 0 {
        return false;
    }
    let (x, y, width, height) = layer.rect;
    let near = |n: f64| n.abs() < 1e-7;
    let whole = |n: f64| near(n - n.round());
    if !whole((a * x + b * y + c) * scale) || !whole((d * x + e * y + f) * scale) {
        return false;
    }
    // The two sides in screen pixels must follow distinct axes and
    // preserve their texel counts. Check full lengths to bound drift.
    let across = width * scale;
    let down = height * scale;
    let wide = |v: f64| near((v * across).abs() - f64::from(layer.width));
    let tall = |v: f64| near((v * down).abs() - f64::from(layer.height));
    (wide(a) && near(d * across) && near(b * down) && tall(e))
        || (wide(d) && near(a * across) && near(e * down) && tall(b))
}

pub(super) fn pixel(
    layer: &Layer<'_>,
    inverse: &Homography,
    region: &Region,
    (x, y): Vertex,
    scale: f64,
) -> [f64; 4] {
    let local = |(u, v): Vertex| apply(inverse, (x + u) / scale, (y + v) / scale);
    let Some((cx, cy)) = local((0.5, 0.5)) else {
        return [0.; 4];
    };
    let covered = SAMPLES
        .into_iter()
        .filter_map(local)
        .filter(|&(u, v)| region.contains(u, v))
        .count();
    sample(layer, cx, cy).map(|value| value * covered as f64 / SAMPLES.len() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::warp_raster::{Sampling, warp};
    #[test]
    fn whole_pixel_turns_keep_adjacent_texels_and_clip_coverage() {
        let layer = Layer {
            pixels: &[0, 0, 255, 255, 255, 0, 0, 255],
            width: 2,
            height: 1,
            rect: (0., 0., 1., 0.5),
            sampling: Sampling::Supersampled,
        };
        let mut turn = [[0., -1., 0.5], [1., 0., 0.], [0., 0., 1.]];
        assert!(exact(&layer, &turn, 2.));
        let region = Region {
            rounded: Some(((0., 0., 0.75, 0.5), [0.; 4])),
            ..Region::default()
        };
        let out = warp(&layer, &turn, &region, [0, 0, 1, 2], 2.).expect("turn");
        assert_eq!(out.pixels, [0, 0, 255, 255, 255, 0, 0, 128]);
        assert!(!exact(&layer, &turn, 1.));
        turn[1][2] = 0.25;
        assert!(!exact(&layer, &turn, 2.));
        turn[1][2] = 0.;
        turn[2][1] = 0.01;
        assert!(!exact(&layer, &turn, 2.));
    }
}
