//! Bounded CPU rasters for paint that GPUI cannot transform itself.
//!
//! GPUI 0.3 draws images, glyphs and blurred shadows as axis-aligned sprites. Under a
//! rotation, skew or projection this module resamples such a sprite through the inverse
//! transform into a new device-resolution image whose axis-aligned bounds cover the
//! transformed area, so GPUI can paint it unchanged. Every raster is bounded in size;
//! anything larger is left unpainted and reported by the caller.
//!
//! Pixels use GPUI's atlas layout: straight-alpha BGRA bytes. Resampling interpolates
//! premultiplied values, so transparent edges do not darken.

use dui_layout::transform::Homography;
use std::sync::Arc;

/// The largest edge of a raster, in device pixels.
pub(crate) const MAX_DIMENSION: u32 = 4096;
/// The largest raster area, in device pixels.
pub(crate) const MAX_PIXELS: usize = 8 * 1024 * 1024;

/// A local rectangle `(x, y, width, height)`.
pub(crate) type Rect = (f64, f64, f64, f64);

/// A straight-alpha BGRA image covering `rect` in local coordinates.
pub(crate) struct Layer<'a> {
    pub pixels: &'a [u8],
    pub width: u32,
    pub height: u32,
    pub rect: Rect,
}

/// The local region that may receive paint: an optional rounded rectangle and convex
/// clip polygons, all in local coordinates.
#[derive(Clone, Default)]
pub(crate) struct Region {
    pub rounded: Option<(Rect, [f64; 4])>,
    pub polygons: Vec<Vec<(f64, f64)>>,
}

impl Region {
    fn contains(&self, x: f64, y: f64) -> bool {
        if let Some((rect, radii)) = &self.rounded
            && !inside_rounded(*rect, radii, x, y)
        {
            return false;
        }
        self.polygons
            .iter()
            .all(|polygon| inside_convex(polygon, x, y))
    }
}

/// The resampled image and the device-pixel rectangle `(x, y, width, height)` it covers.
pub(crate) struct Warped {
    pub pixels: Vec<u8>,
    pub x: i64,
    pub y: i64,
    pub width: u32,
    pub height: u32,
}

fn inside_rounded(rect: Rect, radii: &[f64; 4], x: f64, y: f64) -> bool {
    let (left, top, width, height) = rect;
    let (right, bottom) = (left + width, top + height);
    if x < left || x > right || y < top || y > bottom {
        return false;
    }
    // Corners in order: top-left, top-right, bottom-right, bottom-left.
    let corners = [
        (
            left + radii[0],
            top + radii[0],
            radii[0],
            x < left + radii[0] && y < top + radii[0],
        ),
        (
            right - radii[1],
            top + radii[1],
            radii[1],
            x > right - radii[1] && y < top + radii[1],
        ),
        (
            right - radii[2],
            bottom - radii[2],
            radii[2],
            x > right - radii[2] && y > bottom - radii[2],
        ),
        (
            left + radii[3],
            bottom - radii[3],
            radii[3],
            x < left + radii[3] && y > bottom - radii[3],
        ),
    ];
    corners.iter().all(|&(cx, cy, r, active)| {
        !active || r <= 0.0 || (x - cx).powi(2) + (y - cy).powi(2) <= r * r
    })
}

