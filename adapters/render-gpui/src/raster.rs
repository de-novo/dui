//! A bounded CPU raster at device resolution for paint that GPUI cannot composite itself:
//! fill and mask layers seen through a coverage, glyph coverage filled with a background,
//! and effect groups. Pixels are premultiplied sRGB in `[0, 1]`, the space GPUI blends in.
//!
//! Layers reuse the tile geometry of [`crate::fill_layers::tiles`] and the gradient colours
//! of [`crate::gradient::sampler`], so a layer lands on the same device pixels the GPU path
//! paints.
use crate::vector_image::{Natural, Vector};
use crate::warp_raster::Sampling;
use crate::{
    RValue, RenderEnv, fill_layers, gradient, image_part, parse_color, pixels_f32, shared,
};
use gpui::{Bounds, Pixels, RenderImage, Window, point, px};
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

mod area;
pub(crate) use area::{Place, mix};

/// The most device pixels one raster may hold.
pub(crate) const MAX_PIXELS: usize = 4 * 1024 * 1024;
pub(crate) const MAX_SIDE: i32 = 4096;
/// The most tiles one layer may draw into a raster.
const MAX_TILES: usize = 65_536;

pub(crate) type Pixel = [f32; 4];

pub(crate) struct Raster {
    /// The device pixel of the top-left sample.
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) scale: f32,
    pub(crate) place: Place,
    pub(crate) pixels: Vec<Pixel>,
}

pub(crate) fn premultiply([red, green, blue, alpha]: Pixel) -> Pixel {
    [red * alpha, green * alpha, blue * alpha, alpha]
}

pub(crate) fn over(destination: &mut Pixel, source: Pixel) {
    let keep = 1.0 - source[3];
    for (out, value) in destination.iter_mut().zip(source) {
        *out = value + *out * keep;
    }
}

pub(crate) fn color_pixel(color: u32) -> Pixel {
    let [red, green, blue, alpha] = color.to_be_bytes().map(|byte| f32::from(byte) / 255.0);
    premultiply([red, green, blue, alpha])
}

impl Raster {
    /// The device pixels that cover `bounds`, or `None` beyond the limits.
    pub(crate) fn new(bounds: Bounds<Pixels>, scale: f32) -> Option<Self> {
        Self::placed(bounds, scale, Place::default())
    }

    /// [`Raster::new`] with its device pixels at `place`.
    pub(crate) fn placed(bounds: Bounds<Pixels>, scale: f32, place: Place) -> Option<Self> {
        let device =
            |at: Pixels, origin: f64| f64::from(pixels_f32(at)) * f64::from(scale) + origin;
        let left = (device(bounds.left(), place.x) + area::WHOLE).floor();
        let top = (device(bounds.top(), place.y) + area::WHOLE).floor();
        let right = (device(bounds.right(), place.x) - area::WHOLE).ceil();
        let bottom = (device(bounds.bottom(), place.y) - area::WHOLE).ceil();
        if ![left, top, right, bottom].iter().all(|v| v.abs() < 1.0e7) {
            return None;
        }
        let (width, height) = ((right - left) as i32, (bottom - top) as i32);
        if width <= 0 || height <= 0 || width > MAX_SIDE || height > MAX_SIDE {
            return None;
        }
        let count = width as usize * height as usize;
        (count <= MAX_PIXELS).then(|| Self {
            left: left as i32,
            top: top as i32,
            width,
            height,
            scale,
            place,
            pixels: vec![[0.0; 4]; count],
        })
    }

    /// A raster over a coverage mask whose top-left device pixel is `(left, top)`.
    pub(crate) fn over_mask(mask: &image::GrayImage, (left, top): (i32, i32), device: f32) -> Self {
        Self {
            left,
            top,
            width: mask.width() as i32,
            height: mask.height() as i32,
            scale: device,
            place: Place::default(),
            pixels: vec![[0.0; 4]; mask.len()],
        }
    }

    pub(crate) fn empty_like(&self) -> Self {
        Self {
            pixels: vec![[0.0; 4]; self.pixels.len()],
            ..*self
        }
    }

