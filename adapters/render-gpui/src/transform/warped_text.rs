//! A shaped line of text under a warp. Glyphs are sprites GPUI cannot turn, so they are
//! rasterized at the resolution the warp shows them at, composed into rasters that each
//! fit the limits, and resampled through the warp.

use super::{Key, Warp, current, local_mask, local_rect, paint_warped};
use crate::warp_raster::{self, Extent, Region, Sampling};
use gpui::{
    App, Bounds, Hsla, Pixels, Point, RenderGlyphParams, ShapedLine, TextAlign, Window, point,
};
use std::borrow::Cow;

/// One glyph of a line: how to rasterize it and where its raster goes, in raster pixels
/// from the start of the baseline.
#[derive(Clone)]
struct Glyph {
    params: RenderGlyphParams,
    raster: Bounds<gpui::DevicePixels>,
    /// Left, top, right, bottom.
    at: Extent,
}

/// Where a line lies in its own coordinates: the start of its baseline, and its extent
/// `(left, top, width, height)`.
struct Placed {
    left: f64,
    baseline: f64,
    extent: warp_raster::Rect,
}

impl Placed {
    fn of(line: &ShapedLine, origin: Point<Pixels>, line_height: Pixels) -> Self {
        let ascent = f64::from(f32::from(line.ascent));
        let descent = f64::from(f32::from(line.descent));
        let baseline = f64::from(f32::from(origin.y))
            + (f64::from(f32::from(line_height)) - ascent - descent) / 2.0
            + ascent;
        let left = f64::from(f32::from(origin.x));
        let width = f64::from(f32::from(line.width));
        Self {
            left,
            baseline,
            extent: (
                left,
                baseline - ascent,
                width.max(1.0),
                (ascent + descent).max(1.0),
            ),
        }
    }
}

/// Paint a shaped line of one color with its top-left at `origin`, as
/// [`ShapedLine::paint`] does with left alignment.
pub(crate) fn line(
    line: &ShapedLine,
    origin: Point<Pixels>,
    line_height: Pixels,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(warp) = current() else {
        let _ = line.paint(origin, line_height, TextAlign::Left, None, window, cx);
        return;
    };
    let Some(fonts) = crate::text_shadow::platform_fonts(cx) else {
        return;
    };
    let placed = Placed::of(line, origin, line_height);
    let raster = raster_scale(line, &warp, &placed, window);
    let glyphs = visible_glyphs(
        line,
        &*fonts,
        &placed,
        raster,
        local_rect(local_mask(window)),
    );
    let ink = {
        let rgba = color.to_rgb();
        [rgba.r, rgba.g, rgba.b, rgba.a].map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8)
    };
    let k = f64::from(raster);
    for (bounds, glyphs) in glyph_groups(glyphs) {
        let (w, h) = (bounds[2] - bounds[0], bounds[3] - bounds[1]);
        if w * h > warp_raster::MAX_PIXELS as i64 {
            eprintln!("unrenderable transformed text: a glyph exceeds raster limits");
            continue;
        }
        let rect = (
            placed.left + bounds[0] as f64 / k,
            placed.baseline + bounds[1] as f64 / k,
            w as f64 / k,
            h as f64 / k,
        );
        let key = group_key(&glyphs, bounds, (k, line.font_size), ink);
        paint_warped(
            window,
            key,
            None,
            &warp,
            (rect, Sampling::Supersampled),
            Region::default(),
            || {
                let pixels = compose(&glyphs, bounds, &*fonts, ink);
                Some((Cow::Owned(pixels), w as u32, h as u32))
            },
        );
    }
}

/// The pixels per local px the line's glyphs are rasterized at.
fn raster_scale(line: &ShapedLine, warp: &Warp, placed: &Placed, window: &Window) -> f32 {
    let device = f64::from(window.scale_factor());
    // Steps of the resolution, so that rounding noise does not make a new raster.
    let sharpest = warp_raster::stretch(&warp.plane, placed.extent, warp.screen) * device;
    // A glyph is about one font size large and has to fit in one raster.
    let most =
        f64::from(warp_raster::MAX_DIMENSION) / 2.0 / f64::from(f32::from(line.font_size)).max(1.0);
    let sharpest = sharpest.clamp(1.0, 16.0);
    // The warp reads two by two texels at each of its two by two samples of a device pixel.
    // Glyphs four times as fine turn that into their exact coverage of the pixel; at the
    // resolution of the device they would be blurred. Large glyphs hardly show it, and
    // Chrome itself resamples device resolution glyphs under a projection.
    let affine = dui_layout::transform::affine(&warp.plane).is_some();
    let detail = if affine && f64::from(f32::from(line.font_size)) * sharpest <= 200.0 {
        4.0
    } else {
        1.0
    };
    (((sharpest * detail).min(most) * 64.0).ceil() / 64.0) as f32
}

