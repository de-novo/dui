//! Images under a paint transform: flat images with a frame of edge texels, and warped rasters
//! resampled for the screen with a bounded cache.

use super::clip_polygons::circular;
use super::warp_maths::local_rect;
use super::{Warp, active, current, mask_rect};
use crate::warp_raster;
use crate::warp_raster::{Extent, Layer, Region, Sampling};
use dui_layout::transform::Homography;
use gpui::{Bounds, Corners, Pixels, RenderImage, Window, point, px};
use std::any::Any;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
}

/// Paint an image into `bounds`, placed and scaled by `image_bounds`, as
/// [`Window::paint_image`] does.
pub(crate) fn image(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    image_bounds: Bounds<Pixels>,
    corners: Corners<Pixels>,
    image: Arc<RenderImage>,
) {
    sampled_image(
        window,
        (bounds, image_bounds, corners),
        image,
        Sampling::Supersampled,
    );
}

/// Paints a raster, such as the raster of a box drawn as one layer, through the paint
/// transform with `sampling`.
pub(crate) fn raster_image(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    raster: Arc<RenderImage>,
    sampling: Sampling,
) {
    sampled_image(
        window,
        (bounds, bounds, Corners::default()),
        raster,
        sampling,
    );
}

fn sampled_image(
    window: &mut Window,
    (bounds, image_bounds, corners): (Bounds<Pixels>, Bounds<Pixels>, Corners<Pixels>),
    image: Arc<RenderImage>,
    sampling: Sampling,
) {
    let Some(warp) = current() else {
        flat_image(window, bounds, image_bounds, corners, image, false);
        return;
    };
    let radii = circular(corners).map(|(r, _)| r);
    let region = Region {
        rounded: Some((local_rect(bounds), radii)),
        ..Region::default()
    };
    let source = image.clone();
    paint_warped(
        window,
        Key(vec![Arc::as_ptr(&image) as usize as u64]),
        Some(image as Source),
        &warp,
        (local_rect(image_bounds), sampling),
        region,
        || {
            let size = source.size(0);
            let bytes = source.as_bytes(0)?.to_vec();
            Some((Cow::Owned(bytes), size.width.0 as u32, size.height.0 as u32))
        },
    );
}

/// Paint one of several tiles of an image. The filter mixes the texels at its edges with
/// those of the next tile.
pub(crate) fn tile(window: &mut Window, bounds: Bounds<Pixels>, tile: Arc<RenderImage>) {
    if active() {
        image(window, bounds, bounds, Corners::default(), tile);
    } else {
        flat_image(window, bounds, bounds, Corners::default(), tile, true);
    }
}

/// Paint an image that keeps its axes. Where it is enlarged, GPUI's filter mixes the outer
/// texels with the empty space around the sprite, while a browser extends them or takes
/// those of the next tile. The image then gets a frame of these texels that the drawn part
/// leaves out.
fn flat_image(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    image_bounds: Bounds<Pixels>,
    corners: Corners<Pixels>,
    image: Arc<RenderImage>,
    repeats: bool,
) {
    let device = window.scale_factor();
    let snapped = |bounds: Bounds<Pixels>| {
        let edge = |at: Pixels| px((f32::from(at) * device + 0.5).floor() / device);
        Bounds::from_corners(
            point(edge(bounds.left()), edge(bounds.top())),
            point(edge(bounds.right()), edge(bounds.bottom())),
        )
    };
    let (bounds, image_bounds) = (snapped(bounds), snapped(image_bounds));
    let size = image.size(0);
    let (columns, rows) = (size.width.0 as f32, size.height.0 as f32);
    let (width, height) = (image_bounds.size.width, image_bounds.size.height);
    let enlarged = f32::from(width) * device > columns || f32::from(height) * device > rows;
    let framed = (enlarged && columns > 0.0 && rows > 0.0)
        .then(|| framed(&image, repeats, window))
        .flatten();
    let Some(framed) = framed else {
        let _ = crate::pen::image(window, (bounds, image_bounds), corners, image);
        return;
    };
    let texel = gpui::size(width / columns, height / rows);
    let outer = Bounds {
        origin: point(
            image_bounds.origin.x - texel.width,
            image_bounds.origin.y - texel.height,
        ),
        size: gpui::size(width + texel.width * 2.0, height + texel.height * 2.0),
    };
    if corners == Corners::default() {
        // GPUI cuts a sprite at whole texels, so an image that sticks out is masked.
        crate::pen::masked(window, bounds, |window| {
            let _ = crate::pen::image(window, (image_bounds, outer), corners, framed);
        });
    } else {
        let _ = crate::pen::image(window, (bounds, outer), corners, framed);
    }
}