    /// The pixels as a PNG file.
    pub(crate) fn png(&self) -> Option<Vec<u8>> {
        let mut bytes = Vec::with_capacity(self.pixels.len() * 4);
        for &[red, green, blue, alpha] in &self.pixels {
            let straight = |value: f32| if alpha > 0.0 { value / alpha } else { 0.0 };
            let channels = [straight(red), straight(green), straight(blue), alpha];
            bytes.extend(channels.map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
        let mut png = Vec::new();
        image::ImageEncoder::write_image(
            image::codecs::png::PngEncoder::new(&mut png),
            &bytes,
            self.width as u32,
            self.height as u32,
            image::ExtendedColorType::Rgba8,
        )
        .ok()?;
        Some(png)
    }

    /// Straight-alpha BGRA, the byte order GPUI's sprite atlas expects.
    pub(crate) fn straight(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.pixels.len() * 4);
        for &[red, green, blue, alpha] in &self.pixels {
            let straight = |value: f32| {
                if alpha <= 0.0 {
                    0
                } else {
                    ((value / alpha).clamp(0.0, 1.0) * 255.0).round() as u8
                }
            };
            bytes.extend_from_slice(&[
                straight(blue),
                straight(green),
                straight(red),
                (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
            ]);
        }
        bytes
    }

    /// The pixels as a sprite.
    pub(crate) fn image(&self) -> Option<Arc<RenderImage>> {
        let (width, height) = (self.width as u32, self.height as u32);
        let buffer = image::RgbaImage::from_raw(width, height, self.straight())?;
        Some(Arc::new(RenderImage::new(smallvec::SmallVec::from_elem(
            image::Frame::new(buffer),
            1,
        ))))
    }
}

type Sprites = Vec<Arc<RenderImage>>;
/// A model property and why it could not be drawn.
pub(crate) type Failure = (&'static str, &'static str);
/// A rasterized SVG tile: width, height and straight BGRA bytes.
type SvgTile = Option<(u32, u32, Arc<[u8]>)>;

const CACHE_ENTRIES: usize = 2048;
const CACHE_PIXELS: usize = 2 * MAX_PIXELS;

#[derive(Default)]
struct Cache {
    pixels: usize,
    tick: u64,
    entries: BTreeMap<String, (u64, Option<Entry>)>,
}

impl Cache {
    /// Drops least recently used entries until `incoming` more pixels fit.
    fn make_room(&mut self, incoming: usize) {
        while !self.entries.is_empty()
            && (self.entries.len() >= CACHE_ENTRIES || self.pixels + incoming > CACHE_PIXELS)
        {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (tick, _))| *tick)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            if let Some((_, Some(Some((image, _, pixels))))) = self.entries.remove(&oldest) {
                self.pixels = self.pixels.saturating_sub(pixels);
                discard(image);
            }
        }
    }
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::default();
    // Atlas sprites that left a cache, dropped once the frames that drew them are shown.
    static DISCARDED: RefCell<(Sprites, Sprites)> =
        const { RefCell::new((Vec::new(), Vec::new())) };
    // Paint failures not yet handed to the capture report, and those already reported.
    static FAILURES: RefCell<(Vec<Failure>, BTreeSet<Failure>)> =
        const { RefCell::new((Vec::new(), BTreeSet::new())) };
    // The failures of the card being painted, see `collect`.
    static CARD: RefCell<Option<Vec<Failure>>> = const { RefCell::new(None) };
}

/// Hands an image that left a cache back to the atlas two frames from now.
pub(crate) fn discard(image: Arc<RenderImage>) {
    DISCARDED.with(|discarded| discarded.borrow_mut().0.push(image));
}

/// Makes sure the discarded images leave the atlas in a window that does not call
/// [`release`] itself. The frame being painted is shown after the first of the two waits.
pub(crate) fn release_later(window: &mut Window) {
    window.on_next_frame(|window, _| window.on_next_frame(|window, _| release(window)));
}

/// Call once at the start of each frame.
pub(crate) fn release(window: &mut Window) {
    let old = DISCARDED.with(|discarded| {
        let mut discarded = discarded.borrow_mut();
        let recent = std::mem::take(&mut discarded.0);
        std::mem::replace(&mut discarded.1, recent)
    });
    for image in old {
        let _ = window.drop_image(image);
    }
}

/// Receives each paint the CPU raster could not draw, as a model property and a reason,
/// so the capture report lists it.
pub struct EffectFailureHandler(pub Box<dyn Fn(&'static str, &'static str)>);
impl gpui::Global for EffectFailureHandler {}

/// Records a paint of `property` the CPU raster could not draw. Each reason is reported
/// once.
pub(crate) fn report(property: &'static str, reason: &'static str) {
    CARD.with(|card| {
        if let Some(card) = card.borrow_mut().as_mut()
            && !card.contains(&(property, reason))
        {
            card.push((property, reason));
        }
    });
    FAILURES.with(|failures| {
        let mut failures = failures.borrow_mut();
        if failures.1.insert((property, reason)) {
            eprintln!("unrenderable {property}: {reason}");
            failures.0.push((property, reason));
        }
    });
}

