//! The alpha of the pictures that float areas come from (`wrapShape`, CSS Shapes 1 §6.1
//! `shape-outside: url()`).
//!
//! Layout reads a float area from the alpha of the picture and never from its bytes, so the
//! producer that copies the picture into the archive decodes it and writes its alpha on the
//! `asset` reference. A PNG or WebP picture in its stored orientation gives its alpha
//! channel, and a GIF picture the alpha of its first frame (CSS Shapes 1 §6.1: an animated
//! image's shape comes from its first frame). A JPEG picture has no alpha, so all of it is
//! opaque and only its shown size is read. Any other picture (SVG) keeps no alpha and its
//! area stays reported. A picture larger than `MAX_PIXELS` is never decoded.

use super::style_images::materialize_css_image;
use super::{MaterializeOutcome, Materializer};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use dui_core::image_header::{
    exif_block_orientation, jpeg_dimensions, natural_size, png_orientation,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;

/// The largest picture, in pixels, whose alpha is written.
const MAX_PIXELS: usize = 4096 * 4096;

/// Copies the picture of each `wrapShape` declaration of an element into the archive and
/// writes its alpha on the asset reference.
pub(super) fn materialize_wrap_shapes(
    node: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    for declaration in node
        .get_mut("style")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if declaration["property"] == "wrapShape"
            && let Some(value) = declaration.get_mut("value")
        {
            materialize_css_image(value, materializer, outcome);
            add_alpha(value, materializer);
        }
    }
}

fn add_alpha(value: &mut Value, materializer: &Materializer) {
    if value["kind"] == "token" {
        if let Some(resolved) = value.get_mut("resolved") {
            add_alpha(resolved, materializer);
        }
        return;
    }
    let Some(reference) = value
        .pointer_mut("/paint/reference")
        .filter(|reference| reference["kind"] == "asset")
    else {
        return;
    };
    let (Some(asset), Some(digest)) = (reference["asset"].as_str(), reference["sha256"].as_str())
    else {
        return;
    };
    let Some(bytes) = archived_bytes(materializer, asset, digest) else {
        return;
    };
    let alpha = if jpeg_dimensions(&bytes).is_some() {
        jpeg_alpha(&bytes)
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        webp_alpha(&bytes)
    } else if bytes.starts_with(b"GIF8") {
        gif_alpha(&bytes)
    } else {
        png_alpha(&bytes)
    };
    if let (Some(alpha), Some(object)) = (alpha, reference.as_object_mut()) {
        object.insert("alpha".into(), alpha);
    }
}

/// The bytes of an archived asset, from any folder the run writes or reads assets in,
/// when their digest is the one the reference names.
fn archived_bytes(materializer: &Materializer, asset: &str, digest: &str) -> Option<Vec<u8>> {
    materializer
        .project_destinations
        .iter()
        .chain(&materializer.archive_destinations)
        .chain(std::iter::once(&materializer.archive))
        .filter_map(|folder| fs::read(folder.join(asset)).ok())
        .find(|bytes| format!("{:x}", Sha256::digest(bytes)) == digest)
}

/// The `alpha` of a JPEG picture: opaque everywhere, at the size it is shown.
fn jpeg_alpha(bytes: &[u8]) -> Option<Value> {
    let size = natural_size(bytes)?;
    let (width, height) = (size.width as usize, size.height as usize);
    if width.saturating_mul(height) > MAX_PIXELS {
        return None;
    }
    Some(alpha_value(width, height, &vec![255; width * height]))
}

fn alpha_value(width: usize, height: usize, alpha: &[u8]) -> Value {
    serde_json::json!({
        "width": width,
        "height": height,
        "values": STANDARD.encode(alpha),
    })
}

/// The `alpha` of a PNG picture: its alpha channel at its natural size, one byte per
/// pixel. A rotated or mirrored picture, or one too large, has none.
fn png_alpha(bytes: &[u8]) -> Option<Value> {
    if png_orientation(bytes) != 1 {
        return None;
    }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let (width, height) = (reader.info().width as usize, reader.info().height as usize);
    if width == 0 || height == 0 || width.saturating_mul(height) > MAX_PIXELS {
        return None;
    }
    let mut raw = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut raw).ok()?;
    let pixels = &raw[..info.buffer_size()];
    let alpha: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => pixels.iter().skip(3).step_by(4).copied().collect(),
        png::ColorType::GrayscaleAlpha => pixels.iter().skip(1).step_by(2).copied().collect(),
        png::ColorType::Rgb | png::ColorType::Grayscale => vec![255; width * height],
        png::ColorType::Indexed => return None,
    };
    (alpha.len() == width * height).then(|| alpha_value(width, height, &alpha))
}

/// The `alpha` of a WebP picture: its alpha channel at its natural size, of the first frame
/// of an animated one. A rotated or mirrored picture, or one too large, has none.
fn webp_alpha(bytes: &[u8]) -> Option<Value> {
    let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let (width, height) = decoder.dimensions();
    let (width, height) = (width as usize, height as usize);
    if width == 0 || height == 0 || width.saturating_mul(height) > MAX_PIXELS {
        return None;
    }
    let exif = decoder.exif_metadata().ok()?;
    if exif.is_some_and(|exif| exif_block_orientation(&exif) != 1) {
        return None;
    }
    if !decoder.has_alpha() {
        return Some(alpha_value(width, height, &vec![255; width * height]));
    }
    decoder.set_memory_limit(MAX_PIXELS * 4);
    let mut raw = vec![0u8; decoder.output_buffer_size()?];
    decoder.read_image(&mut raw).ok()?;
    let alpha: Vec<u8> = raw.iter().skip(3).step_by(4).copied().collect();
    (alpha.len() == width * height).then(|| alpha_value(width, height, &alpha))
}

