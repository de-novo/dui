//! Capture PNGs and compare RGB coverage independently of alpha.
use png::{BitDepth, ColorType};
use std::{
    error::Error,
    fs,
    io::{Cursor, Read},
    path::Path,
};

mod report;
pub use report::*;
#[cfg(test)]
mod tests;

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
const MAX_BYTES: usize = 128 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub pixels: Vec<u8>,
}

fn length(width: usize, height: usize, channels: usize) -> Result<usize> {
    if !matches!(channels, 3 | 4) {
        return Err("expected RGB or RGBA".into());
    }
    width
        .checked_mul(height)
        .filter(|&n| n > 0 && n <= MAX_BYTES / 4)
        .map(|n| n * channels)
        .ok_or_else(|| "invalid or oversized image dimensions".into())
}

impl Image {
    pub fn validate(&self) -> Result<()> {
        if length(self.width, self.height, self.channels)? != self.pixels.len() {
            return Err("pixel buffer size mismatch".into());
        }
        Ok(())
    }
    fn rgb(&self, at: usize) -> &[u8] {
        let start = at * self.channels;
        &self.pixels[start..start + 3]
    }
}

pub fn read(path: &Path) -> Result<Image> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    decode(&bytes).map_err(|e| format!("{}: {e}", path.display()).into())
}

pub fn decode(bytes: &[u8]) -> Result<Image> {
    if bytes.len() > MAX_BYTES {
        return Err("oversized PNG".into());
    }
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_limits(png::Limits { bytes: MAX_BYTES });
    let info = decoder.read_header_info()?;
    if info.interlaced
        || info.bit_depth != BitDepth::Eight
        || !matches!(info.color_type, ColorType::Rgb | ColorType::Rgba)
    {
        return Err("expected non-interlaced 8-bit RGB or RGBA PNG".into());
    }
    let (width, height, channels) = (
        info.width as usize,
        info.height as usize,
        info.color_type.samples(),
    );
    let mut pixels = vec![0; length(width, height, channels)?];
    let mut reader = decoder.read_info()?;
    let frame = reader.next_frame(&mut pixels)?;
    if frame.width as usize != width
        || frame.height as usize != height
        || frame.buffer_size() != pixels.len()
    {
        return Err("incomplete PNG frame".into());
    }
    reader.finish()?;
    Ok(Image {
        width,
        height,
        channels,
        pixels,
    })
}

pub fn encode(width: usize, height: usize, rgba: &[u8]) -> Result<Vec<u8>> {
    if length(width, height, 4)? != rgba.len() {
        return Err("RGBA pixel buffer size mismatch".into());
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width.try_into()?, height.try_into()?);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(rgba)?;
    writer.finish()?;
    Ok(bytes)
}

pub fn write(path: &Path, width: usize, height: usize, rgba: &[u8]) -> Result<()> {
    Ok(fs::write(path, encode(width, height, rgba)?)?)
}

pub fn pixel_at(image: &Image, x: usize, y: usize) -> Result<[u8; 3]> {
    image.validate()?;
    if x >= image.width || y >= image.height {
        return Err(format!(
            "pixel coordinate out of bounds: {x},{y} in {}x{}",
            image.width, image.height
        )
        .into());
    }
    Ok(image.rgb(y * image.width + x).try_into()?)
}

pub fn rgba_pixels(image: &Image) -> Result<Vec<u8>> {
    image.validate()?;
    if image.channels == 4 {
        return Ok(image.pixels.clone());
    }
    Ok(image
        .pixels
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2], 255])
        .collect())
}

fn outside(color: &[u8], other: &Image, x: usize, y: usize, limit: u8) -> bool {
    color.iter().enumerate().any(|(c, &value)| {
        let (mut low, mut high) = (255u8, 0u8);
        for ny in y.saturating_sub(1)..=(y + 1).min(other.height - 1) {
            for nx in x.saturating_sub(1)..=(x + 1).min(other.width - 1) {
                let v = other.rgb(ny * other.width + nx)[c];
                low = low.min(v);
                high = high.max(v);
            }
        }
        value < low.saturating_sub(limit) || value > high.saturating_add(limit)
    })
}

fn compare(a: &Image, b: &Image, limit: u8, exact: bool) -> Result<Vec<u8>> {
    if a.width != b.width || a.height != b.height {
        return Err("the sizes differ".into());
    }
    a.validate()?;
    b.validate()?;
    Ok((0..a.width * a.height)
        .map(|at| {
            let (p, q) = (a.rgb(at), b.rgb(at));
            if !p.iter().zip(q).any(|(&v, &w)| v.abs_diff(w) > limit) {
                return 0;
            }
            let (x, y) = (at % a.width, at / a.width);
            u8::from(exact || outside(p, b, x, y, limit) || outside(q, a, x, y, limit))
        })
        .collect())
}

pub fn marks(ours: &Image, theirs: &Image, limit: u8) -> Result<Vec<u8>> {
    compare(ours, theirs, limit, false)
}
pub fn exact_marks(ours: &Image, theirs: &Image, limit: u8) -> Result<Vec<u8>> {
    compare(ours, theirs, limit, true)
}

pub fn difference(ours: &Image, theirs: &Image, limit: u8) -> Result<(usize, String)> {
    let mut count = 0;
    let (mut left, mut top, mut right, mut bottom) = (ours.width, ours.height, 0, 0);
    for (at, set) in marks(ours, theirs, limit)?.into_iter().enumerate() {
        if set == 0 {
            continue;
        }
        let (x, y) = (at % ours.width, at / ours.width);
        count += 1;
        left = left.min(x);
        right = right.max(x);
        top = top.min(y);
        bottom = bottom.max(y);
    }
    let text = if count == 0 {
        String::new()
    } else {
        format!(
            "{count} pixels in {}x{} at {left},{top}",
            right - left + 1,
            bottom - top + 1
        )
    };
    Ok((count, text))
}
