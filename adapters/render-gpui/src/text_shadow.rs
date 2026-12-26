//! Glyph shadows for both GPUI front ends. The line has already been shaped
//! and positioned. Only its coverage is filtered, never the foreground ink.
use dui_core::source_model as sm;
use gpui::{
    App, Bounds, Corners, DevicePixels, Global, Pixels, PlatformTextSystem, Point,
    RenderGlyphParams, RenderImage, SUBPIXEL_VARIANTS_X, ShapedLine, Window, point, px, size,
};
use image::{GrayImage, RgbaImage};
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    sync::Arc,
};

mod line_ink;
#[cfg(test)]
pub(crate) use line_ink::GlyphPicture;
pub(crate) use line_ink::{LineInk, line_ink};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub color: Option<u32>,
}

/// Conversion is all-or-nothing. Missing font or viewport bases must not turn
/// an unknown list into a partial, differently ordered effect.
pub fn resolve(
    layers: &[sm::TextShadowLayer],
    length: impl Fn(&sm::Length) -> Option<f32>,
    color: impl Fn(&str) -> Option<u32>,
) -> Option<Arc<[Layer]>> {
    if layers.len() > sm::MAX_TEXT_SHADOWS {
        return None;
    }
    let px = |sum: &sm::LengthSum| {
        sum.resolve(|term| {
            let share = term.unit == sm::LengthUnit::Percent;
            (!share).then(|| length(term).map(f64::from))?
        })
        .map(|px| px as f32)
        .filter(|px| px.is_finite())
    };
    layers
        .iter()
        .map(|layer| {
            Some(Layer {
                x: px(&layer.x)?,
                y: px(&layer.y)?,
                blur: px(&layer.blur).filter(|b| *b >= 0.)?,
                color: match layer.color.as_deref() {
                    Some(hex) => Some(color(hex)?),
                    None => None,
                },
            })
        })
        .collect()
}

/// Use the platform instance that shaped this window's lines. Font ids are
/// local to its text system, including fonts registered after app launch.
pub fn install(cx: &mut App, fonts: Arc<dyn PlatformTextSystem>) {
    install_for_layout(fonts.clone());
    cx.set_global(ShadowPainter {
        fonts,
        cache: RefCell::default(),
        reported: RefCell::default(),
    });
}

thread_local! {
    /// The installed platform text system, for text measurement that runs without the app.
    static INSTALLED: RefCell<Option<Arc<dyn PlatformTextSystem>>> = const { RefCell::new(None) };
}

pub(crate) fn install_for_layout(fonts: Arc<dyn PlatformTextSystem>) {
    INSTALLED.with(|installed| *installed.borrow_mut() = Some(fonts));
}

/// The platform text system the app installed, read outside an app context.
pub fn installed_fonts() -> Option<Arc<dyn PlatformTextSystem>> {
    INSTALLED.with(|installed| installed.borrow().clone())
}

/// Register the bundled font without opening a window or connecting to a display.
#[cfg(all(test, not(target_family = "wasm")))]
pub(crate) fn install_for_test() {
    #[cfg(target_os = "macos")]
    let fonts = gpui_platform_apple::AppleTextSystem::new();
    #[cfg(not(target_os = "macos"))]
    let fonts = gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts("Roboto");
    fonts
        .add_fonts(vec![std::borrow::Cow::Borrowed(
            damascene_fonts_roboto::ROBOTO_REGULAR,
        )])
        .expect("the bundled font");
    install_for_layout(Arc::new(fonts));
}

/// The platform text system that shaped this window's lines, for other modules that read
/// glyph coverage.
pub fn platform_fonts(cx: &App) -> Option<Arc<dyn PlatformTextSystem>> {
    cx.try_global::<ShadowPainter>()
        .map(|painter| painter.fonts.clone())
}

