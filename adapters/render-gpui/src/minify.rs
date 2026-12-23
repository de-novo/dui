//! `imageMinification` and `imageMinificationBias`: how an image drawn smaller than its
//! pixels is resampled (Core Animation `minificationFilter`, `minificationFilterBias`).
//!
//! - `pixelated` takes the pixel under the middle of each device pixel.
//! - `smooth` mixes the four pixels around it, however many lie between two of them.
//! - `mipmap` mixes in smaller copies of the image, each half as large as the one before.
//!   The level is the binary logarithm of the reduction plus the bias, and two levels are
//!   mixed between whole ones.
//!
//! The tests hold what `CARenderer` draws on macOS 26.

use crate::RValue;
use std::collections::BTreeMap;

/// How a smaller image is sampled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Filter {
    Pixelated,
    Smooth,
    Mipmap { bias: f32 },
}

impl Filter {
    /// The filter a box asks for, or `None` for the painter's own.
    pub(crate) fn of(values: &BTreeMap<String, RValue>) -> Option<Self> {
        let Some(RValue::Keyword(name)) = values.get("imageMinification") else {
            return None;
        };
        let bias = match values.get("imageMinificationBias") {
            Some(RValue::Number(bias)) => *bias as f32,
            Some(_) | None => 0.0,
        };
        match name.as_str() {
            "pixelated" => Some(Self::Pixelated),
            "smooth" => Some(Self::Smooth),
            "mipmap" => Some(Self::Mipmap { bias }),
            _ => None,
        }
    }

    /// What tells two filters apart in a cache.
    pub(crate) fn key(self) -> (u8, u32) {
        match self {
            Self::Pixelated => (1, 0),
            Self::Smooth => (2, 0),
            Self::Mipmap { bias } => (3, bias.to_bits()),
        }
    }
}

/// An image with premultiplied channels.
struct Level {
    width: usize,
    height: usize,
    pixels: Vec<[f32; 4]>,
}

fn mix(a: [f32; 4], b: [f32; 4], share: f32) -> [f32; 4] {
    std::array::from_fn(|index| a[index] + (b[index] - a[index]) * share)
}

impl Level {
    fn read(bytes: &[u8], (width, height): (u32, u32)) -> Option<Self> {
        let (width, height) = (width as usize, height as usize);
        let pixels = bytes.as_chunks::<4>().0;
        (width > 0 && height > 0 && pixels.len() >= width * height).then(|| Self {
            width,
            height,
            pixels: pixels[..width * height]
                .iter()
                .map(|pixel| {
                    let [a, b, c, alpha] = pixel.map(f32::from);
                    let share = alpha / 255.0;
                    [a * share, b * share, c * share, alpha]
                })
                .collect(),
        })
    }

    fn at(&self, x: usize, y: usize) -> [f32; 4] {
        self.pixels[y.min(self.height - 1) * self.width + x.min(self.width - 1)]
    }

    /// The image at half the size, each pixel the mean of four.
    fn half(&self) -> Self {
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let pixels = (0..height)
            .flat_map(|y| (0..width).map(move |x| (2 * x, 2 * y)))
            .map(|(x, y)| {
                let above = mix(self.at(x, y), self.at(x + 1, y), 0.5);
                let below = mix(self.at(x, y + 1), self.at(x + 1, y + 1), 0.5);
                mix(above, below, 0.5)
            })
            .collect();
        Self {
            width,
            height,
            pixels,
        }
    }

    /// The color at a place from 0 to 1 on both axes, mixed from the four pixels around it.
    fn smooth(&self, (x, y): (f64, f64)) -> [f32; 4] {
        let place = |share: f64, length: usize| {
            let at = (share * length as f64 - 0.5).clamp(0.0, (length - 1) as f64);
            (at as usize, at.fract() as f32)
        };
        let ((left, across), (top, down)) = (place(x, self.width), place(y, self.height));
        mix(
            mix(self.at(left, top), self.at(left + 1, top), across),
            mix(self.at(left, top + 1), self.at(left + 1, top + 1), across),
            down,
        )
    }
}

/// The levels a mipmap reads, and how much of the second.
fn levels(whole: Level, (columns, rows): (u32, u32), bias: f32) -> (Level, Option<(Level, f32)>) {
    let across = whole.width as f32 / columns as f32;
    let down = whole.height as f32 / rows as f32;
    let last = whole.width.max(whole.height).ilog2() as f32;
    let level = (across.max(down).log2() + bias).clamp(0.0, last);
    let mut first = whole;
    for _ in 0..level as usize {
        first = first.half();
    }
    let share = level.fract();
    let second = (share > 0.0).then(|| (first.half(), share));
    (first, second)
}