/// The `alpha` of a GIF picture: its first frame drawn on its transparent logical screen.
/// A picture too large has none.
fn gif_alpha(bytes: &[u8]) -> Option<Value> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let limit = std::num::NonZeroU64::new((MAX_PIXELS * 4) as u64)?;
    options.set_memory_limit(gif::MemoryLimit::Bytes(limit));
    let mut decoder = options.read_info(std::io::Cursor::new(bytes)).ok()?;
    let (width, height) = (usize::from(decoder.width()), usize::from(decoder.height()));
    if width == 0 || height == 0 || width.saturating_mul(height) > MAX_PIXELS {
        return None;
    }
    let frame = decoder.read_next_frame().ok()??;
    let (left, top) = (usize::from(frame.left), usize::from(frame.top));
    let (frame_width, frame_height) = (usize::from(frame.width), usize::from(frame.height));
    if frame.buffer.len() != frame_width * frame_height * 4 {
        return None;
    }
    let mut alpha = vec![0u8; width * height];
    for (row, line) in frame.buffer.chunks_exact(frame_width * 4).enumerate() {
        let y = top + row;
        if y >= height {
            break;
        }
        for (column, pixel) in line.as_chunks::<4>().0.iter().enumerate() {
            let x = left + column;
            if x < width {
                alpha[y * width + x] = pixel[3];
            }
        }
    }
    Some(alpha_value(width, height, &alpha))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(width: u32, height: u32, color: png::ColorType, pixels: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("header");
        writer.write_image_data(pixels).expect("pixels");
        writer.finish().expect("finish");
        out
    }

    #[test]
    fn the_alpha_channel_of_a_png_becomes_padded_base64() {
        let rgba = [1, 2, 3, 0, 1, 2, 3, 255, 1, 2, 3, 128, 1, 2, 3, 255];
        let alpha = png_alpha(&encoded(2, 2, png::ColorType::Rgba, &rgba)).expect("alpha");
        assert_eq!(
            alpha,
            serde_json::json!({"width": 2, "height": 2, "values": "AP+A/w=="})
        );
        let gray = png_alpha(&encoded(3, 1, png::ColorType::Grayscale, &[0, 9, 9])).expect("gray");
        assert_eq!(gray["values"], "////");
        assert_eq!(png_alpha(b"not a png"), None);
    }

    #[test]
    fn the_alpha_channel_of_a_webp_becomes_padded_base64() {
        let rgba = [1, 2, 3, 0, 1, 2, 3, 255, 1, 2, 3, 128, 1, 2, 3, 255];
        let mut out = Vec::new();
        image_webp::WebPEncoder::new(&mut out)
            .encode(&rgba, 2, 2, image_webp::ColorType::Rgba8)
            .expect("encoded");
        assert_eq!(
            webp_alpha(&out).expect("alpha"),
            serde_json::json!({"width": 2, "height": 2, "values": "AP+A/w=="})
        );
        assert_eq!(webp_alpha(b"RIFF\0\0\0\0WEBPnot"), None);
    }

    /// A GIF of a 3 by 2 screen whose first frame, 2 by 1 at (1, 1), has a transparent
    /// pixel and an opaque one, and whose second frame is opaque everywhere.
    fn gif() -> Vec<u8> {
        let mut out = Vec::new();
        {
            let palette = [0, 0, 0, 255, 0, 0];
            let mut encoder = gif::Encoder::new(&mut out, 3, 2, &palette).expect("encoder");
            let first = gif::Frame {
                left: 1,
                top: 1,
                width: 2,
                height: 1,
                transparent: Some(0),
                buffer: std::borrow::Cow::Owned(vec![0, 1]),
                ..gif::Frame::default()
            };
            encoder.write_frame(&first).expect("first");
            let second = gif::Frame {
                width: 3,
                height: 2,
                buffer: std::borrow::Cow::Owned(vec![1; 6]),
                ..gif::Frame::default()
            };
            encoder.write_frame(&second).expect("second");
        }
        out
    }

    #[test]
    fn a_gif_gives_the_alpha_of_its_first_frame_on_its_screen() {
        let alpha = gif_alpha(&gif()).expect("alpha");
        // 0, 0, 0 / 0, 0, 255 as base64.
        assert_eq!(
            alpha,
            serde_json::json!({"width": 3, "height": 2, "values": "AAAAAAD/"})
        );
        assert_eq!(gif_alpha(b"GIF89a"), None);
    }

    /// A JPEG of `width` by `height` with only the markers the size is read from.
    fn jpeg(width: u16, height: u16) -> Vec<u8> {
        let mut out = vec![0xff, 0xd8, 0xff, 0xc0, 0, 11, 8];
        out.extend(height.to_be_bytes());
        out.extend(width.to_be_bytes());
        out.extend([1, 1, 0x11, 0, 0xff, 0xd9]);
        out
    }

    #[test]
    fn a_jpeg_is_opaque_at_its_size() {
        let alpha = jpeg_alpha(&jpeg(3, 2)).expect("alpha");
        assert_eq!(
            alpha,
            serde_json::json!({"width": 3, "height": 2, "values": "////////"})
        );
        assert_eq!(jpeg_alpha(&jpeg(5000, 5000)), None);
    }
}