/// The line's glyphs at `raster` pixels per px that reach `shown`, the visible local area.
fn visible_glyphs(
    line: &ShapedLine,
    fonts: &dyn gpui::PlatformTextSystem,
    placed: &Placed,
    raster: f32,
    shown: warp_raster::Rect,
) -> Vec<Glyph> {
    let k = f64::from(raster);
    let mut glyphs = Vec::new();
    for run in &line.runs {
        for glyph in &run.glyphs {
            let params = RenderGlyphParams {
                font_id: run.font_id,
                glyph_id: glyph.id,
                font_size: line.font_size,
                subpixel_variant: point(0, 0),
                scale_factor: raster,
                is_emoji: glyph.is_emoji,
                subpixel_rendering: false,
                dilation: 0,
            };
            let Ok(rect) = fonts.glyph_raster_bounds(&params) else {
                continue;
            };
            let (w, h) = (i64::from(rect.size.width.0), i64::from(rect.size.height.0));
            if w <= 0 || h <= 0 {
                continue;
            }
            let x = (f64::from(f32::from(glyph.position.x)) * k).round() as i64
                + i64::from(rect.origin.x.0);
            let y = (f64::from(f32::from(glyph.position.y)) * k).round() as i64
                + i64::from(rect.origin.y.0);
            let at = [x, y, x + w, y + h];
            // A long line is mostly outside the window.
            let [l, t, r, b] = at.map(|value| value as f64 / k);
            let (left, baseline) = (placed.left, placed.baseline);
            if left + r < shown.0
                || left + l > shown.0 + shown.2
                || baseline + b < shown.1
                || baseline + t > shown.1 + shown.3
            {
                continue;
            }
            glyphs.push(Glyph {
                params,
                raster: rect,
                at,
            });
        }
    }
    glyphs
}

/// The cache key of a group of glyphs at `k` pixels per px in the `ink` color.
fn group_key(glyphs: &[Glyph], bounds: Extent, (k, font_size): (f64, Pixels), ink: [u8; 4]) -> Key {
    let mut key = Key(vec![0, u64::from(u32::from_be_bytes(ink))]);
    key.exact([k, f64::from(f32::from(font_size))]);
    for glyph in glyphs {
        key.0.extend([
            glyph.params.font_id.0 as u64,
            u64::from(glyph.params.glyph_id.0),
            (glyph.at[0] - bounds[0]) as u64,
            (glyph.at[1] - bounds[1]) as u64,
        ]);
    }
    key
}

/// The BGRA pixels of a group of glyphs within `bounds`: coverage glyphs in the `ink`
/// color, color glyphs as they are, the more opaque one where they overlap.
fn compose(
    glyphs: &[Glyph],
    bounds: Extent,
    fonts: &dyn gpui::PlatformTextSystem,
    [r, g, b, a]: [u8; 4],
) -> Vec<u8> {
    let (w, h) = (bounds[2] - bounds[0], bounds[3] - bounds[1]);
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    for glyph in glyphs {
        let Ok((dimensions, bytes)) = fonts.rasterize_glyph(&glyph.params, glyph.raster) else {
            continue;
        };
        let (gw, gh) = (
            i64::from(dimensions.width.0),
            i64::from(dimensions.height.0),
        );
        let color_glyph = bytes.len() as i64 == gw * gh * 4;
        for row in 0..gh {
            for column in 0..gw {
                let dx = glyph.at[0] - bounds[0] + column;
                let dy = glyph.at[1] - bounds[1] + row;
                if dx < 0 || dy < 0 || dx >= w || dy >= h {
                    continue;
                }
                let out = ((dy * w + dx) * 4) as usize;
                if color_glyph {
                    let source = ((row * gw + column) * 4) as usize;
                    if let Some(texel) = bytes.get(source..source + 4)
                        && texel[3] > pixels[out + 3]
                    {
                        pixels[out..out + 4].copy_from_slice(texel);
                    }
                } else if let Some(&coverage) = bytes.get((row * gw + column) as usize) {
                    let alpha = ((u16::from(coverage) * u16::from(a) + 127) / 255) as u8;
                    if alpha > pixels[out + 3] {
                        pixels[out..out + 4].copy_from_slice(&[b, g, r, alpha]);
                    }
                }
            }
        }
    }
    pixels
}

/// Groups glyphs into runs that each fit in one raster.
fn glyph_groups(glyphs: Vec<Glyph>) -> Vec<(Extent, Vec<Glyph>)> {
    let fits = |[x0, y0, x1, y1]: Extent| {
        let (w, h) = (x1 - x0, y1 - y0);
        let side = i64::from(warp_raster::MAX_DIMENSION);
        w <= side && h <= side && w * h <= warp_raster::MAX_PIXELS as i64
    };
    let mut groups: Vec<(Extent, Vec<Glyph>)> = Vec::new();
    for glyph in glyphs {
        let at = glyph.at;
        if let Some((bounds, group)) = groups.last_mut() {
            let joined = [
                bounds[0].min(at[0]),
                bounds[1].min(at[1]),
                bounds[2].max(at[2]),
                bounds[3].max(at[3]),
            ];
            if fits(joined) {
                *bounds = joined;
                group.push(glyph);
                continue;
            }
        }
        groups.push((at, vec![glyph]));
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn a_long_line_is_split_into_rasters_that_fit() {
        // `scale(2.2, 1)` at two device px: a 991px line needs 4360 px, over the limit.
        let glyphs = (0..100)
            .map(|index| Glyph {
                params: RenderGlyphParams {
                    font_id: gpui::FontId(0),
                    glyph_id: gpui::GlyphId(index),
                    font_size: px(20.0),
                    subpixel_variant: point(0, 0),
                    scale_factor: 4.4,
                    is_emoji: false,
                    subpixel_rendering: false,
                    dilation: 0,
                },
                raster: Bounds::default(),
                at: [i64::from(index) * 44, -60, i64::from(index) * 44 + 40, 10],
            })
            .collect();
        let groups = glyph_groups(glyphs);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups.iter().map(|group| group.1.len()).sum::<usize>(), 100);
        for (bounds, _) in groups {
            assert!(bounds[2] - bounds[0] <= i64::from(warp_raster::MAX_DIMENSION));
        }
    }
}