/// Four-byte pixels with straight alpha drawn at `columns` × `rows` through a filter.
pub(crate) fn reduce(
    bytes: &[u8],
    size: (u32, u32),
    (columns, rows): (u32, u32),
    filter: Filter,
) -> Option<Vec<u8>> {
    let whole = Level::read(bytes, size)?;
    let (first, second) = match filter {
        Filter::Pixelated => return crate::nearest::enlarge(bytes, size, (columns, rows)),
        Filter::Smooth => (whole, None),
        Filter::Mipmap { bias } => levels(whole, (columns, rows), bias),
    };
    let mut out = Vec::with_capacity(columns as usize * rows as usize * 4);
    for y in 0..rows {
        for x in 0..columns {
            let place = (
                (f64::from(x) + 0.5) / f64::from(columns),
                (f64::from(y) + 0.5) / f64::from(rows),
            );
            let mut color = first.smooth(place);
            if let Some((second, share)) = &second {
                color = mix(color, second.smooth(place), *share);
            }
            let [a, b, c, alpha] = color;
            let straight = |channel: f32| match alpha > 0.0 {
                true => (channel * 255.0 / alpha).round().clamp(0.0, 255.0) as u8,
                false => 0,
            };
            out.extend([straight(a), straight(b), straight(c), alpha.round() as u8]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first channel of one row of a 32 × 32 test image drawn `side` pixels wide.
    fn row(side: u32, row: u32, filter: Filter) -> Vec<i32> {
        let bytes: Vec<u8> = (0..32u32 * 32)
            .flat_map(|index| {
                let value = ((index % 32 * 97 + index / 32 * 31) % 256) as u8;
                [value, value, value, 255]
            })
            .collect();
        let out = reduce(&bytes, (32, 32), (side, side), filter).expect("reduced");
        let pixels = out.as_chunks::<4>().0;
        let from = (row * side) as usize;
        pixels[from..from + 8]
            .iter()
            .map(|p| i32::from(p[0]))
            .collect()
    }

    fn assert_near(found: &[i32], drawn: &[i32], within: i32) {
        let near = found
            .iter()
            .zip(drawn)
            .all(|(a, b)| (a - b).abs() <= within);
        assert!(near, "{found:?} {drawn:?}");
    }

    #[test]
    fn each_filter_draws_what_core_animation_draws() {
        let mipmap = |bias| Filter::Mipmap { bias };
        // Core Animation's picture is upside down: its row 4 of 8 is row 3 of the image.
        let drawn = [116, 248, 124, 0, 132, 8, 140, 16];
        assert_eq!(row(8, 3, Filter::Pixelated), drawn);
        let drawn = [116, 184, 124, 128, 68, 136, 76, 144];
        assert_near(&row(8, 3, Filter::Smooth), &drawn, 1);
        let drawn = [148, 120, 156, 96, 132, 104, 140, 112];
        assert_near(&row(8, 3, mipmap(0.0)), &drawn, 1);
        assert_near(&row(8, 3, mipmap(-1.0)), &drawn, 1);
        let drawn = [134, 131, 127, 123, 121, 122, 125, 126];
        assert_near(&row(8, 3, mipmap(1.0)), &drawn, 2);
        let drawn = [141, 126, 141, 110, 127, 113, 132, 119];
        assert_near(&row(8, 3, mipmap(0.5)), &drawn, 2);
    }

    #[test]
    fn a_level_between_two_mixes_them() {
        // 32 to 20 is level 0.68.
        let drawn = [116, 129, 117, 165, 114, 123, 137, 125];
        assert_near(&row(20, 15, Filter::Mipmap { bias: 0.0 }), &drawn, 3);
        let drawn = [140, 169, 69, 198, 123, 148, 178, 77];
        assert_near(&row(20, 15, Filter::Smooth), &drawn, 2);
    }

    #[test]
    fn a_clear_pixel_does_not_darken_its_neighbour() {
        let bytes = [200, 100, 50, 255, 0, 0, 0, 0];
        let out = reduce(&bytes, (2, 1), (1, 1), Filter::Smooth).expect("reduced");
        assert_eq!(out, [200, 100, 50, 128]);
    }
}
