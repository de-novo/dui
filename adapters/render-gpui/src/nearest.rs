//! `imageSampling: pixelated` and `crisp-edges` (CSS Images 3 `image-rendering`).
//!
//! A scaled image is resampled from its nearest pixel, so its pixels stay sharp squares.
//! Chrome draws both keywords that way. GPUI samples images smoothly, so the image is first
//! enlarged here to the device pixels it covers, each taking its nearest source pixel, and
//! GPUI then draws it one to one.

use crate::{
    RValue,
    minify::{self, Filter},
};
use gpui::{RenderImage, Window};
use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

type Values = BTreeMap<String, RValue>;

/// Enlarged images kept, by source image and size.
const CACHED: usize = 32;

/// The source image, the size, and the filter of a reduced one.
type Key = (usize, u32, u32, (u8, u32));

thread_local! {
    static RESAMPLED: RefCell<BTreeMap<Key, Arc<RenderImage>>> =
        const { RefCell::new(BTreeMap::new()) };
}

/// Whether the box's images are resampled from their nearest pixel.
pub(crate) fn wanted(values: &Values) -> bool {
    matches!(values.get("imageSampling"),
        Some(RValue::Keyword(mode)) if matches!(mode.as_str(), "pixelated" | "crisp-edges"))
}

/// `image` resampled to the `columns` × `rows` device pixels it covers, when the box asks for
/// a way to enlarge or to reduce it that GPUI does not have; otherwise `image` itself.
pub(crate) fn sampled(
    values: &Values,
    image: Arc<RenderImage>,
    (columns, rows): (u32, u32),
    window: &mut Window,
) -> Arc<RenderImage> {
    let size = image.size(0);
    let enlarged = columns > size.width.0 as u32 || rows > size.height.0 as u32;
    let reduced = !enlarged && (columns, rows) != (size.width.0 as u32, size.height.0 as u32);
    let filter = Filter::of(values).filter(|_| reduced);
    if !(enlarged && wanted(values) || filter.is_some()) || columns == 0 || rows == 0 {
        return image;
    }
    let key = (
        image.id.0,
        columns,
        rows,
        filter.map_or((0, 0), Filter::key),
    );
    if let Some(made) = RESAMPLED.with(|cache| cache.borrow().get(&key).cloned()) {
        return made;
    }
    let Some(made) = resample(&image, (columns, rows), filter) else {
        return image;
    };
    let dropped = RESAMPLED.with(|cache| {
        let mut cache = cache.borrow_mut();
        let dropped = if cache.len() >= CACHED {
            std::mem::take(&mut *cache)
        } else {
            BTreeMap::new()
        };
        cache.insert(key, made.clone());
        dropped
    });
    if !dropped.is_empty() {
        dropped.into_values().for_each(crate::raster::discard);
        crate::raster::release_later(window);
    }
    made
}

fn resample(
    image: &RenderImage,
    (columns, rows): (u32, u32),
    filter: Option<Filter>,
) -> Option<Arc<RenderImage>> {
    let size = image.size(0);
    let (width, height) = (
        u32::try_from(size.width.0).ok()?,
        u32::try_from(size.height.0).ok()?,
    );
    let bytes = image.as_bytes(0)?;
    let out = match filter {
        Some(filter) => minify::reduce(bytes, (width, height), (columns, rows), filter)?,
        None => enlarge(bytes, (width, height), (columns, rows))?,
    };
    // The frame keeps the source's byte order, as `as_bytes` gives it.
    let frame = image::RgbaImage::from_raw(columns, rows, out)?;
    Some(Arc::new(RenderImage::new(smallvec::SmallVec::from_elem(
        image::Frame::new(frame),
        1,
    ))))
}

/// Four-byte pixels of a `width` × `height` image enlarged to `columns` × `rows`: each
/// target pixel takes the source pixel under its centre.
pub(crate) fn enlarge(
    bytes: &[u8],
    (width, height): (u32, u32),
    (columns, rows): (u32, u32),
) -> Option<Vec<u8>> {
    let source = |target: u32, from: u32, to: u32| {
        (((f64::from(target) + 0.5) * f64::from(from) / f64::from(to)) as u32).min(from - 1)
    };
    if width == 0 || height == 0 || bytes.len() < (width * height * 4) as usize {
        return None;
    }
    let mut out = Vec::with_capacity((columns * rows * 4) as usize);
    for y in 0..rows {
        let row = source(y, height, rows);
        for x in 0..columns {
            let at = ((row * width + source(x, width, columns)) * 4) as usize;
            out.extend_from_slice(&bytes[at..at + 4]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_target_pixel_takes_the_source_pixel_under_its_centre() {
        // A 2×1 image of red and blue drawn 5 px wide: the centre of column 2 lies on the
        // edge between the two source pixels and takes the right one.
        let bytes = [255, 0, 0, 255, 0, 0, 255, 255];
        let out = enlarge(&bytes, (2, 1), (5, 1)).expect("enlarged");
        let reds: Vec<bool> = out.chunks(4).map(|pixel| pixel[0] == 255).collect();
        assert_eq!(reds, [true, true, false, false, false]);
        assert!(wanted(&Values::from([(
            "imageSampling".into(),
            RValue::Keyword("crisp-edges".into())
        )])));
        assert!(!wanted(&Values::new()));
    }
}
