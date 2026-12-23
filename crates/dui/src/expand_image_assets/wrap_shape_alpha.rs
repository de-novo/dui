//! The alpha of the pictures that float areas come from (`wrapShape`, CSS Shapes 1 §6.1
//! `shape-outside: url()`).
//!
//! Layout reads a float area from the alpha of the picture and never from its bytes, so the
//! producer that copies the picture into the archive decodes it and writes its alpha on the
//! `asset` reference. A PNG picture in its stored orientation gives its alpha channel. A
//! JPEG picture has no alpha, so all of it is opaque and only its shown size is read. Any
//! other picture (WebP, GIF, SVG) keeps no alpha and its area stays reported.

use super::style_images::materialize_css_image;
use super::{MaterializeOutcome, Materializer};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use dui_core::image_header::{jpeg_dimensions, natural_size, png_orientation};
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
