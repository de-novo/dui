//! The natural size of images written into the document as `data:` URLs, and of SVG images.

use super::{
    MAX_IMAGE_BYTES,
    format::{intrinsic_dimensions, svg_absolute_length_px, svg_viewbox_ratio},
    literal_expr, set_natural_size,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Map, Value};

/// The media type and the bytes of a `data:` URL (RFC 2397, URL Standard §data URLs).
pub(super) fn data_url(url: &str) -> Option<(String, Vec<u8>)> {
    let body = url.trim();
    let (scheme, body) = body.split_at_checked(5)?;
    if !scheme.eq_ignore_ascii_case("data:") {
        return None;
    }
    let (head, body) = body.split_once(',')?;
    let mut bytes = Vec::with_capacity(body.len());
    let mut rest = body.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        let hex = (byte == b'%')
            .then(|| tail.get(..2))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match hex {
            Some(value) => {
                bytes.push(value);
                rest = &tail[2..];
            }
            None => {
                bytes.push(byte);
                rest = tail;
            }
        }
    }
    let mut parts = head.split(';').map(str::trim);
    let media = parts.next()?.to_ascii_lowercase();
    if parts.any(|part| part.eq_ignore_ascii_case("base64")) {
        bytes.retain(|byte| !byte.is_ascii_whitespace());
        bytes = STANDARD.decode(&bytes).ok()?;
    }
    (bytes.len() as u64 <= MAX_IMAGE_BYTES).then_some((media, bytes))
}

/// The size of an SVG image on its own (CSS Images 3 §4.1): what its root element says, and
/// 300 by 150 for a side it says nothing of. An image that has only a ratio takes the width
/// of its container and has no size here.
fn svg_size(bytes: &[u8]) -> Option<(f64, f64)> {
    let document = roxmltree::Document::parse(std::str::from_utf8(bytes).ok()?).ok()?;
    let root = document.root_element();
    if root.tag_name().name() != "svg" {
        return None;
    }
    let side = |name| root.attribute(name).and_then(svg_absolute_length_px);
    let ratio = root.attribute("viewBox").and_then(svg_viewbox_ratio);
    match (side("width"), side("height"), ratio) {
        (Some(width), Some(height), _) => Some((width, height)),
        (Some(width), None, Some(ratio)) => Some((width, width / ratio)),
        (None, Some(height), Some(ratio)) => Some((height * ratio, height)),
        (None, None, Some(_)) => None,
        (width, height, None) => Some((width.unwrap_or(300.0), height.unwrap_or(150.0))),
    }
}

/// Puts the size of an SVG image on its element.
pub(super) fn set_svg_size(props: &mut Map<String, Value>, bytes: &[u8]) {
    if super::has_responsive_size(props) {
        return;
    }
    let Some((width, height)) = svg_size(bytes) else {
        return;
    };
    for (name, value) in [("intrinsicWidth", width), ("intrinsicHeight", height)] {
        props.insert(name.into(), literal_expr(serde_json::json!(value)));
    }
}

/// Puts the natural size of the image in a `data:` URL on its element.
pub(super) fn set_data_url_size(props: &mut Map<String, Value>, url: &str) {
    let Some((media, bytes)) = data_url(url) else {
        return;
    };
    let extension = match media.as_str() {
        "image/svg+xml" => return set_svg_size(props, &bytes),
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => return,
    };
    if let Some(size) = intrinsic_dimensions(extension, &bytes) {
        set_natural_size(props, size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(url: &str) -> Option<(f64, f64)> {
        let mut props = Map::new();
        set_data_url_size(&mut props, url);
        let side = |name: &str| props.get(name)?.get("value")?.as_f64();
        side("intrinsicWidth").zip(side("intrinsicHeight"))
    }

    #[test]
    fn an_image_in_a_data_url_has_its_natural_size() {
        // The sizes Chrome gives `<img>` for these.
        let svg = |attributes: &str| {
            size(&format!(
                "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' {attributes}/%3E"
            ))
        };
        assert_eq!(svg("width='40' height='30'"), Some((40.0, 30.0)));
        assert_eq!(svg("width='50' viewBox='0 0 24 12'"), Some((50.0, 25.0)));
        assert_eq!(svg("width='50'"), Some((50.0, 150.0)));
        assert_eq!(svg(""), Some((300.0, 150.0)));
        // As wide as its container.
        assert_eq!(svg("viewBox='0 0 24 24'"), None);
        let gif =
            "data:image/gif;base64,R0lGODlhAwACAIAAAAAAAP///yH5BAAAAAAALAAAAAADAAIAAAIChF8AOw==";
        assert_eq!(size(gif), Some((3.0, 2.0)));
        assert_eq!(size("data:text/plain,a"), None);
        assert_eq!(size("a.png"), None);
    }
}