/// Runs `paint` and returns the failures it recorded, each once, also those reported
/// before: what one viewer card could not draw in this frame.
pub(crate) fn collect<R>(paint: impl FnOnce() -> R) -> (R, Vec<Failure>) {
    let outer = CARD.with(|card| card.replace(Some(Vec::new())));
    let result = paint();
    let failures = CARD.with(|card| card.replace(outer)).unwrap_or_default();
    (result, failures)
}

/// The failures recorded since the last call.
fn take_reports() -> Vec<(&'static str, &'static str)> {
    FAILURES.with(|failures| std::mem::take(&mut failures.borrow_mut().0))
}

/// Hands the failures recorded since the last call to the [`EffectFailureHandler`].
/// Call after painting a frame.
pub(crate) fn forward(cx: &gpui::App) {
    let reports = take_reports();
    if let Some(handler) = cx.try_global::<EffectFailureHandler>() {
        for (property, reason) in reports {
            (handler.0)(property, reason);
        }
    }
}

/// The most pixels per CSS pixel that a raster over `area` can have.
pub(crate) fn finest_scale(area: Bounds<Pixels>) -> Option<f32> {
    let (width, height) = (pixels_f32(area.size.width), pixels_f32(area.size.height));
    if !(width.is_finite() && height.is_finite()) || width <= 0.0 || height <= 0.0 {
        return None;
    }
    // One extra device pixel on each axis for the phase of the origin.
    let side = (MAX_SIDE as f32 - 2.0) / width.max(height);
    let count = ((MAX_PIXELS as f32).sqrt() - 2.0) / (width * height).sqrt();
    Some(side.min(count))
}

/// The largest raster scale, at most `device`, at which `area` fits the limits. Paint over
/// the limit is drawn at a lower resolution rather than not at all.
pub(crate) fn fitting_scale(area: Bounds<Pixels>, device: f32) -> Option<f32> {
    let scale = device.min(finest_scale(area)?);
    (scale >= device / 8.0 && scale > 0.0).then_some(scale)
}

/// Splits `area` into the integer device offset it is painted at and the same area near
/// the origin, so a raster built for it does not depend on where the box is on screen.
pub(crate) fn local(area: Bounds<Pixels>, scale: f32) -> (Bounds<Pixels>, gpui::Point<Pixels>) {
    let offset = point(
        px((pixels_f32(area.left()) * scale).floor() / scale),
        px((pixels_f32(area.top()) * scale).floor() / scale),
    );
    (
        Bounds {
            origin: area.origin - offset,
            size: area.size,
        },
        offset,
    )
}

type Entry = Option<(Arc<RenderImage>, Bounds<Pixels>, usize)>;

/// Paints the raster `build` makes for `key`, moved by `offset`. A key names everything
/// the raster depends on, in the raster's own coordinates. `None` means the raster cannot
/// be built; that is remembered too.
pub(crate) fn paint_cached(
    key: String,
    offset: gpui::Point<Pixels>,
    window: &mut Window,
    build: impl FnOnce() -> Option<Raster>,
) -> Option<()> {
    paint_cached_with(key, offset, window, |_| build())
}

/// [`paint_cached`] whose `build` may use the window, for example to shape text.
pub(crate) fn paint_cached_with(
    key: String,
    offset: gpui::Point<Pixels>,
    window: &mut Window,
    build: impl FnOnce(&mut Window) -> Option<Raster>,
) -> Option<()> {
    paint_cached_sampled(key, (offset, Sampling::Supersampled), window, build)
}

/// [`paint_cached_with`] whose raster is resampled with `sampling` under a paint transform,
/// such as the raster of a box drawn as one layer.
pub(crate) fn paint_cached_sampled(
    key: String,
    (offset, sampling): (gpui::Point<Pixels>, Sampling),
    window: &mut Window,
    build: impl FnOnce(&mut Window) -> Option<Raster>,
) -> Option<()> {
    let image = cached_image(key, window, build)?;
    paint_at(image, (offset, sampling), window)
}