/// Whether a point is inside a convex polygon of either orientation.
pub(crate) fn inside_convex(polygon: &[(f64, f64)], x: f64, y: f64) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut sign = 0.0f64;
    for (index, &(ax, ay)) in polygon.iter().enumerate() {
        let (bx, by) = polygon[(index + 1) % polygon.len()];
        let cross = (bx - ax) * (y - ay) - (by - ay) * (x - ax);
        if cross.abs() < 1e-12 {
            continue;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    true
}

pub(crate) fn invert(h: &Homography) -> Option<Homography> {
    let [[a, b, c], [d, e, f], [g, k, l]] = *h;
    let co = [
        [e * l - f * k, c * k - b * l, b * f - c * e],
        [f * g - d * l, a * l - c * g, c * d - a * f],
        [d * k - e * g, b * g - a * k, a * e - b * d],
    ];
    let det = a * co[0][0] + b * co[1][0] + c * co[2][0];
    if det.abs() < 1e-12 || !det.is_finite() {
        return None;
    }
    let mut out = [[0.0; 3]; 3];
    for row in 0..3 {
        for column in 0..3 {
            out[row][column] = co[row][column] / det;
        }
    }
    Some(out)
}

fn apply(h: &Homography, x: f64, y: f64) -> Option<(f64, f64)> {
    dui_layout::transform::map_point(h, x, y)
}

/// The largest factor by which `h` stretches a local length near the points of `rect`.
pub(crate) fn stretch(h: &Homography, rect: Rect) -> f64 {
    let (left, top, width, height) = rect;
    let step = 1.0;
    let mut most: f64 = 0.0;
    for (x, y) in [
        (left, top),
        (left + width, top),
        (left, top + height),
        (left + width, top + height),
        (left + width / 2.0, top + height / 2.0),
    ] {
        let (Some(origin), Some(dx), Some(dy)) =
            (apply(h, x, y), apply(h, x + step, y), apply(h, x, y + step))
        else {
            continue;
        };
        let ex = ((dx.0 - origin.0).powi(2) + (dx.1 - origin.1).powi(2)).sqrt();
        let ey = ((dy.0 - origin.0).powi(2) + (dy.1 - origin.1).powi(2)).sqrt();
        most = most.max(ex).max(ey);
    }
    if most.is_finite() && most > 0.0 {
        most
    } else {
        1.0
    }
}

fn premultiplied(layer: &Layer<'_>, column: i64, row: i64) -> [f64; 4] {
    if column < 0 || row < 0 || column >= i64::from(layer.width) || row >= i64::from(layer.height) {
        return [0.0; 4];
    }
    let index = (row as usize * layer.width as usize + column as usize) * 4;
    let Some(pixel) = layer.pixels.get(index..index + 4) else {
        return [0.0; 4];
    };
    let alpha = f64::from(pixel[3]) / 255.0;
    [
        f64::from(pixel[0]) * alpha,
        f64::from(pixel[1]) * alpha,
        f64::from(pixel[2]) * alpha,
        alpha * 255.0,
    ]
}

/// Bilinear sample of the layer at a local point; transparent outside the layer.
fn sample(layer: &Layer<'_>, x: f64, y: f64) -> [f64; 4] {
    let (left, top, width, height) = layer.rect;
    if width <= 0.0 || height <= 0.0 {
        return [0.0; 4];
    }
    if x < left || y < top || x > left + width || y > top + height {
        return [0.0; 4];
    }
    let u = (x - left) / width * f64::from(layer.width) - 0.5;
    let v = (y - top) / height * f64::from(layer.height) - 0.5;
    // Clamp to the edge texels inside the layer rectangle, as an axis-aligned draw does.
    let u = u.clamp(0.0, f64::from(layer.width) - 1.0);
    let v = v.clamp(0.0, f64::from(layer.height) - 1.0);
    let (u0, v0) = (u.floor(), v.floor());
    let (fu, fv) = (u - u0, v - v0);
    let (u0, v0) = (u0 as i64, v0 as i64);
    let mut out = [0.0; 4];
    for (du, dv, weight) in [
        (0, 0, (1.0 - fu) * (1.0 - fv)),
        (1, 0, fu * (1.0 - fv)),
        (0, 1, (1.0 - fu) * fv),
        (1, 1, fu * fv),
    ] {
        if weight == 0.0 {
            continue;
        }
        let texel = premultiplied(
            layer,
            (u0 + du).min(i64::from(layer.width) - 1),
            (v0 + dv).min(i64::from(layer.height) - 1),
        );
        for channel in 0..4 {
            out[channel] += texel[channel] * weight;
        }
    }
    out
}

/// Resample `layer` through `to_screen` (local to logical screen pixels) into device pixels
/// at `scale`, limited to the logical screen rectangle `mask` and to `region`.
pub(crate) fn warp(
    layer: &Layer<'_>,
    to_screen: &Homography,
    region: &Region,
    mask: Rect,
    scale: f64,
) -> Option<Warped> {
    let from_screen = invert(to_screen)?;
    let (left, top, width, height) = layer.rect;
    let mut corners = Vec::with_capacity(4);
    for (x, y) in [
        (left, top),
        (left + width, top),
        (left + width, top + height),
        (left, top + height),
    ] {
        corners.push(apply(to_screen, x, y)?);
    }
    let min_x = corners.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let max_x = corners
        .iter()
        .map(|p| p.0)
        .fold(f64::NEG_INFINITY, f64::max);
    let min_y = corners.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_y = corners
        .iter()
        .map(|p| p.1)
        .fold(f64::NEG_INFINITY, f64::max);
    let x0 = (min_x.max(mask.0) * scale).floor();
    let y0 = (min_y.max(mask.1) * scale).floor();
    let x1 = (max_x.min(mask.0 + mask.2) * scale).ceil();
    let y1 = (max_y.min(mask.1 + mask.3) * scale).ceil();
    if !(x1 > x0 && y1 > y0) || ![x0, y0, x1, y1].iter().all(|v| v.is_finite()) {
        return None;
    }
    let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);
    if w > MAX_DIMENSION || h > MAX_DIMENSION || (w as usize) * (h as usize) > MAX_PIXELS {
        return None;
    }
    let mut pixels = vec![0u8; w as usize * h as usize * 4];
    // Four samples per device pixel give the edges of the warped area their coverage.
    const OFFSETS: [(f64, f64); 4] = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
    for row in 0..h {
        for column in 0..w {
            let mut sum = [0.0; 4];
            for (ox, oy) in OFFSETS {
                let sx = (x0 + f64::from(column) + ox) / scale;
                let sy = (y0 + f64::from(row) + oy) / scale;
                let Some((lx, ly)) = apply(&from_screen, sx, sy) else {
                    continue;
                };
                if !region.contains(lx, ly) {
                    continue;
                }
                let texel = sample(layer, lx, ly);
                for channel in 0..4 {
                    sum[channel] += texel[channel] / 4.0;
                }
            }
            let alpha = sum[3];
            if alpha <= 0.0 {
                continue;
            }
            let index = (row as usize * w as usize + column as usize) * 4;
            let unpremultiply = 255.0 / alpha;
            for channel in 0..3 {
                pixels[index + channel] =
                    (sum[channel] * unpremultiply).round().clamp(0.0, 255.0) as u8;
            }
            pixels[index + 3] = alpha.round().clamp(0.0, 255.0) as u8;
        }
    }
    Some(Warped {
        pixels,
        x: x0 as i64,
        y: y0 as i64,
        width: w,
        height: h,
    })
}

