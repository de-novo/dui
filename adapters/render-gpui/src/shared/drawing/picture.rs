//! The pixels of a picture inside a drawing and how they are read between their centers.

use super::light;
use crate::raster::{Pixel, Raster, premultiply};
use dui_core::source_model::{DrawColorSpace, DrawInterpolation, DrawTile};

/// A picture's premultiplied pixels in the space the drawing mixes colors in.
#[derive(Clone)]
pub(super) struct Picture {
    pub(super) width: i32,
    pub(super) height: i32,
    pub(super) pixels: Vec<Pixel>,
    /// Its own size: the pixels of a file, the units of a drawing or an element.
    pub(super) natural: (f64, f64),
}

impl Picture {
    /// From straight BGRA bytes.
    pub(super) fn from_bgra(
        bytes: &[u8],
        (width, height): (u32, u32),
        natural: (f64, f64),
        space: DrawColorSpace,
    ) -> Self {
        let pixels = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&[blue, green, red, alpha]| {
                let color = [red, green, blue, alpha].map(|byte| f32::from(byte) / 255.0);
                premultiply(light::straight(color, DrawColorSpace::Srgb, space))
            })
            .collect();
        Self {
            width: width as i32,
            height: height as i32,
            pixels,
            natural,
        }
    }

    /// The part `x y width height` of the picture, in its own size's units, that lies on
    /// whole pixels, or a resampled copy of it.
    pub(super) fn part(self, [x, y, width, height]: [f64; 4]) -> Self {
        let across = f64::from(self.width) / self.natural.0;
        let down = f64::from(self.height) / self.natural.1;
        let (left, top) = (x * across, y * down);
        let (columns, rows) = (
            (width * across).round().max(1.0),
            (height * down).round().max(1.0),
        );
        let step = (width * across / columns, height * down / rows);
        let reader = Reader {
            tiles: [DrawTile::Decal; 2],
            interpolation: DrawInterpolation::Low,
        };
        let mut pixels = Vec::with_capacity((columns * rows) as usize);
        for row in 0..rows as i32 {
            for column in 0..columns as i32 {
                let u = left + (f64::from(column) + 0.5) * step.0;
                let v = top + (f64::from(row) + 0.5) * step.1;
                pixels.push(reader.between(&self, (u, v), |t| t));
            }
        }
        Self {
            width: columns as i32,
            height: rows as i32,
            pixels,
            natural: (width, height),
        }
    }

    /// The picture at half its size, each pixel the mean of the ones it covers.
    fn halved(&self) -> Self {
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let span = |at: i32, from: i32, to: i32| {
            let start = at * from / to;
            start..((at + 1) * from / to).max(start + 1)
        };
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for row in 0..height {
            for column in 0..width {
                let mut sum = [0.0; 4];
                let mut count = 0.0;
                for y in span(row, self.height, height) {
                    for x in span(column, self.width, width) {
                        let pixel = self.pixels[(y * self.width + x) as usize];
                        for (sum, value) in sum.iter_mut().zip(pixel) {
                            *sum += value;
                        }
                        count += 1.0;
                    }
                }
                pixels.push(sum.map(|value| value / count));
            }
        }
        Self {
            width,
            height,
            pixels,
            natural: self.natural,
        }
    }

    /// The copy of the picture to read when `shrink` of its pixels fall on one of the
    /// target's.
    pub(super) fn level(self, interpolation: DrawInterpolation, shrink: f64) -> Self {
        let halvings = match interpolation {
            DrawInterpolation::None | DrawInterpolation::Low => 0,
            DrawInterpolation::Medium | DrawInterpolation::High => {
                shrink.max(1.0).log2().round() as u32
            }
            // [`super::shrink`] makes its copy in one step.
            DrawInterpolation::Stepped => 0,
        };
        (0..halvings).fold(self, |picture, _| picture.halved())
    }
}

/// A raster as straight BGRA bytes.
pub(super) fn bgra(raster: &Raster) -> Option<image::RgbaImage> {
    let mut bytes = Vec::with_capacity(raster.pixels.len() * 4);
    for &pixel in &raster.pixels {
        let straight = light::unpremultiplied(pixel);
        let [red, green, blue, alpha] =
            straight.map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8);
        bytes.extend([blue, green, red, alpha]);
    }
    image::RgbaImage::from_raw(raster.width as u32, raster.height as u32, bytes)
}