/// The cached raster for `key`, built when missing; `None` inside when it paints nothing.
pub(crate) fn cached_image(
    key: String,
    window: &mut Window,
    build: impl FnOnce(&mut Window) -> Option<Raster>,
) -> Option<Option<(Arc<RenderImage>, Bounds<Pixels>)>> {
    let _span = crate::pen::span::span("cached_image");
    let cached = CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.tick += 1;
        let tick = cache.tick;
        cache.entries.get_mut(&key).map(|entry| {
            entry.0 = tick;
            entry.1.clone()
        })
    });
    let entry = match cached {
        Some(entry) => entry,
        None => {
            let timer = std::time::Instant::now();
            let named: String = key.chars().take(160).collect();
            let built: Option<Entry> = build(window).map(|raster| {
                if timer.elapsed().as_secs_f64() > 0.0005 && std::env::var_os("COUNT").is_some() {
                    eprintln!(
                        "SLOW {:.1} ms {}x{} {named}",
                        timer.elapsed().as_secs_f64() * 1e3,
                        raster.width,
                        raster.height
                    );
                }
                if raster.pixels.iter().all(|pixel| pixel[3] <= 0.0) {
                    // Nothing to paint is a success with no sprite.
                    return None;
                }
                raster
                    .image()
                    .map(|image| (image, raster.bounds(), raster.pixels.len()))
            });
            if crate::turns::stopped() {
                return Some(None);
            }
            CACHE.with(|cache| {
                let mut cache = cache.borrow_mut();
                let pixels = built.as_ref().and_then(Option::as_ref).map_or(0, |e| e.2);
                if cache.entries.len() >= CACHE_ENTRIES || cache.pixels + pixels > CACHE_PIXELS {
                    release_later(window);
                }
                cache.make_room(pixels);
                cache.pixels += pixels;
                let tick = cache.tick;
                cache.entries.insert(key, (tick, built.clone()));
            });
            built
        }
    };
    Some(entry?.map(|(image, bounds, _)| (image, bounds)))
}

/// Paints a cached raster moved by `offset`; under a paint transform it is resampled.
pub(crate) fn paint_at(
    image: Option<(Arc<RenderImage>, Bounds<Pixels>)>,
    (offset, sampling): (gpui::Point<Pixels>, Sampling),
    window: &mut Window,
) -> Option<()> {
    let Some((image, bounds)) = image else {
        return Some(());
    };
    let image = crate::color_filter::image(image);
    let bounds = Bounds {
        origin: bounds.origin + offset,
        size: bounds.size,
    };
    if crate::transform::active() {
        crate::transform::raster_image(window, bounds, image, sampling);
        return Some(());
    }
    crate::pen::image(window, (bounds, bounds), gpui::Corners::default(), image).ok()
}

/// The colour of one paint across a tile.
pub(crate) enum Sampler {
    Solid(Pixel),
    Computed(gradient::PointColor),
    /// Straight BGRA bytes of an image stretched over the tile.
    Image {
        width: u32,
        height: u32,
        bytes: Arc<[u8]>,
        /// The texels next to an edge are those of the next tile, not the edge's own.
        repeats: bool,
    },
    /// A part of a picture stretched over the tile.
    Part(Box<image_part::Part>),
}

/// Whether tiles of this size do not begin and end on device pixels.
pub(crate) fn fractional((width, height): (f32, f32), scale: f32) -> bool {
    [width, height].iter().any(|side| {
        let side = side * scale;
        (side - side.round()).abs() > 1e-3
    })
}

/// A repeated gradient whose tiles do not fit whole device pixels. Browsers draw one tile
/// on the next larger number of pixels and repeat that image at the exact places.
fn gradient_tile(
    paint: &Value,
    (width, height): (f32, f32),
    scale: f32,
    env: &RenderEnv,
) -> Option<Sampler> {
    let side = |length: f32| ((length * scale - 1e-3).ceil() as u32).max(1);
    let (columns, rows) = (side(width), side(height));
    if columns as usize * rows as usize > MAX_PIXELS {
        return None;
    }
    Some(Sampler::Image {
        width: columns,
        height: rows,
        bytes: gradient::sample(paint, (width, height), (columns, rows), env)?.into(),
        repeats: true,
    })
}