/// The capture harness can add raster failures to its structured paint report.
pub struct ShadowFailureHandler(pub Box<dyn Fn(&'static str)>);
impl Global for ShadowFailureHandler {}

struct ShadowPainter {
    fonts: Arc<dyn PlatformTextSystem>,
    cache: RefCell<Cache>,
    reported: RefCell<BTreeSet<&'static str>>,
}
impl Global for ShadowPainter {}

// Bound both temporary allocations and retained images on the single-threaded viewer.
const PIXELS: usize = 4 * 1024 * 1024;
const MAX_DIMENSION: i32 = 4096;
const MAX_GLYPHS: usize = 4096;

#[derive(Default)]
struct Cache {
    retained_pixels: usize,
    entries: HashMap<Key, Option<Arc<Sprite>>>,
}

#[derive(Hash, PartialEq, Eq)]
struct Key {
    glyphs: Vec<(RenderGlyphParams, i32, i32)>,
    // Device pixel rectangles of the decoration lines: left, top, width, height.
    lines: Vec<(i32, i32, i32, i32)>,
    // The color and the blur. The whole device pixels of the offset are applied at paint
    // time, so panning reuses the same cache entry.
    paint: (u32, u32),
}

struct Sprite {
    image: Arc<RenderImage>,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

fn area(width: i32, height: i32) -> Option<usize> {
    ((1..=MAX_DIMENSION).contains(&width) && (1..=MAX_DIMENSION).contains(&height))
        .then(|| width as usize * height as usize)
        .filter(|&count| count <= PIXELS)
}

fn coordinate(value: f32) -> Option<i32> {
    (value.abs() <= 1_000_000.).then(|| value.round() as i32)
}

/// The whole pixel a glyph starts in, and which of the shifts inside a pixel that glyphs are
/// drawn with comes closest. GPUI places the glyphs of text the same way.
pub(crate) fn quantized(x: f32) -> Option<(i32, u8)> {
    let steps = i32::from(SUBPIXEL_VARIANTS_X);
    let at = coordinate(x * steps as f32)?;
    Some((at.div_euclid(steps), at.rem_euclid(steps) as u8))
}

impl Key {
    /// `start` is where the line starts inside a device pixel.
    fn new(
        line: &ShapedLine,
        scale: f32,
        start: f32,
        lines: Vec<(i32, i32, i32, i32)>,
    ) -> Option<Self> {
        Self::of_glyphs(line, scale, start, lines, 0..usize::MAX)
    }

    /// The key of the glyphs `range` of the line, counted across its runs.
    fn of_glyphs(
        line: &ShapedLine,
        scale: f32,
        start: f32,
        lines: Vec<(i32, i32, i32, i32)>,
        range: std::ops::Range<usize>,
    ) -> Option<Self> {
        let mut glyphs = Vec::new();
        if !(0.0..=4096.).contains(&(f32::from(line.font_size) * scale)) {
            return None;
        }
        let all = line
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter().map(move |glyph| (run, glyph)));
        for (run, glyph) in all.skip(range.start).take(range.len()) {
            if glyphs.len() == MAX_GLYPHS {
                return None;
            }
            let (x, shift) = quantized(f32::from(glyph.position.x) * scale + start)?;
            let params = RenderGlyphParams {
                font_id: run.font_id,
                glyph_id: glyph.id,
                font_size: line.font_size,
                subpixel_variant: point(shift, 0),
                scale_factor: scale,
                is_emoji: glyph.is_emoji,
                subpixel_rendering: false,
                dilation: 0,
            };
            glyphs.push((
                params,
                x,
                coordinate(f32::from(line.ascent + glyph.position.y) * scale)?,
            ));
        }
        Some(Self {
            glyphs,
            lines,
            paint: (0, 0),
        })
    }

    fn mask(&self, fonts: &dyn PlatformTextSystem) -> Option<(GrayImage, i32, i32)> {
        let mut glyphs = Vec::new();
        let mut bounds = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        let mut budget = PIXELS;
        let mut include = |x: i32, y: i32, w: i32, h: i32| {
            budget = budget.checked_sub(area(w, h)?)?;
            bounds.0 = bounds.0.min(x);
            bounds.1 = bounds.1.min(y);
            bounds.2 = bounds.2.max(x.checked_add(w)?);
            bounds.3 = bounds.3.max(y.checked_add(h)?);
            Some(())
        };
        for (params, x, y) in &self.glyphs {
            let rect = fonts.glyph_raster_bounds(params).ok()?;
            let (w, h) = (rect.size.width.0, rect.size.height.0);
            if w == 0 || h == 0 {
                continue;
            }
            let left = x.checked_add(rect.origin.x.0)?;
            let top = y.checked_add(rect.origin.y.0)?;
            // GPUI draws a glyph shifted inside a pixel on a bitmap one pixel wider.
            let shifted = i32::from(params.subpixel_variant.x > 0);
            include(left, top, w.checked_add(shifted)?, h)?;
            glyphs.push((params, rect, left, top));
        }
        for &(x, y, w, h) in &self.lines {
            include(x, y, w, h)?;
        }
        let (left, top, right, bottom) = bounds;
        if right <= left || bottom <= top {
            // A line of spaces without decorations has no ink.
            return Some((GrayImage::new(0, 0), 0, 0));
        }
        let (w, h) = (right.checked_sub(left)?, bottom.checked_sub(top)?);
        area(w, h)?;
        let mut mask = GrayImage::new(w as u32, h as u32);
        for (params, rect, x, y) in glyphs {
            let (dimensions, bytes) = fonts.rasterize_glyph(params, rect).ok()?;
            blit(&mut mask, x - left, y - top, dimensions, &bytes)?;
        }
        for &(x, y, w, h) in &self.lines {
            for row in y..y + h {
                for col in x..x + w {
                    mask[((col - left) as u32, (row - top) as u32)].0[0] = 255;
                }
            }
        }
        Some((mask, left, top))
    }
}

// Some platforms rasterize coverage as a single channel, others supply
// four-channel color glyphs. In either case only alpha belongs in a shadow.
fn blit(
    mask: &mut GrayImage,
    x: i32,
    y: i32,
    dimensions: gpui::Size<DevicePixels>,
    bytes: &[u8],
) -> Option<()> {
    let (w, h) = (dimensions.width.0, dimensions.height.0);
    let count = area(w, h)?;
    let channels = if bytes.len() == count {
        1
    } else if bytes.len() == count * 4 {
        4
    } else {
        return None;
    };
    for row in 0..h {
        for col in 0..w {
            let alpha = bytes[((row * w + col) as usize + 1) * channels - 1];
            let Some(dst) = mask.get_pixel_mut_checked((x + col) as u32, (y + row) as u32) else {
                if alpha == 0 {
                    continue;
                }
                return None;
            };
            let previous = u32::from(dst.0[0]);
            dst.0[0] = (previous + ((255 - previous) * u32::from(alpha) + 127) / 255) as u8;
        }
    }
    Some(())
}

fn tint(mask: &GrayImage, padding: u32, sigma: f32, color: u32) -> RgbaImage {
    let mut alpha = GrayImage::new(mask.width() + 2 * padding, mask.height() + 2 * padding);
    image::imageops::replace(&mut alpha, mask, padding.into(), padding.into());
    // At this scale even the first neighbouring sample rounds to zero in u8.
    let blurred = if sigma < 0.2 {
        alpha
    } else if sigma < 8. {
        // The box blurs below are a poor bell curve at these sizes.
        image::imageops::blur(&alpha, sigma)
    } else {
        image::imageops::fast_blur(&alpha, sigma)
    };
    let [r, g, b, a] = color.to_be_bytes();
    // GPUI's image atlas uses straight-alpha BGRA pixels.
    RgbaImage::from_fn(blurred.width(), blurred.height(), |x, y| {
        let coverage = u16::from(blurred[(x, y)].0[0]);
        image::Rgba([b, g, r, ((coverage * u16::from(a) + 127) / 255) as u8])
    })
}

impl ShadowPainter {
    /// The picture of one shadow, or `None` when it has no ink.
    fn sprite(&self, key: Key, window: &mut Window) -> Result<Option<Arc<Sprite>>, &'static str> {
        const TOO_LARGE: &str = "text shadow mask is unavailable or exceeds raster limits";
        if let Some(sprite) = self.cache.borrow().entries.get(&key) {
            return Ok(sprite.clone());
        }
        let (mask, x, y) = key.mask(self.fonts.as_ref()).ok_or(TOO_LARGE)?;
        if mask.is_empty() {
            return Ok(None);
        }
        let (color, bits) = key.paint;
        let sigma = f32::from_bits(bits);
        let padding = coordinate((3. * sigma).ceil()).ok_or(TOO_LARGE)?;
        let width = mask.width() as i32 + 2 * padding;
        let height = mask.height() as i32 + 2 * padding;
        let pixels = area(width, height).ok_or(TOO_LARGE)?;
        let bitmap = tint(&mask, padding as u32, sigma, color);
        let image = Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
            bitmap
        )]));
        let sprite = Some(Arc::new(Sprite {
            image,
            x: x - padding,
            y: y - padding,
            width: width as u32,
            height: height as u32,
        }));
        let mut cache = self.cache.borrow_mut();
        if cache.retained_pixels + pixels > PIXELS || cache.entries.len() >= 256 {
            for sprite in cache.entries.drain().filter_map(|(_, sprite)| sprite) {
                let _ = window.drop_image(sprite.image.clone());
            }
            cache.retained_pixels = 0;
        }
        cache.retained_pixels += pixels;
        cache.entries.insert(key, sprite.clone());
        Ok(sprite)
    }
}