/// How a picture is read past its edges and between its pixels.
#[derive(Clone, Copy)]
pub(super) struct Reader {
    pub(super) tiles: [DrawTile; 2],
    pub(super) interpolation: DrawInterpolation,
}

/// The index of a picture's pixel that lies at `at`, or `None` where nothing is.
pub(super) fn tiled(tile: DrawTile, at: i32, length: i32) -> Option<i32> {
    match tile {
        DrawTile::Pad => Some(at.clamp(0, length - 1)),
        DrawTile::Repeat => Some(at.rem_euclid(length)),
        DrawTile::Reflect => {
            let at = at.rem_euclid(2 * length);
            Some(if at < length { at } else { 2 * length - 1 - at })
        }
        DrawTile::Decal => (0..length).contains(&at).then_some(at),
    }
}

/// The weights of the four pixels around a point at `t` between the middle two, by the
/// cubic of Mitchell and Netravali with B and C of a third (<https://doi.org/10.1145/54852.378514>).
fn cubic(t: f64) -> [f32; 4] {
    let near = |x: f64| (7.0 * x * x * x - 12.0 * x * x + 16.0 / 3.0) / 6.0;
    let far = |x: f64| (-7.0 / 3.0 * x * x * x + 12.0 * x * x - 20.0 * x + 32.0 / 3.0) / 6.0;
    [far(1.0 + t), near(t), near(1.0 - t), far(2.0 - t)].map(|weight| weight as f32)
}

/// What Core Graphics lets the second of two pixels count at `t` between them, measured on
/// macOS 26.5 by `scripts/platforms/core-image-proof.mjs` and at sizes from 1.25 to 64 times.
fn stepped(t: f64) -> f64 {
    const SHARES: [f64; 9] = [0.0, 0.0625, 0.125, 0.25, 0.5, 0.75, 0.875, 0.9375, 1.0];
    SHARES[(t.clamp(0.0, 1.0) * 8.0).round() as usize]
}

impl Reader {
    fn texel(&self, picture: &Picture, column: i32, row: i32) -> Pixel {
        let at = tiled(self.tiles[0], column, picture.width).zip(tiled(
            self.tiles[1],
            row,
            picture.height,
        ));
        at.map_or([0.0; 4], |(column, row)| {
            picture.pixels[(row * picture.width + column) as usize]
        })
    }

    /// The picture at `(u, v)`, in its pixels. `grows` says that a pixel of the picture
    /// covers more than one of the target's.
    pub(super) fn read(&self, picture: &Picture, (u, v): (f64, f64), grows: bool) -> Pixel {
        match self.interpolation {
            DrawInterpolation::None => self.texel(picture, u.floor() as i32, v.floor() as i32),
            DrawInterpolation::High if grows => self.bicubic(picture, u, v),
            DrawInterpolation::Stepped => self.between(picture, (u, v), stepped),
            DrawInterpolation::Low | DrawInterpolation::Medium | DrawInterpolation::High => {
                self.between(picture, (u, v), |t| t)
            }
        }
    }

    /// Mixes the nearest four pixels; `share` is what the second of two counts at a place
    /// between them.
    fn between(&self, picture: &Picture, (u, v): (f64, f64), share: fn(f64) -> f64) -> Pixel {
        let (across, down) = ((u - 0.5).fract_floor(), (v - 0.5).fract_floor());
        let weights = |t: f64| [(1.0 - share(t)) as f32, share(t) as f32];
        self.weighed(
            picture,
            (across.0, down.0),
            &weights(across.1),
            &weights(down.1),
        )
    }

    fn bicubic(&self, picture: &Picture, u: f64, v: f64) -> Pixel {
        let (across, down) = ((u - 0.5).fract_floor(), (v - 0.5).fract_floor());
        let first = (across.0 - 1, down.0 - 1);
        let sum = self.weighed(picture, first, &cubic(across.1), &cubic(down.1));
        // The cubic overshoots at edges; a color never exceeds its alpha.
        let alpha = sum[3].clamp(0.0, 1.0);
        [
            sum[0].clamp(0.0, alpha),
            sum[1].clamp(0.0, alpha),
            sum[2].clamp(0.0, alpha),
            alpha,
        ]
    }