impl Sampler {
    /// The premultiplied colour at a point of a `width` × `height` tile.
    pub(crate) fn sample(&self, x: f32, y: f32, width: f32, height: f32) -> Pixel {
        match self {
            Sampler::Solid(pixel) => *pixel,
            Sampler::Computed(colour) => premultiply(colour(x, y)),
            Sampler::Part(part) => part.sample(x, y, (width, height)),
            Sampler::Image {
                width: columns,
                height: rows,
                bytes,
                repeats,
            } => {
                // Bilinear filtering, as the GPU samples a sprite: the two texels around a
                // point along one side and the weight of the second.
                let around = |at: f32, count: u32| {
                    let at = at * count as f32 - 0.5;
                    if *repeats {
                        let first = at.floor();
                        let wrap = |index: f32| index.rem_euclid(count as f32) as u32;
                        (wrap(first), wrap(first + 1.0), at - first)
                    } else {
                        let at = at.clamp(0.0, count as f32 - 1.0);
                        let first = at.floor() as u32;
                        (first, (first + 1).min(count - 1), at - first as f32)
                    }
                };
                let (x0, x1, fx) = around(x / width, *columns);
                let (y0, y1, fy) = around(y / height, *rows);
                let texel = |x: u32, y: u32| {
                    let index = ((y * columns + x) * 4) as usize;
                    let byte = |offset: usize| f32::from(bytes[index + offset]) / 255.0;
                    premultiply([byte(2), byte(1), byte(0), byte(3)])
                };
                let mut out = [0.0; 4];
                for (weight, texel) in [
                    ((1.0 - fx) * (1.0 - fy), texel(x0, y0)),
                    (fx * (1.0 - fy), texel(x1, y0)),
                    ((1.0 - fx) * fy, texel(x0, y1)),
                    (fx * fy, texel(x1, y1)),
                ] {
                    for (out, value) in out.iter_mut().zip(texel) {
                        *out += weight * value;
                    }
                }
                out
            }
        }
    }
}

thread_local! {
    static SVG_TILES: RefCell<BTreeMap<String, SvgTile>> =
        const { RefCell::new(BTreeMap::new()) };
}
const SVG_TILE_CACHE: usize = 64;

