//! Bounded CPU rasters for paint that GPUI cannot transform itself.
//!
//! GPUI 0.3 draws images, glyphs and blurred shadows as axis-aligned sprites. Under a
//! rotation, skew or projection this module resamples such a sprite through the inverse
//! transform into a new device-resolution image whose axis-aligned bounds cover the
//! transformed area, so GPUI can paint it unchanged. The area is limited to the visible
//! part of the window and one larger than a raster may be is split into tiles.
//!
//! Pixels use GPUI's atlas layout: straight-alpha BGRA bytes. Resampling interpolates
//! premultiplied values, so transparent edges do not darken.

use dui_layout::transform::Homography;
use std::sync::Arc;

mod aligned;
mod composite;

/// The largest edge of a raster, in device pixels.
pub(crate) const MAX_DIMENSION: u32 = 4096;
/// The largest raster area, in device pixels.
pub(crate) const MAX_PIXELS: usize = 8 * 1024 * 1024;

/// A local rectangle `(x, y, width, height)`.
pub(crate) type Rect = (f64, f64, f64, f64);

pub(crate) type Vertex = (f64, f64);

/// The smallest homogeneous `w` that is drawn. The plane at `w = 0` is where the divide
/// goes to infinity; what lies beyond it is behind the viewer.
const NEAR: f64 = 1e-6;

pub(crate) fn corners((x, y, w, h): Rect) -> Vec<Vertex> {
    vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
}

/// The bounds `(left, top, right, bottom)` of some points, `None` without any.
pub(crate) fn bounds_of(points: &[Vertex]) -> Option<(f64, f64, f64, f64)> {
    points.iter().fold(None, |bounds, &(x, y)| {
        Some(match bounds {
            None => (x, y, x, y),
            Some((l, t, r, b)) => (x.min(l), y.min(t), x.max(r), y.max(b)),
        })
    })
}

/// The part of a polygon where `a·x + b·y + c >= 0` (one step of Sutherland–Hodgman).
pub(crate) fn cut(polygon: &[Vertex], [a, b, c]: [f64; 3]) -> Vec<Vertex> {
    let side = |p: Vertex| a * p.0 + b * p.1 + c;
    let mut out = Vec::with_capacity(polygon.len() + 2);
    for (index, &current) in polygon.iter().enumerate() {
        let previous = polygon[(index + polygon.len() - 1) % polygon.len()];
        let (now, before) = (side(current), side(previous));
        if (now >= 0.0) != (before >= 0.0) {
            let t = before / (before - now);
            out.push((
                previous.0 + t * (current.0 - previous.0),
                previous.1 + t * (current.1 - previous.1),
            ));
        }
        if now >= 0.0 {
            out.push(current);
        }
    }
    out
}

/// The part of a polygon in front of the viewer. It is cut in homogeneous coordinates,
/// before the divide, so a polygon that reaches behind the viewer keeps the rest.
pub(crate) fn in_front(h: &Homography, polygon: &[Vertex]) -> Vec<Vertex> {
    if dui_layout::transform::affine(h).is_some() {
        return polygon.to_vec();
    }
    cut(polygon, [h[2][0], h[2][1], h[2][2] - NEAR])
}

/// The part of a polygon that `h` maps in front of the viewer and into the screen
/// rectangle. The screen edges are cut before the divide too: near `w = 0` the mapped
/// coordinates are too large to draw. An affine map needs no cut.
pub(crate) fn seen(h: &Homography, polygon: &[Vertex], screen: Rect) -> Vec<Vertex> {
    let mut out = in_front(h, polygon);
    if dui_layout::transform::affine(h).is_some() {
        return out;
    }
    // Room for the antialiased edge pixels.
    let (left, top) = (screen.0 - 2.0, screen.1 - 2.0);
    let (right, bottom) = (screen.0 + screen.2 + 2.0, screen.1 + screen.3 + 2.0);
    let edge = |row: usize, at: f64, sign: f64| {
        std::array::from_fn(|column| sign * (h[row][column] - at * h[2][column]))
    };
    for half in [
        edge(0, left, 1.0),
        edge(0, right, -1.0),
        edge(1, top, 1.0),
        edge(1, bottom, -1.0),
    ] {
        out = cut(&out, half);
    }
    out
}