type Framed = HashMap<(usize, bool), (Arc<RenderImage>, Arc<RenderImage>)>;

thread_local! {
    /// Images with a frame, by source image and whether they repeat. Each entry keeps its
    /// source, so its address stays its own.
    static FRAMED: RefCell<Framed> = RefCell::default();
}

const FRAMED_IMAGES: usize = 128;

/// The most source pixels an image may have to get a frame. The outer texels of a larger
/// one are hardly wider than a pixel.
const FRAMED_PIXELS: i64 = 1024 * 1024;

fn framed(
    image: &Arc<RenderImage>,
    repeats: bool,
    window: &mut Window,
) -> Option<Arc<RenderImage>> {
    let key = (Arc::as_ptr(image) as usize, repeats);
    if let Some(made) = FRAMED.with(|cache| cache.borrow().get(&key).map(|(_, made)| made.clone()))
    {
        return Some(made);
    }
    let size = image.size(0);
    let (columns, rows) = (i64::from(size.width.0), i64::from(size.height.0));
    if columns * rows > FRAMED_PIXELS {
        return None;
    }
    let data = with_frame(
        image.as_bytes(0)?,
        (columns as usize, rows as usize),
        repeats,
    )?;
    let made = crate::render_image(image::RgbaImage::from_raw(
        columns as u32 + 2,
        rows as u32 + 2,
        data,
    )?);
    let dropped = FRAMED.with(|cache| {
        let mut cache = cache.borrow_mut();
        let dropped = if cache.len() >= FRAMED_IMAGES {
            std::mem::take(&mut *cache)
        } else {
            HashMap::new()
        };
        cache.insert(key, (image.clone(), made.clone()));
        dropped
    });
    if !dropped.is_empty() {
        for (_, made) in dropped.into_values() {
            crate::raster::discard(made);
        }
        crate::raster::release_later(window);
    }
    Some(made)
}

/// The pixels of an image with one more texel on each side: the edge texel again, or the
/// one at the opposite edge when the image repeats.
fn with_frame(pixels: &[u8], (columns, rows): (usize, usize), repeats: bool) -> Option<Vec<u8>> {
    let source = |at: usize, count: usize| match (at, repeats) {
        (0, true) => count - 1,
        (at, true) if at > count => 0,
        (at, _) => at.saturating_sub(1).min(count - 1),
    };
    let mut out = Vec::with_capacity((columns + 2) * (rows + 2) * 4);
    for row in 0..rows + 2 {
        for column in 0..columns + 2 {
            let at = (source(row, rows) * columns + source(column, columns)) * 4;
            out.extend_from_slice(pixels.get(at..at + 4)?);
        }
    }
    Some(out)
}

/// What a warped raster depends on. Places are relative to the raster, so a pan by whole
/// device pixels finds it again.
#[derive(Hash, PartialEq, Eq, Clone)]
pub(super) struct Key(pub(super) Vec<u64>);

impl Key {
    /// Numbers in local px. Layout and pan add up in `f32`, so the last bits differ from
    /// frame to frame.
    pub(super) fn lengths(&mut self, values: impl IntoIterator<Item = f64>) {
        self.0.extend(
            values
                .into_iter()
                .map(|value| (value * 256.0).round() as i64 as u64),
        );
    }

    pub(super) fn exact(&mut self, values: impl IntoIterator<Item = f64>) {
        self.0.extend(values.into_iter().map(f64::to_bits));
    }