thread_local! {
    static SVG_SPRITES: RefCell<BTreeMap<String, Arc<RenderImage>>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// The device pixels an SVG image of `width` by `height` is drawn with. One longer than a
/// texture is drawn smaller, by the same share on both sides.
pub(crate) fn svg_size((width, height): (f32, f32), scale: f32) -> (u32, u32) {
    let shrink = (MAX_SIDE as f32 / (width.max(height) * scale)).min(1.0);
    let side = |length: f32| (length * scale * shrink).round().max(1.0) as u32;
    (side(width), side(height))
}

/// An SVG image rasterized at the device size of its tile, so it stays as sharp as a
/// browser draws it.
fn svg_tile(reference: &Value, bytes: &[u8], columns: u32, rows: u32) -> Option<Sampler> {
    let key = format!("{columns}x{rows}:{reference}");
    let cached = SVG_TILES.with(|cache| cache.borrow().get(&key).cloned());
    let entry = match cached {
        Some(entry) => entry,
        None => {
            let entry = Vector::read(bytes)
                .and_then(|image| image.pixels(columns, rows))
                .map(|data| (columns, rows, Arc::<[u8]>::from(data)));
            SVG_TILES.with(|cache| {
                let mut cache = cache.borrow_mut();
                if cache.len() >= SVG_TILE_CACHE {
                    cache.clear();
                }
                cache.insert(key, entry.clone());
            });
            entry
        }
    };
    let (width, height, bytes) = entry?;
    Some(Sampler::Image {
        width,
        height,
        bytes,
        repeats: false,
    })
}

thread_local! {
    static NATURAL: RefCell<BTreeMap<String, Option<Natural>>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// The natural size of an image paint, at the painted scale.
pub(crate) fn intrinsic(paint: &Value, env: &RenderEnv) -> Option<Natural> {
    let scaled = |natural: Natural| Natural {
        size: image_part::of_size(paint, fill_layers::natural_size(paint, natural.size)),
        ..natural
    };
    if let Some(image) = crate::fill_paint_image(paint, env) {
        let size = image.size(0);
        return Some(scaled(Natural {
            size: (size.width.0 as f32, size.height.0 as f32),
            sized: true,
        }));
    }
    let reference = paint.get("reference")?;
    let key = reference.to_string();
    if let Some(natural) = NATURAL.with(|cache| cache.borrow().get(&key).copied()) {
        return natural.map(scaled);
    }
    let natural = crate::fill_image_bytes(reference, env)
        .and_then(|bytes| Vector::read(&bytes))
        .map(|image| image.natural());
    NATURAL.with(|cache| cache.borrow_mut().insert(key, natural));
    natural.map(scaled)
}

/// One tile of an image paint as a sprite: the decoded image, or an SVG file drawn at the
/// device size of the tile.
pub(crate) fn tile_image(
    paint: &Value,
    (width, height): (f32, f32),
    scale: f32,
    env: &RenderEnv,
    window: &mut Window,
) -> Option<Arc<RenderImage>> {
    let part = image_part::of(paint);
    if let (Some(image), None) = (crate::fill_paint_image(paint, env), part) {
        return Some(image);
    }
    intrinsic(paint, env)?;
    let (columns, rows) = svg_size((width, height), scale);
    let reference = paint.get("reference")?;
    let key = format!("{columns}x{rows}:{part:?}{reference}");
    if let Some(made) = SVG_SPRITES.with(|cache| cache.borrow().get(&key).cloned()) {
        return Some(made);
    }
    let made = match sampler(paint, width, height, scale, env)? {
        Sampler::Part(part) => part.sprite(columns, rows)?,
        Sampler::Solid(_) | Sampler::Computed(_) | Sampler::Image { .. } => {
            Vector::read(&crate::fill_image_bytes(reference, env)?)?.sprite(columns, rows)?
        }
    };
    let dropped = SVG_SPRITES.with(|cache| {
        let mut cache = cache.borrow_mut();
        let dropped = if cache.len() >= SVG_TILE_CACHE {
            std::mem::take(&mut *cache)
        } else {
            BTreeMap::new()
        };
        cache.insert(key, made.clone());
        dropped
    });
    if !dropped.is_empty() {
        dropped.into_values().for_each(discard);
        release_later(window);
    }
    Some(made)
}

/// How to colour one tile of a layer's paint, or `None` when the paint cannot be read.
pub(crate) fn sampler(
    paint: &Value,
    width: f32,
    height: f32,
    scale: f32,
    env: &RenderEnv,
) -> Option<Sampler> {
    match paint.get("kind").and_then(Value::as_str)? {
        "solid" => Some(Sampler::Solid(color_pixel(parse_color(
            paint.get("color")?.as_str()?,
        )?))),
        kind if gradient::is_gradient(Some(kind)) || kind == "ripple" => Some(Sampler::Computed(
            gradient::sampler(paint, width, height, env)?,
        )),
        "image" => {
            let Some(part) = image_part::of(paint) else {
                return picture(paint, (width, height), scale, env);
            };
            let whole = image_part::whole_size(part, (width, height));
            Some(Sampler::Part(Box::new(image_part::Part {
                picture: picture(paint, whole, scale, env)?,
                part,
                nearest: false,
            })))
        }
        _ => None,
    }
}

/// How to colour the whole picture of an image paint.
fn picture(paint: &Value, size: (f32, f32), scale: f32, env: &RenderEnv) -> Option<Sampler> {
    if let Some(image) = crate::fill_paint_image(paint, env) {
        let size = image.size(0);
        return Some(Sampler::Image {
            width: u32::try_from(size.width.0).ok()?,
            height: u32::try_from(size.height.0).ok()?,
            bytes: Arc::from(image.as_bytes(0)?),
            repeats: false,
        });
    }
    let reference = paint.get("reference")?;
    let bytes = crate::fill_image_bytes(reference, env)?;
    let (columns, rows) = svg_size(size, scale);
    svg_tile(reference, &bytes, columns, rows)
}

/// Paints one layer's tiles with `paint`, which receives the destination pixel and the
/// premultiplied layer colour. The layer is clipped to its clip box and to the border box
/// rounded by `radii`. `boxes` are the default origin and clip boxes.
#[allow(clippy::too_many_arguments)]
pub(crate) fn layer(
    raster: &mut Raster,
    layer: &Value,
    bounds: Bounds<Pixels>,
    values: &BTreeMap<String, RValue>,
    env: &RenderEnv,
    boxes: (&str, &str),
    radii: shared::EllipticalRadii,
    mut paint: impl FnMut(&mut Pixel, Pixel),
) -> Option<()> {
    let paint_value = layer.get("paint")?;
    let intrinsic = (paint_value.get("kind").and_then(Value::as_str) == Some("image"))
        .then(|| crate::layer_picture::natural(layer, env))
        .flatten();
    if paint_value.get("kind").and_then(Value::as_str) == Some("image") && intrinsic.is_none() {
        return None;
    }
    let visible = raster.bounds();
    let Some(tiles) = fill_layers::tiles(layer, bounds, values, env, boxes, intrinsic, visible)
    else {
        return Some(());
    };
    if tiles.xs.len().saturating_mul(tiles.ys.len()) > MAX_TILES {
        return None;
    }
    let tile = (tiles.width, tiles.height);
    let mut sampler = if fill_layers::is_computed(paint_value)
        && tiles.xs.len() * tiles.ys.len() > 1
        && fractional(tile, raster.scale)
    {
        gradient_tile(paint_value, tile, raster.scale, env)?
    } else {
        sampler(paint_value, tile.0, tile.1, raster.scale, env)?
    };
    let picture = if let Sampler::Part(part) = &mut sampler {
        part.nearest = crate::nearest::wanted(values);
        &mut part.picture
    } else {
        &mut sampler
    };
    if let Sampler::Image { bytes, .. } = picture
        && layer.get("filter").is_some()
    {
        let mut filtered = bytes.to_vec();
        crate::layer_picture::filter_layer(layer, &mut filtered);
        *bytes = filtered.into();
    }
    // An unclipped mask layer is still bounded by the raster, never by the border box.
    let clip_radii = if layer.get("clip").and_then(Value::as_str) == Some("noClip") {
        shared::EllipticalRadii::default()
    } else {
        radii
    };
    // The corners of an inner box are the inner corners of the border.
    let clip_radii = if clip_radii == shared::EllipticalRadii::default() {
        clip_radii
    } else {
        let kind = layer.get("clip").and_then(Value::as_str).unwrap_or(boxes.1);
        shared::background_area(values, bounds, kind).1
    };
    raster.for_each_in(tiles.clip, clip_radii, |pixel, (x, y), share| {
        // The last tile that starts at or before the point and still covers it.
        let start = |origins: &[f32], at: f32, extent: f32| {
            let index = origins.partition_point(|&origin| origin <= at);
            let origin = *origins.get(index.checked_sub(1)?)?;
            (at < origin + extent).then_some(origin)
        };
        let (Some(x0), Some(y0)) = (
            start(&tiles.xs, x, tiles.width),
            start(&tiles.ys, y, tiles.height),
        ) else {
            return;
        };
        let ink = sampler.sample(x - x0, y - y0, tiles.width, tiles.height);
        paint(pixel, ink.map(|value| value * share));
    });
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;
    use serde_json::json;

    #[test]
    fn each_card_collects_its_own_failures() {
        // reports-6: a failure reported for one card is listed for the next one too.
        let ((), first) = collect(|| {
            report("filter", "card test reason");
            report("filter", "card test reason");
        });
        let ((), second) = collect(|| report("filter", "card test reason"));
        assert_eq!(first, vec![("filter", "card test reason")]);
        assert_eq!(second, first);
        let ((), none) = collect(|| ());
        assert!(none.is_empty());
    }

    fn raster(width: f32, height: f32) -> Raster {
        Raster::new(
            Bounds {
                origin: point(px(0.0), px(0.0)),
                size: size(px(width), px(height)),
            },
            2.0,
        )
        .expect("raster")
    }

    #[test]
    fn large_effects_lower_their_scale_and_moved_ones_reuse_their_raster() {
        // A 1440×920 hero at device scale 2 is over the pixel limit at full resolution.
        let hero = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(1440.0), px(920.0)),
        };
        let scale = fitting_scale(hero, 2.0).expect("scale");
        assert!(scale < 2.0 && scale > 1.0);
        let raster = Raster::new(hero, scale).expect("fits");
        assert!(raster.pixels.len() <= MAX_PIXELS);
        assert_eq!(fitting_scale(hero, 1.0), Some(1.0));
        // Far beyond the limits is too coarse to draw.
        let huge = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(40_000.0), px(40_000.0)),
        };
        assert_eq!(fitting_scale(huge, 2.0), None);
        // The same box at two positions with the same pixel phase builds the same raster.
        let at = |x: f32, y: f32| Bounds {
            origin: point(px(x), px(y)),
            size: size(px(30.0), px(20.0)),
        };
        let (first, first_offset) = local(at(10.25, 3.0), 2.0);
        let (second, second_offset) = local(at(510.25, 803.0), 2.0);
        assert_eq!(first, second);
        assert_eq!(second_offset - first_offset, point(px(500.0), px(800.0)));
    }

    #[test]
    fn the_cache_keeps_recent_entries_within_its_budget() {
        let mut cache = Cache::default();
        let image = || {
            Raster::new(
                Bounds {
                    origin: point(px(0.0), px(0.0)),
                    size: size(px(1.0), px(1.0)),
                },
                1.0,
            )
            .and_then(|raster| raster.image())
            .expect("image")
        };
        for index in 0..CACHE_ENTRIES + 10 {
            cache.make_room(MAX_PIXELS);
            cache.tick += 1;
            cache.pixels += MAX_PIXELS;
            let entry = Some((image(), Bounds::default(), MAX_PIXELS));
            cache
                .entries
                .insert(format!("{index}"), (cache.tick, Some(entry)));
            assert!(cache.pixels <= CACHE_PIXELS);
        }
        let last = format!("{}", CACHE_ENTRIES + 9);
        assert!(cache.entries.contains_key(&last));
        assert!(!cache.entries.contains_key("0"));
        assert!(cache.entries.len() <= CACHE_ENTRIES);
        DISCARDED.with(|discarded| discarded.borrow_mut().0.clear());
    }

    #[test]
    fn rasters_cover_whole_device_pixels_and_respect_limits() {
        let raster = Raster::new(
            Bounds {
                origin: point(px(0.25), px(1.0)),
                size: size(px(10.0), px(5.0)),
            },
            2.0,
        )
        .expect("raster");
        assert_eq!(
            (raster.left, raster.top, raster.width, raster.height),
            (0, 2, 21, 10)
        );
        assert_eq!(raster.centre(0, 0), (0.25, 1.25));
        assert!(
            Raster::new(
                Bounds {
                    origin: point(px(0.0), px(0.0)),
                    size: size(px(3000.0), px(3000.0)),
                },
                2.0
            )
            .is_none()
        );
    }

    #[test]
    fn a_gradient_tile_of_fractional_size_is_a_stretched_image() {
        // Chrome, `background: radial-gradient(circle, #000 1px, transparent 1px)` with
        // these tile widths and a height of 8px: how dark the pixels of the fourth row are.
        let paint = json!({"kind": "radialGradient", "shape": "circle",
            "extent": "farthestCorner",
            "center": {"x": {"alignment": 0.5}, "y": {"alignment": 0.5}},
            "stops": [
                {"color": "#000000", "start": {"value": 0, "unit": "px"}},
                {"color": "#000000", "start": {"value": 1, "unit": "px"}},
                {"color": "#00000000", "start": {"value": 1, "unit": "px"}}]});
        let env = RenderEnv::default();
        for (width, expected) in [
            (
                23.4,
                &[
                    (10.5, 0.27),
                    (11.5, 1.0),
                    (12.5, 0.67),
                    (13.5, 0.0),
                    (11.1, 0.90),
                ][..],
            ),
            (
                10.25,
                &[(3.5, 0.0), (4.5, 0.33), (5.5, 0.60), (6.5, 0.0)][..],
            ),
            (9.9, &[(3.5, 0.04), (4.5, 1.0), (5.5, 0.94)][..]),
        ] {
            assert!(fractional((width, 8.0), 1.0));
            let tile = gradient_tile(&paint, (width, 8.0), 1.0, &env).expect("tile");
            for &(x, dark) in expected {
                let alpha = tile.sample(x, 3.5, width, 8.0)[3];
                assert!(
                    (alpha - dark).abs() < 0.03,
                    "{width} at {x}: {alpha} not {dark}"
                );
            }
        }
        assert!(!fractional((24.0, 8.0), 1.0));
        assert!(!fractional((10.5, 8.0), 2.0));
    }

    #[test]
    fn repeated_tiles_sample_from_their_own_origin() {
        let mut out = raster(40.0, 10.0);
        let bounds = out.bounds();
        let layer = json!({
            "paint":{"kind":"linearGradient","angle":90,"stops":[
                {"color":"#ff0000","end":{"value":5,"unit":"px"}},
                {"color":"#0000ff","start":{"value":5,"unit":"px"}}]},
            "size":{"kind":"explicit","width":{"value":10,"unit":"px"},"height":{"value":10,"unit":"px"}},
            "repeat":{"x":"repeat","y":"noRepeat"}
        });
        layer_into(&mut out, &layer, bounds);
        let at = |x: f32| out.pixels[(x * 2.0) as usize];
        assert_eq!(at(2.0), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(at(7.0), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(at(12.0), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(at(37.0), [0.0, 0.0, 1.0, 1.0]);
    }

    fn layer_into(out: &mut Raster, value: &Value, bounds: Bounds<Pixels>) {
        layer(
            out,
            value,
            bounds,
            &BTreeMap::new(),
            &RenderEnv::default(),
            ("borderBox", "borderBox"),
            shared::EllipticalRadii::default(),
            over,
        )
        .expect("layer");
    }

    #[test]
    fn a_single_tile_leaves_the_rest_of_the_area_empty() {
        let mut out = raster(40.0, 10.0);
        let bounds = out.bounds();
        let layer = json!({
            "paint":{"kind":"solid","color":"#00ff0080"},
            "size":{"kind":"explicit","width":{"value":10,"unit":"px"},"height":{"value":10,"unit":"px"}},
            "position":{"x":{"alignment":1.0},"y":{"alignment":0.0}},
            "repeat":{"x":"noRepeat","y":"noRepeat"}
        });
        layer_into(&mut out, &layer, bounds);
        assert_eq!(out.pixels[10][3], 0.0);
        let inside = out.pixels[75];
        assert!((inside[1] - 128.0 / 255.0).abs() < 1e-6 && inside[1] == inside[3]);
    }
}
