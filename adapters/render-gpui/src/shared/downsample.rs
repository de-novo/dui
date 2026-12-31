//! A GPUI sprite mixes only four texels even when a device pixel covers hundreds.
//! Average a power-of-two footprint first, leaving the last fraction to the GPU.
use super::{images::Image, style_values::Values};
use std::{cell::Cell, collections::BTreeMap};

type Size = (u32, u32);

// Up to 16 MiB of additional BGRA pixels per shared content image store.
const PIXELS: usize = 4 * 1024 * 1024;

thread_local! {
    // Standalone draws have no later frame. A moving map reuses its pictures,
    // then replaces at most one reduced image per frame at rest.
    static REMAINING: Cell<usize> = const { Cell::new(usize::MAX) };
    static DEFERRED: Cell<bool> = const { Cell::new(false) };
    static FRAME: Cell<u64> = const { Cell::new(0) };
}

pub(crate) fn begin_frame() {
    REMAINING.set(usize::MAX);
    DEFERRED.set(false);
    FRAME.set(FRAME.get().wrapping_add(1));
}

pub(crate) fn on_map(rests: bool) {
    REMAINING.set(usize::from(rests));
}

pub(crate) fn take_deferred() -> bool {
    DEFERRED.replace(false)
}

struct Entry {
    used: u64,
    level: Size,
    image: Image,
}

#[derive(Default)]
pub(super) struct Levels<const LIMIT: usize = PIXELS> {
    images: BTreeMap<usize, Entry>,
    pixels: usize,
}

fn side(source: u32, target: u32) -> u32 {
    let mut size = source;
    while size > target.saturating_mul(2) && target != 0 {
        size /= 2;
    }
    size
}

impl<const LIMIT: usize> Levels<LIMIT> {
    pub(super) fn sample(
        &mut self,
        web: bool,
        values: &Values,
        image: Image,
        target: Size,
    ) -> Image {
        if !web
            || values.contains_key("imageMinification")
            || values.contains_key("imageMinificationBias")
            || crate::nearest::wanted(values)
        {
            return image;
        }
        let size = image.size(0);
        let source = (size.width.0 as u32, size.height.0 as u32);
        let level = (side(source.0, target.0), side(source.1, target.1));
        let key = image.id.0;
        let frame = FRAME.get();
        let previous = self.images.get_mut(&key);
        if let Some(hit) = previous.as_ref()
            && hit.level != level
            && hit.used == frame
        {
            return image;
        }
        let count = (level.0 as usize).saturating_mul(level.1 as usize);
        if level == source || count > LIMIT {
            return image;
        }
        if let Some(hit) = previous
            && (hit.level == level || REMAINING.get() == 0)
        {
            if hit.level != level {
                DEFERRED.set(true);
            }
            hit.used = frame;
            return hit.image.clone();
        }
        if REMAINING.get() == 0 {
            DEFERRED.set(true);
            return image;
        }
        let Some(bytes) = image.as_bytes(0) else {
            return image;
        };
        self.remove(key);
        if !self.make_room(count, frame) {
            return image;
        }
        REMAINING.set(REMAINING.get() - 1);
        let reduced = crate::render_image(average(bytes, source, level));
        self.pixels += count;
        self.images.insert(
            key,
            Entry {
                used: frame,
                level,
                image: reduced.clone(),
            },
        );
        reduced
    }

    // The GPU still needs every image referenced by this frame, even when
    // another card paints later and uses the same store.
    fn make_room(&mut self, count: usize, frame: u64) -> bool {
        if count > LIMIT {
            return false;
        }
        if count <= LIMIT - self.pixels {
            return true;
        }
        let mut old: Vec<_> = self
            .images
            .iter()
            .filter(|(_, entry)| entry.used != frame)
            .map(|(&key, entry)| (entry.used, key))
            .collect();
        old.sort_unstable();
        for (_, key) in old {
            self.remove(key);
            if count <= LIMIT - self.pixels {
                return true;
            }
        }
        false
    }

    fn remove(&mut self, key: usize) {
        if let Some(entry) = self.images.remove(&key) {
            let (width, height) = entry.level;
            self.pixels -= width as usize * height as usize;
            crate::raster::discard(entry.image);
        }
    }

    pub(super) fn clear(&mut self) {
        for entry in std::mem::take(&mut self.images).into_values() {
            crate::raster::discard(entry.image);
        }
        self.pixels = 0;
    }
}