/// Map points that [`in_front`] or [`seen`] kept.
pub(crate) fn map_all(h: &Homography, polygon: &[Vertex]) -> Vec<Vertex> {
    polygon
        .iter()
        .map(|&(x, y)| {
            let w = (h[2][0] * x + h[2][1] * y + h[2][2]).max(NEAR / 2.0);
            (
                (h[0][0] * x + h[0][1] * y + h[0][2]) / w,
                (h[1][0] * x + h[1][1] * y + h[1][2]) / w,
            )
        })
        .collect()
}

pub(crate) fn compose(a: &Homography, b: &Homography) -> Homography {
    std::array::from_fn(|row| {
        std::array::from_fn(|column| (0..3).map(|k| a[row][k] * b[k][column]).sum())
    })
}

/// The partial derivatives `[dX/dx, dY/dx, dX/dy, dY/dy]` of `h` at a point in front.
pub(crate) fn jacobian(h: &Homography, (x, y): Vertex) -> Option<[f64; 4]> {
    let w = h[2][0] * x + h[2][1] * y + h[2][2];
    let (u, v) = apply(h, x, y)?;
    Some([
        (h[0][0] - u * h[2][0]) / w,
        (h[1][0] - v * h[2][0]) / w,
        (h[0][1] - u * h[2][1]) / w,
        (h[1][1] - v * h[2][1]) / w,
    ])
}

/// A closed shape that fills its rectangle except in the corners.
#[derive(Clone)]
pub(crate) struct Outline {
    rect: Rect,
    /// The width and height of each corner, top-left first, then clockwise.
    corners: [(f64, f64); 4],
    points: Vec<Vertex>,
}

impl Outline {
    pub fn new(rect: Rect, corners: [(f64, f64); 4], points: Vec<Vertex>) -> Self {
        Self {
            rect,
            corners,
            points,
        }
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }

    /// The numbers the shape depends on, relative to `origin`.
    pub fn numbers(&self, origin: Vertex) -> impl Iterator<Item = f64> {
        let mut out = vec![
            self.rect.0 - origin.0,
            self.rect.1 - origin.1,
            self.rect.2,
            self.rect.3,
        ];
        out.extend(
            self.points
                .iter()
                .flat_map(|p| [p.0 - origin.0, p.1 - origin.1]),
        );
        out.into_iter()
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        let (left, top, width, height) = self.rect;
        let (right, bottom) = (left + width, top + height);
        if width <= 0.0 || height <= 0.0 || x < left || x > right || y < top || y > bottom {
            return false;
        }
        let [a, b, c, d] = self.corners;
        let in_corner = (x < left + a.0 && y < top + a.1)
            || (x > right - b.0 && y < top + b.1)
            || (x > right - c.0 && y > bottom - c.1)
            || (x < left + d.0 && y > bottom - d.1);
        // Only a corner needs the outline. It can be concave, so count the crossings.
        !in_corner || inside(&self.points, x, y)
    }
}

/// Whether a point is inside a polygon, by the even-odd rule.
fn inside(polygon: &[Vertex], x: f64, y: f64) -> bool {
    let mut odd = false;
    for (index, &(ax, ay)) in polygon.iter().enumerate() {
        let (bx, by) = polygon[(index + 1) % polygon.len()];
        if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
            odd = !odd;
        }
    }
    odd
}

/// A straight-alpha BGRA image covering `rect` in local coordinates.
pub(crate) struct Layer<'a> {
    pub pixels: &'a [u8],
    pub width: u32,
    pub height: u32,
    pub rect: Rect,
    pub sampling: Sampling,
}

/// How a layer's texels reach the device pixels it is warped onto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sampling {
    /// Each pixel averages four bilinear samples, as one shape painted under the warp.
    Supersampled,
    /// One bilinear sample at the pixel centre, inside the layer's outline as a compositor
    /// draws a rasterized layer through a projection: see `composite`.
    Composited,
    /// As `Composited`, without edge antialiasing: a device pixel is inside the outline
    /// when its centre is. See `composite`.
    Aliased,
}

/// The local region that may receive paint: an optional rounded rectangle and convex
/// clip polygons, all in local coordinates.
#[derive(Clone, Default)]
pub(crate) struct Region {
    pub rounded: Option<(Rect, [f64; 4])>,
    pub polygons: Vec<Vec<(f64, f64)>>,
    pub within: Option<Outline>,
    pub outside: Option<Outline>,
}