/// The glyph coverage of a shaped line at `scale` device pixels per CSS pixel, and the
/// device offset of its top-left corner from the line origin.
pub(crate) fn coverage(line: &ShapedLine, scale: f32, cx: &App) -> Option<(GrayImage, i32, i32)> {
    coverage_from(line, scale, 0.0, cx)
}

/// The coverage of a line that starts this far inside a device pixel.
pub(crate) fn coverage_from(
    line: &ShapedLine,
    scale: f32,
    start: f32,
    cx: &App,
) -> Option<(GrayImage, i32, i32)> {
    let painter = cx.try_global::<ShadowPainter>()?;
    Key::new(line, scale, start, Vec::new())?.mask(painter.fonts.as_ref())
}

/// The coverage of glyphs that each stand at a device pixel of their own, and the pixel of its
/// top-left corner.
pub(crate) fn glyph_mask(
    glyphs: Vec<(RenderGlyphParams, i32, i32)>,
    fonts: &dyn PlatformTextSystem,
) -> Option<(GrayImage, i32, i32)> {
    let key = Key {
        glyphs,
        lines: Vec::new(),
        paint: (0, 0),
    };
    (key.glyphs.len() <= MAX_GLYPHS)
        .then(|| key.mask(fonts))
        .flatten()
}