// Partition odd dimensions without losing the last row or column. Read each
// source pixel once and accumulate premultiplied channels without a float copy.
fn average(bytes: &[u8], (width, height): Size, (cols, rows): Size) -> image::RgbaImage {
    let boundary = |i: u32, source: u32, target: u32| {
        (u64::from(i) * u64::from(source) / u64::from(target)) as usize
    };
    let pixels = bytes.as_chunks::<4>().0;
    let stride = width as usize;
    image::RgbaImage::from_fn(cols, rows, |x, y| {
        let left = boundary(x, width, cols);
        let right = boundary(x + 1, width, cols);
        let top = boundary(y, height, rows);
        let bottom = boundary(y + 1, height, rows);
        let mut sums = [0u64; 4];
        for row in top..bottom {
            let start = row * stride;
            for &[b, g, r, a] in &pixels[start + left..start + right] {
                let a = u64::from(a);
                sums[0] += u64::from(b) * a;
                sums[1] += u64::from(g) * a;
                sums[2] += u64::from(r) * a;
                sums[3] += a;
            }
        }
        let [b, g, r, a] = sums;
        let count = ((right - left) * (bottom - top)) as u64;
        let straight = |c: u64| ((c + a / 2) / a.max(1)) as u8;
        image::Rgba([
            straight(b),
            straight(g),
            straight(r),
            ((a + count / 2) / count) as u8,
        ])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RValue;
    use std::sync::Arc;

    #[test]
    fn thin_lines_contribute_and_transparent_colours_do_not_bleed() {
        let source = image::RgbaImage::from_fn(8, 1, |x, _| {
            if x == 0 {
                image::Rgba([255, 0, 0, 255])
            } else {
                image::Rgba([0, 0, 255, 0])
            }
        });
        let image = crate::render_image(source);
        let mut levels = Levels::<PIXELS>::default();
        let reduced = levels.sample(true, &Values::new(), image, (1, 1));
        assert_eq!(
            reduced.as_bytes(0).expect("pixels"),
            &[255, 0, 0, 64, 0, 0, 0, 0]
        );
        assert_eq!(
            average(
                &[0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 255],
                (3, 1),
                (1, 1)
            )
            .as_raw(),
            &[85, 85, 85, 255]
        );
    }

    #[test]
    fn a_moving_map_reuses_the_previous_level_then_updates_one_picture_per_frame() {
        begin_frame();
        let mut levels = Levels::<128>::default();
        let plain = Values::new();
        let image = crate::render_image(image::RgbaImage::new(32, 16));
        let other = crate::render_image(image::RgbaImage::new(32, 16));
        let mut sample = |image: &Image, size| levels.sample(true, &plain, image.clone(), size);
        let old = sample(&image, (5, 3));
        begin_frame();
        on_map(false);
        assert!(Arc::ptr_eq(&old, &sample(&image, (2, 1))));
        assert!(Arc::ptr_eq(&other, &sample(&other, (2, 1))));
        assert!(take_deferred());
        begin_frame();
        on_map(true);
        let new = sample(&image, (2, 1));
        assert!(!Arc::ptr_eq(&old, &new));
        assert!(!Arc::ptr_eq(&image, &new));
        assert!(Arc::ptr_eq(&other, &sample(&other, (2, 1))));
        assert!(take_deferred());
        begin_frame();
        on_map(true);
        assert!(!Arc::ptr_eq(&other, &sample(&other, (2, 1))));
        assert!(!take_deferred());
        assert_eq!(levels.pixels, 16);
        begin_frame();
    }

    #[test]
    fn zoom_reuses_levels_and_explicit_filters_and_native_images_keep_the_source() {
        let image = crate::render_image(image::RgbaImage::new(32, 16));
        let mut levels = Levels::<32>::default();
        let mut sample =
            |web, values: &Values, size| levels.sample(web, values, image.clone(), size);
        let plain = Values::new();
        assert!(Arc::ptr_eq(&image, &sample(false, &plain, (5, 3))));
        assert!(Arc::ptr_eq(&image, &sample(true, &plain, (16, 8))));
        for (key, mode) in [
            ("imageSampling", "pixelated"),
            ("imageSampling", "crisp-edges"),
            ("imageMinification", "smooth"),
            ("imageMinification", "mipmap"),
            ("imageMinification", "pixelated"),
        ] {
            let values = Values::from([(key.into(), RValue::Keyword(mode.into()))]);
            assert!(Arc::ptr_eq(&image, &sample(true, &values, (5, 3))));
        }
        let a = sample(true, &plain, (5, 3));
        assert!(!Arc::ptr_eq(&image, &a));
        assert!(Arc::ptr_eq(&a, &sample(true, &plain, (6, 3))));
        assert_eq!(levels.pixels, 8 * 4);
        assert!(Arc::ptr_eq(
            &image,
            &levels.sample(true, &plain, image.clone(), (2, 1))
        ));
        begin_frame();
        let next = levels.sample(true, &plain, image.clone(), (2, 1));
        assert!(!Arc::ptr_eq(&image, &next));
        assert_eq!(levels.pixels, 4 * 2);
        assert_eq!(levels.images.len(), 1);
        levels.clear();
        assert_eq!(levels.pixels, 0);
        assert!(levels.images.is_empty());
    }
}