impl Region {
    fn contains(&self, x: f64, y: f64) -> bool {
        if let Some((rect, radii)) = &self.rounded
            && !inside_rounded(*rect, radii, x, y)
        {
            return false;
        }
        self.within
            .as_ref()
            .is_none_or(|shape| shape.contains(x, y))
            && self
                .outside
                .as_ref()
                .is_none_or(|shape| !shape.contains(x, y))
            && self
                .polygons
                .iter()
                .all(|polygon| inside_convex(polygon, x, y))
    }
}

/// A rectangle `[left, top, right, bottom]` in device pixels.
pub(crate) type Extent = [i64; 4];

/// A resampled image.
pub(crate) struct Warped {
    pub pixels: Vec<u8>,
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

/// The largest factor by which `h` stretches a local length near the visible points of
/// `rect`.
pub(crate) fn stretch(h: &Homography, rect: Rect, screen: Rect) -> f64 {
    let shown = seen(h, &corners(rect), screen);
    let Some((left, top, right, bottom)) = bounds_of(&shown) else {
        return 1.0;
    };
    let center = ((left + right) / 2.0, (top + bottom) / 2.0);
    let most = shown
        .iter()
        .chain([&center])
        .filter_map(|&point| jacobian(h, point))
        .map(|[a, b, c, d]| a.hypot(b).max(c.hypot(d)))
        .fold(0.0, f64::max);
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
pub(super) fn sample(layer: &Layer<'_>, x: f64, y: f64) -> [f64; 4] {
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

/// The device pixels that the local `rect` covers inside the logical screen rectangle
/// `mask`, at `scale` device pixels per logical one. `None` when it shows nowhere.
pub(crate) fn extent(rect: Rect, to_screen: &Homography, mask: Rect, scale: f64) -> Option<Extent> {
    let shown = seen(to_screen, &corners(rect), mask);
    let (left, top, right, bottom) = bounds_of(&map_all(to_screen, &shown))?;
    let x0 = (left.max(mask.0) * scale).floor();
    let y0 = (top.max(mask.1) * scale).floor();
    let x1 = (right.min(mask.0 + mask.2) * scale).ceil();
    let y1 = (bottom.min(mask.1 + mask.3) * scale).ceil();
    // The cast needs finite numbers; no screen is this large.
    let drawable = [x0, y0, x1, y1].iter().all(|v| v.abs() < 1e9);
    (drawable && x1 > x0 && y1 > y0).then_some([x0 as i64, y0 as i64, x1 as i64, y1 as i64])
}

/// Split an extent into parts that a raster can hold.
pub(crate) fn tiles([x0, y0, x1, y1]: Extent) -> Vec<Extent> {
    // Two tiles of this size fit in MAX_PIXELS.
    let side = i64::from(MAX_DIMENSION / 2);
    let fits = x1 - x0 <= i64::from(MAX_DIMENSION)
        && y1 - y0 <= i64::from(MAX_DIMENSION)
        && (x1 - x0) * (y1 - y0) <= MAX_PIXELS as i64;
    if fits {
        return vec![[x0, y0, x1, y1]];
    }
    let mut out = Vec::new();
    let mut top = y0;
    while top < y1 {
        let bottom = (top + side).min(y1);
        let mut left = x0;
        while left < x1 {
            let right = (left + side).min(x1);
            out.push([left, top, right, bottom]);
            left = right;
        }
        top = bottom;
    }
    out
}

/// Resample `layer` through `to_screen` (local to logical screen pixels) into the device
/// pixels of `tile` at `scale`, limited to `region`.
pub(crate) fn warp(
    layer: &Layer<'_>,
    to_screen: &Homography,
    region: &Region,
    [x0, y0, x1, y1]: Extent,
    scale: f64,
) -> Option<Warped> {
    let from_screen = invert(to_screen)?;
    let (w, h) = (u32::try_from(x1 - x0).ok()?, u32::try_from(y1 - y0).ok()?);
    let (left, top) = (x0 as f64, y0 as f64);
    let aligned = aligned::exact(layer, to_screen, scale);
    let composited = match layer.sampling {
        Sampling::Supersampled => None,
        Sampling::Composited | Sampling::Aliased => {
            Some(composite::outline(layer, to_screen, scale))
        }
    };
    let mut pixels = vec![0u8; w as usize * h as usize * 4];
    for row in 0..h {
        for column in 0..w {
            let pixel = (left + f64::from(column), top + f64::from(row));
            let sum = match &composited {
                None if aligned => aligned::pixel(layer, &from_screen, region, pixel, scale),
                None => supersampled(layer, &from_screen, region, pixel, scale),
                Some(outline) => {
                    composite::pixel(layer, (&from_screen, outline), region, pixel, scale)
                }
            };
            let index = (row as usize * w as usize + column as usize) * 4;
            store(&mut pixels[index..index + 4], sum);
        }
    }
    Some(Warped {
        pixels,
        width: w,
        height: h,
    })
}

/// Pixels that are already those of `tile`, limited to `region`: each keeps as much of its alpha
/// as four samples of it lie inside.
pub(crate) fn cut_out(
    mut pixels: Vec<u8>,
    (width, height): (u32, u32),
    to_screen: &Homography,
    region: &Region,
    [left, top, ..]: Extent,
    scale: f64,
) -> Option<Warped> {
    let from_screen = invert(to_screen)?;
    let places = (0..height).flat_map(|row| (0..width).map(move |column| (column, row)));
    for (pixel, (column, row)) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(places) {
        if pixel[3] == 0 {
            continue;
        }
        let (x, y) = (left as f64 + f64::from(column), top as f64 + f64::from(row));
        let inside = SAMPLES.iter().filter(|(right, down)| {
            apply(&from_screen, (x + right) / scale, (y + down) / scale)
                .is_some_and(|(x, y)| region.contains(x, y))
        });
        pixel[3] = (u16::from(pixel[3]) * inside.count() as u16 / 4) as u8;
    }
    Some(Warped {
        pixels,
        width,
        height,
    })
}

/// The places in a pixel that are sampled.
const SAMPLES: [Vertex; 4] = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];

/// The premultiplied colour of the device pixel whose top-left corner is `(x, y)`: four
/// samples per pixel give the edges of the warped area their coverage.
fn supersampled(
    layer: &Layer<'_>,
    from_screen: &Homography,
    region: &Region,
    (x, y): Vertex,
    scale: f64,
) -> [f64; 4] {
    let mut sum = [0.0; 4];
    for (ox, oy) in SAMPLES {
        let Some((lx, ly)) = apply(from_screen, (x + ox) / scale, (y + oy) / scale) else {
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
    sum
}

/// Writes a premultiplied colour as straight BGRA bytes.
fn store(out: &mut [u8], sum: [f64; 4]) {
    let alpha = sum[3];
    if alpha <= 0.0 {
        return;
    }
    let unpremultiply = 255.0 / alpha;
    for channel in 0..3 {
        out[channel] = (sum[channel] * unpremultiply).round().clamp(0.0, 255.0) as u8;
    }
    out[3] = alpha.round().clamp(0.0, 255.0) as u8;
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
            sampling: Sampling::Supersampled,
        };
        let area = extent(layer.rect, &IDENTITY, (0.0, 0.0, 10.0, 10.0), 1.0).expect("extent");
        let warped = warp(&layer, &IDENTITY, &Region::default(), area, 1.0).expect("warp");
        assert_eq!(area, [0, 0, 2, 2]);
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
            sampling: Sampling::Supersampled,
        };
        let area = extent(layer.rect, &turn, (-100.0, -100.0, 200.0, 200.0), 1.0).expect("extent");
        let warped = warp(&layer, &turn, &Region::default(), area, 1.0).expect("warp");
        assert_eq!(area, [-4, 0, 0, 8]);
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
            ..Region::default()
        };
        assert!(!region.contains(0.5, 0.5));
        assert!(region.contains(9.5, 0.5));
    }

    #[test]
    fn made_pixels_keep_the_share_of_the_region_and_nothing_else_changes() {
        let pixels = [9, 8, 7, 200].repeat(4);
        let region = Region {
            rounded: Some(((0.0, 0.0, 2.5, 2.0), [0.0; 4])),
            ..Region::default()
        };
        // Two device pixels to a point, moved by a point: columns 2 to 6 are the region.
        let moved = [[1.0, 0.0, 1.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let made = cut_out(pixels, (4, 1), &moved, &region, [4, 1, 8, 2], 2.0).expect("pixels");
        let shown: Vec<_> = made
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|one| one[3])
            .collect();
        assert_eq!(shown, [200, 200, 200, 0]);
        assert_eq!(made.pixels[..3], [9, 8, 7]);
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