    /// Where the layer `rect` lands inside `extent`, and what limits it.
    pub(super) fn place(
        &mut self,
        plane: &Homography,
        rect: warp_raster::Rect,
        region: &Region,
        extent: Extent,
        device: f64,
    ) {
        let [x0, y0, x1, y1] = extent;
        self.0.extend([(x1 - x0) as u64, (y1 - y0) as u64]);
        self.exact([device]);
        let back = [
            [1.0, 0.0, -(x0 as f64) / device],
            [0.0, 1.0, -(y0 as f64) / device],
            [0.0, 0.0, 1.0],
        ];
        let unit = [
            [rect.2, 0.0, rect.0],
            [0.0, rect.3, rect.1],
            [0.0, 0.0, 1.0],
        ];
        let [x, y, w] = warp_raster::compose(&warp_raster::compose(&back, plane), &unit);
        self.lengths(x);
        self.lengths(y);
        // The last row divides the others, so it needs more digits.
        self.lengths(w.map(|value| value * 4096.0));
        self.lengths([rect.2, rect.3]);
        let origin = (rect.0, rect.1);
        if let Some((area, radii)) = &region.rounded {
            self.lengths([area.0 - origin.0, area.1 - origin.1, area.2, area.3]);
            self.lengths(*radii);
        }
        for polygon in &region.polygons {
            self.0.push(polygon.len() as u64);
            self.lengths(
                polygon
                    .iter()
                    .flat_map(|p| [p.0 - origin.0, p.1 - origin.1]),
            );
        }
        for shape in [&region.within, &region.outside] {
            self.0.push(u64::from(shape.is_some()));
            if let Some(shape) = shape {
                self.lengths(shape.numbers(origin));
            }
        }
    }
}

#[derive(Default)]
struct Cache {
    tick: u64,
    pixels: usize,
    /// Each entry keeps its source image alive, so a key naming a source by address can
    /// never match a later image at the same address.
    entries: HashMap<Key, Entry>,
}

/// What a layer shows, kept as long as a key names it by its address.
pub(super) type Source = Arc<dyn Any>;

/// The rasters of a layer and their device pixels, from the corner of its extent.
pub(super) type Warped = Vec<(Arc<RenderImage>, Extent)>;

struct Entry {
    tick: u64,
    pixels: usize,
    _source: Option<Source>,
    warped: Warped,
}

const CACHED: usize = 256;

/// The most device pixels the cache holds, unless one layer alone needs more.
const CACHED_PIXELS: usize = 2 * warp_raster::MAX_PIXELS;

impl Cache {
    fn get(&mut self, key: &Key) -> Option<Warped> {
        self.tick += 1;
        let tick = self.tick;
        self.entries.get_mut(key).map(|entry| {
            entry.tick = tick;
            entry.warped.clone()
        })
    }

    /// Adds an entry and returns the images of the entries that made room for it, the ones
    /// not used for the longest time.
    fn insert(
        &mut self,
        key: Key,
        source: Option<Source>,
        warped: Warped,
    ) -> Vec<Arc<RenderImage>> {
        let pixels = warped
            .iter()
            .map(|(_, [x0, y0, x1, y1])| ((x1 - x0) * (y1 - y0)) as usize)
            .sum::<usize>();
        let mut dropped = Vec::new();
        while self.entries.len() >= CACHED
            || (self.pixels + pixels > CACHED_PIXELS && !self.entries.is_empty())
        {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.tick)
                .map(|(key, _)| key.clone());
            let Some(entry) = oldest.and_then(|key| self.entries.remove(&key)) else {
                break;
            };
            self.pixels -= entry.pixels;
            dropped.extend(entry.warped.into_iter().map(|(image, _)| image));
        }
        self.pixels += pixels;
        self.entries.insert(
            key,
            Entry {
                tick: self.tick,
                pixels,
                _source: source,
                warped,
            },
        );
        dropped
    }
}

/// Paint the warped raster of a layer covering the local `rect`, inside `region` and the
/// current clips. `key` names what the layer shows. `pixels` makes its straight-alpha BGRA
/// pixels and size only when the cache has no result yet.
pub(super) fn paint_warped<'a>(
    window: &mut Window,
    mut key: Key,
    source: Option<Source>,
    warp: &Warp,
    (rect, sampling): (warp_raster::Rect, Sampling),
    region: Region,
    pixels: impl FnOnce() -> Option<(Cow<'a, [u8]>, u32, u32)>,
) {
    key.0.push(match sampling {
        Sampling::Supersampled => 0,
        Sampling::Composited => 1,
        Sampling::Aliased => 2,
    });
    paint_made(window, (key, source), warp, rect, region, |made| {
        let Some((pixels, width, height)) = pixels() else {
            return Vec::new();
        };
        let layer = Layer {
            pixels: &pixels,
            width,
            height,
            rect,
            sampling,
        };
        made.tiles(|tile| warp_raster::warp(&layer, &warp.plane, made.region, tile, made.device))
    });
}

