//! A GPUI sprite mixes only four texels even when a device pixel covers hundreds.
//! Average a power-of-two footprint first, leaving the last fraction to the GPU.
use super::{images::Image, style_values::Values};
use std::{cell::Cell, collections::BTreeMap};

type Size = (u32, u32);

// Up to 16 MiB of additional BGRA pixels per shared content image store.
const PIXELS: usize = 4 * 1024 * 1024;

thread_local! {
    static FRAME: Cell<u64> = const { Cell::new(0) };
}

pub(crate) fn begin_frame() {
    FRAME.set(FRAME.get().wrapping_add(1));
}

struct Entry {
    used: u64,
    image: Image,
}

#[derive(Default)]
pub(super) struct Levels<const LIMIT: usize = PIXELS> {
    images: BTreeMap<(usize, Size), Entry>,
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
        if level == source {
            return image;
        }
        let key = (image.id.0, level);
        let frame = FRAME.get();
        if let Some(hit) = self.images.get_mut(&key) {
            hit.used = frame;
            return hit.image.clone();
        }
        let count = (level.0 as usize).saturating_mul(level.1 as usize);
        if !self.make_room(count, frame) {
            return image;
        }
        let Some(bytes) = image.as_bytes(0) else {
            return image;
        };
        let reduced = crate::render_image(average(bytes, source, level));
        self.pixels += count;
        self.images.insert(
            key,
            Entry {
                used: frame,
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
            if let Some(entry) = self.images.remove(&key) {
                let (_, (width, height)) = key;
                self.pixels -= width as usize * height as usize;
                crate::raster::discard(entry.image);
                if count <= LIMIT - self.pixels {
                    return true;
                }
            }
        }
        false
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
