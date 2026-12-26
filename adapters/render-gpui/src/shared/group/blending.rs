//! Compositing of group rasters: source over, blend modes (Compositing and Blending 1 §§5.3, 10),
//! rounded clips and the work rasters groups draw into.

use crate::{
    raster,
    raster::Raster,
    shared::{radii::EllipticalRadii, style_values::Rect},
};
use gpui::px;

/// Composites `source` over `destination` where they overlap, times `alpha`.
pub(super) fn over_into(destination: &mut Raster, source: &Raster, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let left = source.left.max(destination.left);
    let top = source.top.max(destination.top);
    let right = (source.left + source.width).min(destination.left + destination.width);
    let bottom = (source.top + source.height).min(destination.top + destination.height);
    for row in top..bottom {
        for column in left..right {
            let from = ((row - source.top) * source.width + column - source.left) as usize;
            let to =
                ((row - destination.top) * destination.width + column - destination.left) as usize;
            raster::over(
                &mut destination.pixels[to],
                source.pixels[from].map(|value| value * alpha),
            );
        }
    }
}

/// A raster over `area`, aligned with `like`'s device pixels and cut to its bounds.
pub(super) fn sub_raster(like: &Raster, area: Rect) -> Option<Raster> {
    let area = area.intersect(&like.bounds());
    if area.size.width <= px(0.0) || area.size.height <= px(0.0) {
        return None;
    }
    like.sibling(area)
}

/// A raster over `area` on `like`'s device pixels, not cut to `like`.
pub(super) fn work(like: &Raster, area: Rect) -> Option<Raster> {
    if area.size.width <= px(0.0) || area.size.height <= px(0.0) {
        return None;
    }
    like.sibling(area)
}

/// Copies the pixels of `source` inside `area` rounded by `radii` into `out`.
pub(super) fn clip_into(out: &mut Raster, source: &Raster, area: Rect, radii: EllipticalRadii) {
    out.for_each_in(area, radii, |pixel, (x, y), share| {
        if let Some(index) = source.pixel_at(x, y) {
            raster::mix(pixel, source.pixels[index], share);
        }
    });
}

/// Composites `source` over `destination` times `alpha`, mixed by a blend mode
/// (Compositing and Blending 1 §5.3, §10).
pub(super) fn blend_into(
    destination: &mut Raster,
    source: &Raster,
    alpha: f32,
    mode: Option<&str>,
) {
    let Some(mode) = mode else {
        over_into(destination, source, alpha);
        return;
    };
    let operator = crate::blend::Operator::layer(mode);
    if alpha <= 0.0 {
        return;
    }
    let left = source.left.max(destination.left);
    let top = source.top.max(destination.top);
    let right = (source.left + source.width).min(destination.left + destination.width);
    let bottom = (source.top + source.height).min(destination.top + destination.height);
    for row in top..bottom {
        for column in left..right {
            let from = ((row - source.top) * source.width + column - source.left) as usize;
            let to =
                ((row - destination.top) * destination.width + column - destination.left) as usize;
            let pixel = &mut destination.pixels[to];
            let ink = source.pixels[from].map(|value| value * alpha);
            // Transparent pixels inside the layer can erase the backdrop.
            if let Some(op) = operator {
                *pixel = op.apply(*pixel, ink);
            } else {
                crate::blend::composite(pixel, ink, mode);
            }
        }
    }
}
