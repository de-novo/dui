//! Box shadows under a warp: the blurred coverage of a shape, cut by the box and resampled for the
//! screen (CSS Backgrounds 3 §7).

use super::warp_maths::local_rect;
use super::warped_images::{Key, paint_warped};
use super::{current, local_mask, rounded_polygon};
use crate::warp_raster;
use crate::warp_raster::{Outline, Region, Sampling};
use gpui::{Bounds, Hsla, Pixels, Window};
use std::borrow::Cow;

/// One box shadow layer under the current warp (CSS Backgrounds 3 §7). The coverage is
/// the `shape` blurred by a Gaussian of standard deviation half the blur radius, then cut:
/// an outer shadow is painted only outside `cut` (the border box), an inset shadow is the
/// inverse of its `shape` (the hole) painted only inside `cut` (the padding box). Radii are
/// `(horizontal, vertical)` per corner, top-left first. Returns `false` without a warp.
/// The cut is not blurred, so it is made when the raster is resampled for the screen.
pub(crate) fn shadow(
    window: &mut Window,
    (shape, shape_radii): (Bounds<Pixels>, [(f32, f32); 4]),
    (cut, cut_radii): (Bounds<Pixels>, [(f32, f32); 4]),
    inset: bool,
    (blur, color): (Pixels, Hsla),
) -> bool {
    let outline = |bounds: Bounds<Pixels>, radii: [(f32, f32); 4]| {
        let rect = local_rect(bounds);
        let radii = radii.map(|(x, y)| (f64::from(x), f64::from(y)));
        Outline::new(rect, radii, rounded_polygon(rect, radii))
    };
    outlined_shadow(
        window,
        outline(shape, shape_radii),
        outline(cut, cut_radii),
        inset,
        blur,
        color,
    )
}

/// The raster of a blurred shape: its local rectangle and its pixels per local px.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BlurRaster {
    rect: warp_raster::Rect,
    k: f64,
}

/// `support` can be painted, `shown` is visible. The raster covers what the blur reaches
/// from the visible part. `sharpest` is the resolution of the screen.
fn blur_raster(
    support: warp_raster::Rect,
    shown: warp_raster::Rect,
    sigma: f64,
    sharpest: f64,
) -> Option<BlurRaster> {
    let pad = (3.0 * sigma).ceil();
    let left = support.0.max(shown.0 - pad);
    let top = support.1.max(shown.1 - pad);
    let width = (support.0 + support.2).min(shown.0 + shown.2 + pad) - left;
    let height = (support.1 + support.3).min(shown.1 + shown.3 + pad) - top;
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let side = f64::from(warp_raster::MAX_DIMENSION - 1);
    // Eight pixels per standard deviation show a blur without steps.
    let k = sharpest
        .min(8.0 / sigma)
        .min(side / width)
        .min(side / height)
        .min((warp_raster::MAX_PIXELS as f64 / 1.1 / (width * height)).sqrt());
    Some(BlurRaster {
        rect: (left, top, width, height),
        k,
    })
}

/// [`shadow`] with corners of any shape.
pub(crate) fn outlined_shadow(
    window: &mut Window,
    shape: Outline,
    cut: Outline,
    inset: bool,
    blur: Pixels,
    color: Hsla,
) -> bool {
    let Some(warp) = current() else {
        return false;
    };
    let device = f64::from(window.scale_factor());
    let sigma = f64::from(f32::from(blur)).max(0.0) / 2.0;
    let rgba = color.to_rgb();
    let ink = [rgba.r, rgba.g, rgba.b, rgba.a].map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
    let mut key = Key(vec![
        1,
        u64::from(inset),
        u64::from(u32::from_be_bytes(ink)),
    ]);
    key.exact([sigma]);
    // The area that can receive paint. The cut is made at the resolution of the screen.
    let pad = (3.0 * sigma).ceil();
    let grown = |r: warp_raster::Rect| (r.0 - pad, r.1 - pad, r.2 + 2.0 * pad, r.3 + 2.0 * pad);
    let mut region = Region::default();
    if inset {
        region.within = Some(cut.clone());
    } else {
        region.outside = Some(cut.clone());
    }
    let sharpest = warp_raster::stretch(&warp.plane, grown(shape.rect()), warp.screen) * device;
    if sigma * sharpest < 0.2 {
        // Without a blur one texel of colour behind the outlines is the whole shadow.
        let rect = if inset { cut.rect() } else { shape.rect() };
        if inset {
            region.outside = Some(shape);
        } else {
            region.within = Some(shape);
        }
        let [r, g, b, a] = ink;
        paint_warped(
            window,
            key,
            None,
            &warp,
            (rect, Sampling::Supersampled),
            region,
            || Some((Cow::Owned(vec![b, g, r, a]), 1, 1)),
        );
        return true;
    }
    let support = grown(if inset { cut.rect() } else { shape.rect() });
    let shown = local_rect(local_mask(window));
    let Some(BlurRaster { rect, k }) = blur_raster(support, shown, sigma, sharpest.clamp(1.0, 4.0))
    else {
        return true;
    };
    if sigma * k < 0.5 {
        eprintln!("unrenderable transformed shadow: its blur is finer than the largest raster");
        return true;
    }
    let (w, h) = ((rect.2 * k).ceil() as u32, (rect.3 * k).ceil() as u32);
    let layer_rect = (rect.0, rect.1, f64::from(w) / k, f64::from(h) / k);
    key.lengths(shape.numbers((rect.0, rect.1)));
    paint_warped(
        window,
        key,
        None,
        &warp,
        (layer_rect, Sampling::Supersampled),
        region,
        || {
            let mut mask = image::GrayImage::new(w, h);
            for (column, row, value) in mask.enumerate_pixels_mut() {
                let x = rect.0 + (f64::from(column) + 0.5) / k;
                let y = rect.1 + (f64::from(row) + 0.5) / k;
                value.0[0] = if shape.contains(x, y) != inset {
                    255
                } else {
                    0
                };
            }
            let mask = image::imageops::blur(&mask, (sigma * k) as f32);
            Some((Cow::Owned(warp_raster::tint(mask.as_raw(), ink)), w, h))
        },
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_blur_fits_in_one_raster() {
        // `width: 1100px; box-shadow: 0 0 30px` under `rotate(1deg)` at two device px.
        let raster = |support, shown, sigma, sharpest| {
            blur_raster(support, shown, sigma, sharpest).expect("raster")
        };
        let window = (0.0, 0.0, 1300.0, 300.0);
        let wide = raster((-45.0, 15.0, 1190.0, 190.0), window, 15.0, 2.0);
        assert!(wide.rect.2 * wide.k <= f64::from(warp_raster::MAX_DIMENSION));
        assert!(wide.k * 15.0 >= 2.0);
        // Only what can reach the window is made.
        let huge = raster((-1e5, 0.0, 2e5, 100.0), window, 1.0, 2.0);
        assert_eq!((huge.rect.0, huge.rect.2), (-3.0, 1306.0));
        assert_eq!(huge.k, 2.0);
        assert!(blur_raster((2000.0, 0.0, 10.0, 10.0), window, 1.0, 2.0).is_none());
    }
}