/// [`coverage_from`] of the glyphs `range` of the line, counted across its runs. `place` is the
/// scale and where the line starts inside a pixel.
pub(crate) fn coverage_of(
    line: &ShapedLine,
    (scale, start): (f32, f32),
    cx: &App,
    range: std::ops::Range<usize>,
) -> Option<(GrayImage, i32, i32)> {
    let painter = cx.try_global::<ShadowPainter>()?;
    Key::of_glyphs(line, scale, start, Vec::new(), range)?.mask(painter.fonts.as_ref())
}

pub struct Shadows<'a> {
    pub layers: &'a [Layer],
    pub scale: f32,
    pub ink: u32,
    pub opacity: f32,
    pub decorations: Vec<(i32, i32, i32, i32)>,
}

impl Shadows<'_> {
    pub fn paint(&self, line: &ShapedLine, origin: Point<Pixels>, window: &mut Window, cx: &App) {
        if self.layers.is_empty() || self.opacity <= 0. {
            return;
        }
        let Some(painter) = cx.try_global::<ShadowPainter>() else {
            eprintln!("unrenderable textShadow: missing platform text system");
            return;
        };
        if let Err(reason) = self.try_paint(line, origin, window, painter)
            && painter.reported.borrow_mut().insert(reason)
        {
            eprintln!("unrenderable textShadow: {reason}");
            if let Some(handler) = cx.try_global::<ShadowFailureHandler>() {
                (handler.0)(reason);
            }
        }
    }

    fn try_paint(
        &self,
        line: &ShapedLine,
        origin: Point<Pixels>,
        window: &mut Window,
        painter: &ShadowPainter,
    ) -> Result<(), &'static str> {
        let device = window.scale_factor();
        for layer in self.layers {
            let color = crate::color_filter::apply_u32(layer.color.unwrap_or(self.ink));
            let alpha = (f32::from(color as u8) * self.opacity.clamp(0., 1.)).round() as u8;
            if alpha == 0 {
                continue;
            }
            let sigma = layer.blur * self.scale * device * 0.5;
            let x = layer.x * self.scale;
            let y = layer.y * self.scale;
            if !x.is_finite() || !y.is_finite() || !sigma.is_finite() || sigma < 0. {
                return Err("invalid projected text shadow");
            }
            // The glyphs of a shadow stand on whole pixels as those of the text do, and keep
            // their place inside a pixel along the line.
            let start = (f32::from(origin.x) + x) * device;
            let ascent = f32::from(line.ascent) * device;
            let baseline = ((f32::from(origin.y) + y) * device + ascent).round();
            let (left, top) = (start.floor(), baseline - ascent.round());
            let mut key = Key::new(line, device, start - left, self.decorations.clone())
                .ok_or("text shadow line exceeds raster limits")?;
            key.paint = ((color & 0xffffff00) | u32::from(alpha), sigma.to_bits());
            let Some(sprite) = painter.sprite(key, window)? else {
                continue;
            };
            let bounds = Bounds {
                origin: point(
                    px((left + sprite.x as f32) / device),
                    px((top + sprite.y as f32) / device),
                ),
                size: size(
                    px(sprite.width as f32 / device),
                    px(sprite.height as f32 / device),
                ),
            };
            if crate::transform::active() {
                crate::transform::image(
                    window,
                    bounds,
                    bounds,
                    Corners::default(),
                    sprite.image.clone(),
                );
                continue;
            }
            let image = sprite.image.clone();
            crate::pen::image(window, (bounds, bounds), Corners::default(), image)
                .map_err(|_| "text shadow atlas upload failed")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_combines_gray_and_emoji_alpha_without_copying_ink() {
        let mut mask = GrayImage::new(3, 1);
        let two = size(DevicePixels(2), DevicePixels(1));
        blit(&mut mask, 0, 0, two, &[255, 128]).expect("gray glyph");
        blit(&mut mask, 1, 0, two, &[12, 34, 56, 128, 99, 88, 77, 64]).expect("emoji");
        assert_eq!(mask.as_raw(), &[255, 192, 64]);
        assert!(blit(&mut mask, 0, 0, two, &[2, 3, 4]).is_none());
        assert!(blit(&mut mask, 2, 0, two, &[0, 255]).is_none());
        assert!(blit(&mut mask, 2, 0, two, &[0, 0]).is_some());
    }

    #[test]
    fn tint_keeps_straight_bgra_and_blur_spreads_only_coverage() {
        let mask = GrayImage::from_raw(2, 1, vec![255, 128]).expect("mask");
        for sigma in [0., f32::MIN_POSITIVE] {
            let ink = tint(&mask, 0, sigma, 0x12345680);
            assert_eq!(ink[(0, 0)].0, [0x56, 0x34, 0x12, 128]);
            assert_eq!(ink[(1, 0)].0, [0x56, 0x34, 0x12, 64]);
        }
        for sigma in [1., 4.] {
            let mask = GrayImage::from_pixel(6, 6, image::Luma([255]));
            let blur = tint(&mask, 12, sigma, 0x112233ff);
            assert_eq!(blur.dimensions(), (30, 30));
            assert_eq!(blur[(0, 0)].0[3], 0);
            let outside = blur[(11, 14)].0;
            assert_eq!(&outside[..3], &[0x33, 0x22, 0x11]);
            assert!(outside[3] > 0 && outside[3] < blur[(14, 14)].0[3]);
        }
    }

    #[test]
    fn shadow_limits_reject_oversized_buffers_and_nonfinite_projection() {
        assert_eq!(area(2048, 2048), Some(PIXELS));
        for (w, h) in [
            (0, 1),
            (1, -1),
            (4097, 1),
            (2049, 2048),
            (i32::MAX, i32::MAX),
        ] {
            assert_eq!(area(w, h), None);
        }
        for n in [f32::NAN, f32::INFINITY, -1e10] {
            assert_eq!(coordinate(n), None);
        }
    }

    #[test]
    fn glyphs_keep_their_place_inside_a_pixel() {
        assert_eq!(quantized(3.0), Some((3, 0)));
        assert_eq!(quantized(3.3), Some((3, 1)));
        assert_eq!(quantized(3.9), Some((4, 0)));
        assert_eq!(quantized(-0.3), Some((-1, 3)));
        assert_eq!(quantized(f32::NAN), None);
    }
}