    fn weighed(
        &self,
        picture: &Picture,
        (left, top): (i32, i32),
        across: &[f32],
        down: &[f32],
    ) -> Pixel {
        let mut sum = [0.0; 4];
        for (row, down) in (top..).zip(down) {
            for (column, across) in (left..).zip(across) {
                let weight = across * down;
                if weight == 0.0 {
                    continue;
                }
                let pixel = self.texel(picture, column, row);
                for (sum, value) in sum.iter_mut().zip(pixel) {
                    *sum += value * weight;
                }
            }
        }
        sum
    }
}

trait Split {
    /// The whole number below and the rest. A rest that no color can show is none, so a
    /// picture on the target's own pixels keeps them exactly.
    fn fract_floor(self) -> (i32, f64);
}

impl Split for f64 {
    fn fract_floor(self) -> (i32, f64) {
        let whole = (self + 1.0 / 1024.0).floor();
        let rest = self - whole;
        (whole as i32, if rest < 1.0 / 1024.0 { 0.0 } else { rest })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(values: &[f32]) -> Picture {
        Picture {
            width: values.len() as i32,
            height: 1,
            pixels: values.iter().map(|&value| [value, 0.0, 0.0, 1.0]).collect(),
            natural: (values.len() as f64, 1.0),
        }
    }

    fn reads(tile: DrawTile, interpolation: DrawInterpolation, u: f64) -> Pixel {
        let reader = Reader {
            tiles: [tile, DrawTile::Pad],
            interpolation,
        };
        reader.read(&row(&[0.2, 0.4, 1.0]), (u, 0.5), true)
    }

    #[test]
    fn a_picture_continues_past_its_edges_as_its_tiles_say() {
        let nearest = |tile, u| reads(tile, DrawInterpolation::None, u);
        assert_eq!(nearest(DrawTile::Pad, 4.5)[0], 1.0);
        assert_eq!(nearest(DrawTile::Repeat, 4.5)[0], 0.4);
        assert_eq!(nearest(DrawTile::Reflect, 4.5)[0], 0.4);
        assert_eq!(nearest(DrawTile::Reflect, 3.5)[0], 1.0);
        assert_eq!(nearest(DrawTile::Repeat, -0.5)[0], 1.0);
        assert_eq!(nearest(DrawTile::Decal, 4.5), [0.0; 4]);
    }

    #[test]
    fn between_two_pixels_a_picture_is_mixed_from_them() {
        let at = |interpolation, u| reads(DrawTile::Pad, interpolation, u)[0];
        assert_eq!(at(DrawInterpolation::Low, 1.5), 0.4);
        assert!((at(DrawInterpolation::Low, 1.0) - 0.3).abs() < 1e-6);
        // The first pixel of three times the size: a third is nearest to three eighths.
        assert!((at(DrawInterpolation::Stepped, 0.5 + 1.0 / 3.0) - 0.25).abs() < 1e-6);
        assert!((at(DrawInterpolation::Stepped, 1.0) - 0.3).abs() < 1e-6);
        // The weights of a cubic add up to one, whatever the place.
        for t in [0.0, 0.3, 0.5, 0.9] {
            assert!((cubic(t).iter().sum::<f32>() - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn a_smaller_copy_averages_and_a_part_is_cut_out() {
        let small = row(&[0.0, 1.0, 0.5, 0.5]).level(DrawInterpolation::Medium, 2.0);
        assert_eq!(
            (small.width, small.pixels[0][0], small.pixels[1][0]),
            (2, 0.5, 0.5)
        );
        let part = row(&[0.2, 0.4, 1.0]).part([1.0, 0.0, 2.0, 1.0]);
        assert_eq!(
            (part.width, part.pixels[0][0], part.pixels[1][0]),
            (2, 0.4, 1.0)
        );
        assert_eq!(part.natural, (2.0, 1.0));
    }
}