/// A coverage mask tinted with one straight-alpha color, as BGRA bytes.
pub(crate) fn tint(coverage: &[u8], [r, g, b, a]: [u8; 4]) -> Vec<u8> {
    let mut out = Vec::with_capacity(coverage.len() * 4);
    for &value in coverage {
        out.extend_from_slice(&[
            b,
            g,
            r,
            ((u16::from(value) * u16::from(a) + 127) / 255) as u8,
        ]);
    }
    out
}

pub(crate) fn render_image(warped: Warped) -> Option<Arc<gpui::RenderImage>> {
    let buffer = image::RgbaImage::from_raw(warped.width, warped.height, warped.pixels)?;
    Some(Arc::new(gpui::RenderImage::new(
        smallvec::SmallVec::from_elem(image::Frame::new(buffer), 1),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDENTITY: Homography = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    #[test]
    fn identity_warp_keeps_an_opaque_layer() {
        let pixels = [10u8, 20, 30, 255].repeat(4);
        let layer = Layer {
            pixels: &pixels,
            width: 2,
            height: 2,
            rect: (0.0, 0.0, 2.0, 2.0),
        };
        let warped = warp(
            &layer,
            &IDENTITY,
            &Region::default(),
            (0.0, 0.0, 10.0, 10.0),
            1.0,
        )
        .expect("warp");
        assert_eq!(
            (warped.x, warped.y, warped.width, warped.height),
            (0, 0, 2, 2)
        );
        assert_eq!(&warped.pixels[0..4], &[10, 20, 30, 255]);
    }

    #[test]
    fn a_quarter_turn_moves_the_layer_and_keeps_the_color() {
        // Rotate 90 degrees around the origin: (x, y) -> (-y, x).
        let turn: Homography = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let pixels = [0u8, 0, 255, 255].repeat(8 * 4);
        let layer = Layer {
            pixels: &pixels,
            width: 8,
            height: 4,
            rect: (0.0, 0.0, 8.0, 4.0),
        };
        let warped = warp(
            &layer,
            &turn,
            &Region::default(),
            (-100.0, -100.0, 200.0, 200.0),
            1.0,
        )
        .expect("warp");
        assert_eq!(
            (warped.x, warped.y, warped.width, warped.height),
            (-4, 0, 4, 8)
        );
        let center = ((4 * 4 + 2) * 4) as usize;
        assert_eq!(&warped.pixels[center..center + 4], &[0, 0, 255, 255]);
    }

    #[test]
    fn regions_clip_by_convex_polygons_and_rounded_corners() {
        let square = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        assert!(inside_convex(&square, 5.0, 5.0));
        assert!(!inside_convex(&square, 11.0, 5.0));
        let region = Region {
            rounded: Some(((0.0, 0.0, 10.0, 10.0), [5.0, 0.0, 0.0, 0.0])),
            polygons: vec![square],
        };
        assert!(!region.contains(0.5, 0.5));
        assert!(region.contains(9.5, 0.5));
    }

    #[test]
    fn inversion_round_trips() {
        let h: Homography = [[2.0, 0.5, 3.0], [0.1, 1.5, -2.0], [0.001, 0.002, 1.0]];
        let inverse = invert(&h).expect("invertible");
        let (x, y) = apply(&h, 7.0, 11.0).expect("forward");
        let (bx, by) = apply(&inverse, x, y).expect("back");
        assert!((bx - 7.0).abs() < 1e-9 && (by - 11.0).abs() < 1e-9);
    }
}