/// What the pixels of a layer are made for: the part of the screen in device pixels, what cuts
/// it, and the device pixels to a point.
pub(super) struct Made<'a> {
    pub(super) region: &'a Region,
    extent: Extent,
    pub(super) device: f64,
}

impl Made<'_> {
    /// The parts of the screen that a raster can hold, each made by `tile`.
    pub(super) fn tiles(&self, tile: impl Fn(Extent) -> Option<warp_raster::Warped>) -> Warped {
        let [left, top, ..] = self.extent;
        warp_raster::tiles(self.extent)
            .into_iter()
            .filter_map(|[x0, y0, x1, y1]| {
                let made = tile([x0, y0, x1, y1])?;
                Some((
                    warp_raster::render_image(made)?,
                    [x0 - left, y0 - top, x1 - left, y1 - top],
                ))
            })
            .collect()
    }
}

/// Paints a layer whose device pixels `make` makes when the cache does not have them yet.
pub(super) fn paint_made(
    window: &mut Window,
    (mut key, source): (Key, Option<Source>),
    warp: &Warp,
    rect: warp_raster::Rect,
    mut region: Region,
    make: impl FnOnce(&Made<'_>) -> Warped,
) {
    if !warp.visible {
        return;
    }
    let device = f64::from(window.scale_factor());
    let Some(extent) = warp_raster::extent(rect, &warp.plane, mask_rect(window), device) else {
        return;
    };
    region.polygons.extend(warp.local_clips.iter().cloned());
    key.place(&warp.plane, rect, &region, extent, device);
    let (left, top) = (extent[0], extent[1]);
    let cached = CACHE.with(|cache| cache.borrow_mut().get(&key));
    let warped = cached.unwrap_or_else(|| {
        let warped = make(&Made {
            region: &region,
            extent,
            device,
        });
        let dropped = CACHE.with(|cache| cache.borrow_mut().insert(key, source, warped.clone()));
        if !dropped.is_empty() {
            for image in dropped {
                crate::raster::discard(image);
            }
            crate::raster::release_later(window);
        }
        warped
    });
    for (image, [x0, y0, x1, y1]) in warped {
        let at = |x: i64, y: i64| {
            point(
                px(((left + x) as f64 / device) as f32),
                px(((top + y) as f64 / device) as f32),
            )
        };
        let bounds = Bounds::from_corners(at(x0, y0), at(x1, y1));
        let _ = crate::pen::image(window, (bounds, bounds), Corners::default(), image);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_enlarged_image_extends_or_repeats_its_edge_texels() {
        // Chrome, a 2 by 1 image as `background: … 0 0 / 40px 20px`: with `no-repeat` the
        // outer half texel is flat, while repeated tiles run into each other.
        let pixels = [1, 1, 1, 255, 2, 2, 2, 255];
        let row = |repeats| -> Vec<u8> {
            with_frame(&pixels, (2, 1), repeats)
                .expect("frame")
                .as_chunks::<4>()
                .0
                .iter()
                .take(4)
                .map(|texel| texel[0])
                .collect()
        };
        assert_eq!(row(false), [1, 1, 2, 2]);
        assert_eq!(row(true), [2, 1, 2, 1]);
    }

    #[test]
    fn the_raster_cache_keeps_to_its_pixel_budget() {
        let mut cache = Cache::default();
        let image = || {
            let pixels = image::RgbaImage::new(1, 1);
            Arc::new(RenderImage::new(smallvec::SmallVec::from_elem(
                image::Frame::new(pixels),
                1,
            )))
        };
        // A rotated 1440 by 900 image at two device px, once per step of a pan.
        let mut dropped = 0;
        for step in 0..200 {
            cache.get(&Key(vec![0]));
            let extent = [0, 0, 2880, 1800];
            dropped += cache
                .insert(Key(vec![step]), None, vec![(image(), extent)])
                .len();
            assert!(cache.pixels <= CACHED_PIXELS);
        }
        assert_eq!(dropped + cache.entries.len(), 200);
        // The entry that every step used is still there.
        assert!(cache.get(&Key(vec![0])).is_some());
    }
}
