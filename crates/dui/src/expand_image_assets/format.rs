//! What the bytes of an image say: its type and its own size.

use dui_core::image_header::{
    NaturalSize, jpeg_dimensions, jpeg_orientation, png_dimensions, png_orientation,
    raster::{gif_dimensions, webp_prefix_dimensions},
};

pub(super) fn image_extension(path: &str) -> Option<&'static str> {
    Some(
        match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "png" => "png",
            "jpg" | "jpeg" => "jpg",
            "gif" => "gif",
            "webp" => "webp",
            "avif" => "avif",
            "svg" => "svg",
            _ => return None,
        },
    )
}

/// The type of an image by its bytes, as the extension its asset gets.
pub(super) fn image_type(bytes: &[u8]) -> Option<&'static str> {
    ["png", "jpg", "gif", "webp", "avif", "svg"]
        .into_iter()
        .find(|extension| image_magic_matches(extension, bytes))
}

pub(super) fn image_magic_matches(extension: &str, bytes: &[u8]) -> bool {
    match extension {
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "gif" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        "webp" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
        "avif" => bytes
            .get(4..12)
            .is_some_and(|bytes| bytes.starts_with(b"ftypavif")),
        "svg" => {
            let start = bytes
                .iter()
                .position(|byte| !byte.is_ascii_whitespace())
                .unwrap_or(bytes.len());
            bytes[start..].starts_with(b"<svg") || bytes[start..].starts_with(b"<?xml")
        }
        _ => false,
    }
}

pub(super) fn intrinsic_dimensions(extension: &str, bytes: &[u8]) -> Option<NaturalSize> {
    let (width, height) = match extension {
        "png" => png_dimensions(bytes),
        "jpg" => jpeg_dimensions(bytes),
        "gif" => gif_dimensions(bytes),
        "webp" => webp_prefix_dimensions(bytes),
        _ => None,
    }
    .filter(|(width, height)| *width > 0 && *height > 0)?;
    // Chrome 151 ignores the Exif data of a WebP image.
    let orientation = match extension {
        "png" => png_orientation(bytes),
        "jpg" => jpeg_orientation(bytes),
        _ => 1,
    };
    Some(NaturalSize::shown(width, height, orientation))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct CssImageEvidence {
    pub(super) width: Option<f64>,
    pub(super) height: Option<f64>,
    pub(super) ratio: Option<f64>,
}

// SVG Tiny 1.2/CSS lengths used as intrinsic dimensions. Percentages are not
// intrinsic lengths, so they deliberately yield no evidence (SVG 2 §8.3 and
// CSS Images 3 §5.2).
pub(super) fn svg_absolute_length_px(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    let split = raw
        .find(|c: char| c.is_ascii_alphabetic() || c == '%')
        .unwrap_or(raw.len());
    let (number, unit) = raw.split_at(split);
    let value = number.trim().parse::<f64>().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    Some(match unit.trim().to_ascii_lowercase().as_str() {
        "" | "px" => value,
        "pt" => value * 96.0 / 72.0,
        "pc" => value * 16.0,
        "in" => value * 96.0,
        "cm" => value * 96.0 / 2.54,
        "mm" => value * 96.0 / 25.4,
        "q" => value * 96.0 / 101.6,
        _ => return None,
    })
}

pub(super) fn svg_viewbox_ratio(raw: &str) -> Option<f64> {
    let parts = raw
        .split([',', ' ', '\t', '\r', '\n'])
        .filter(|part| !part.is_empty())
        .map(str::parse::<f64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let [_, _, width, height] = parts.as_slice() else {
        return None;
    };
    (width.is_finite() && height.is_finite() && *width > 0.0 && *height > 0.0)
        .then_some(width / height)
}

pub(super) fn svg_intrinsic_evidence(bytes: &[u8]) -> CssImageEvidence {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return CssImageEvidence::default();
    };
    let Ok(document) = roxmltree::Document::parse(text) else {
        return CssImageEvidence::default();
    };
    let root = document.root_element();
    if root.tag_name().name() != "svg" {
        return CssImageEvidence::default();
    }
    let width = root.attribute("width").and_then(svg_absolute_length_px);
    let height = root.attribute("height").and_then(svg_absolute_length_px);
    let ratio = root
        .attribute("viewBox")
        .and_then(svg_viewbox_ratio)
        .or_else(|| match (width, height) {
            (Some(width), Some(height)) if width > 0.0 && height > 0.0 => Some(width / height),
            _ => None,
        });
    // Partial dimensions without a ratio are ambiguous here: an unsupported attribute
    // form is indistinguishable from an absent one after this bounded parse. Keep only
    // evidence that determines the missing axis (or both axes) exactly.
    if ratio.is_none() && !(width.is_some() && height.is_some()) {
        return CssImageEvidence::default();
    }
    CssImageEvidence {
        width,
        height,
        ratio,
    }
}
