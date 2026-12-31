//! Images a box paints with: decoding with orientation, caching by source, and opacity.

use crate::{RValue, RenderEnv};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

/// Finds the bytes of a URL among the resources that dui keeps.
pub type SavedImage = fn(&str) -> Option<Vec<u8>>;

static SAVED_IMAGE: OnceLock<SavedImage> = OnceLock::new();

/// Takes the images of other sites only from `saved` from now on. Nothing is downloaded.
pub fn use_saved_images(saved: SavedImage) {
    // The first one stays: the images it gave are kept.
    let _ = SAVED_IMAGE.set(saved);
}

/// Where the images of other sites come from when none may be downloaded. `DUI_OFFLINE` holds
/// also in a program that names no saved images.
fn saved_images() -> Option<SavedImage> {
    let asked =
        || std::env::var_os("DUI_OFFLINE").is_some_and(|value| !value.is_empty() && value != "0");
    SAVED_IMAGE
        .get()
        .copied()
        .or_else(|| asked().then_some(|_| None))
}

/// Why an image of another site is not drawn. Nothing is asked while downloads are allowed.
pub(crate) fn missing_offline(paint: &Value, env: &RenderEnv) -> Option<&'static str> {
    let external = paint.pointer("/reference/kind").and_then(Value::as_str) == Some("external");
    (external && saved_images().is_some() && crate::raster::intrinsic(paint, env).is_none())
        .then_some("offline: the image of another site has no readable copy in the cache")
}

// Window::with_element_opacity is private. GPUI stores straight-alpha BGRA,
// so a translucent sprite only needs its alpha channel scaled.
pub(crate) fn image_with_opacity(
    image: Arc<gpui::RenderImage>,
    opacity: f32,
) -> Option<Arc<gpui::RenderImage>> {
    if opacity >= 1. {
        return Some(image);
    }
    let size = image.size(0);
    let mut data = image.as_bytes(0)?.to_vec();
    fade(&mut data, opacity);
    let buffer = image::RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, data)?;
    Some(Arc::new(gpui::RenderImage::new(
        smallvec::SmallVec::from_elem(image::Frame::new(buffer), 1),
    )))
}

/// Gives straight-alpha pixels an opacity.
pub(crate) fn fade(pixels: &mut [u8], opacity: f32) {
    if opacity < 1.0 {
        for alpha in pixels.iter_mut().skip(3).step_by(4) {
            *alpha = (f32::from(*alpha) * opacity).round() as u8;
        }
    }
}

/// The member of an image paint that keeps its pixels as they are stored.
pub(crate) const STORED_PIXELS: &str = "storedPixels";

/// Marks the images that backgrounds, masks and borders draw without their Exif orientation:
/// `image-orientation: none` applies to them too (CSS Images 3 §image-orientation). An image
/// from another origin keeps its orientation, or the page could read it.
pub(crate) fn orient_paint_images(values: &mut BTreeMap<String, RValue>) {
    if !matches!(values.get("imageOrientation"), Some(RValue::Keyword(keyword)) if keyword == "none")
    {
        return;
    }
    fn mark(paint: Option<&mut Value>) {
        if let Some(Value::Object(paint)) = paint
            && paint.get("kind").and_then(Value::as_str) == Some("image")
            && paint
                .get("reference")
                .and_then(|reference| reference.get("kind"))
                .and_then(Value::as_str)
                != Some("external")
        {
            paint.insert(STORED_PIXELS.into(), true.into());
        }
    }
    for (property, value) in values.iter_mut() {
        match value {
            RValue::FillLayers(layers)
                if matches!(
                    property.as_str(),
                    "fillLayers" | "maskLayers" | "foregroundLayers"
                ) =>
            {
                for layer in layers
                    .get_mut("layers")
                    .and_then(Value::as_array_mut)
                    .into_iter()
                    .flatten()
                {
                    mark(layer.get_mut("paint"));
                }
            }
            RValue::NineSlice(image) => mark(image.get_mut("source")),
            RValue::FillLayers(_)
            | RValue::Length(_)
            | RValue::Calculation(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_) => {}
        }
    }
}

/// Decodes raster bytes into straight-alpha BGRA pixels. With `exif` the image's own Exif
/// orientation is applied (CSS Images 3 `image-orientation: from-image`). Browsers read it
/// from JPEG and PNG files, not from WebP ones.
pub(crate) fn decode_raster(bytes: &[u8], exif: bool) -> Option<image::RgbaImage> {
    use image::ImageDecoder;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits.clone());
    let exif = exif
        && matches!(
            reader.format(),
            Some(image::ImageFormat::Jpeg | image::ImageFormat::Png)
        );
    let mut decoder = reader.into_decoder().ok()?;
    limits.reserve(decoder.total_bytes()).ok()?;
    let orientation = decoder.orientation().ok();
    let mut image = image::DynamicImage::from_decoder(decoder).ok()?;
    if exif && let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    let mut data = image.into_rgba8();
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(data)
}

pub(crate) fn render_image(data: image::RgbaImage) -> Arc<gpui::RenderImage> {
    Arc::new(gpui::RenderImage::new(smallvec::SmallVec::from_elem(
        image::Frame::new(data),
        1,
    )))
}

pub(crate) fn fill_image_bytes(reference: &Value, env: &RenderEnv) -> Option<Vec<u8>> {
    match reference.get("kind").and_then(Value::as_str) {
        Some("asset") => {
            let asset = reference.get("asset").and_then(Value::as_str)?;
            if asset.starts_with("asset-") && !asset.contains('/') && !asset.contains('\\') {
                std::fs::read(env.asset_dir.as_ref()?.join(asset)).ok()
            } else {
                None
            }
        }
        Some("project") => {
            let path = reference.get("path").and_then(Value::as_str)?;
            let path = PathBuf::from(path);
            let path = if path.is_absolute() {
                path
            } else {
                std::env::current_dir().ok()?.join(path)
            };
            std::fs::read(path).ok()
        }
        Some("external") => {
            let url = reference.get("url").and_then(Value::as_str)?;
            external_image(url, saved_images())
        }
        _ => None,
    }
}

fn external_image(url: &str, saved: Option<SavedImage>) -> Option<Vec<u8>> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return None;
    }
    if let Some(saved) = saved {
        return saved(url);
    }
    let output = std::process::Command::new("curl")
        .args([
            "-L",
            "--silent",
            "--show-error",
            "--fail",
            "--max-time",
            "8",
            "--user-agent",
            dui_core::source_model::PICTURE_USER_AGENT,
            url,
        ])
        .output()
        .ok()?;
    output.status.success().then_some(output.stdout)
}

thread_local! {
    static FILL_IMAGE_CACHE: RefCell<BTreeMap<String, Option<Arc<gpui::RenderImage>>>> = const {
        RefCell::new(BTreeMap::new())
    };
}

pub(crate) fn fill_paint_image(paint: &Value, env: &RenderEnv) -> Option<Arc<gpui::RenderImage>> {
    match paint.get("kind").and_then(Value::as_str) {
        Some("image") => {
            let reference = paint.get("reference")?;
            let exif = paint.get(STORED_PIXELS).is_none();
            let key = format!("{exif}{}", serde_json::to_string(reference).ok()?);
            FILL_IMAGE_CACHE.with(|cache| {
                if let Some(image) = cache.borrow().get(&key) {
                    return image.clone();
                }
                let image = fill_image_bytes(reference, env)
                    .and_then(|bytes| decode_raster(&bytes, exif))
                    .map(render_image);
                cache.borrow_mut().insert(key, image.clone());
                image
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    const SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="4"/>"#;

    /// Regression: `--offline` and `DUI_OFFLINE` did not stop the download.
    #[test]
    fn offline_takes_an_image_of_another_site_from_the_cache_and_asks_nobody() {
        let site = TcpListener::bind("127.0.0.1:0").expect("a port");
        let url = format!("http://{}/a.svg", site.local_addr().expect("an address"));
        assert_eq!(external_image(&url, Some(|_| None)), None);
        assert_eq!(
            external_image(&url, Some(|_| Some(SVG.to_vec()))).as_deref(),
            Some(SVG)
        );
        site.set_nonblocking(true).expect("a port that is asked");
        let asked = site.accept().map(|_| ()).map_err(|error| error.kind());
        assert_eq!(asked, Err(std::io::ErrorKind::WouldBlock));

        // The same port sees the download that is allowed online.
        site.set_nonblocking(false).expect("a port that waits");
        let answer = thread::spawn(move || {
            let (mut visitor, _) = site.accept().expect("a visitor");
            let mut head = [0; 1024];
            let size = visitor.read(&mut head).expect("a request");
            let asked = String::from_utf8_lossy(&head[..size]).into_owned();
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", SVG.len());
            visitor.write_all(head.as_bytes()).expect("a head");
            visitor.write_all(SVG).expect("a body");
            asked
        });
        assert_eq!(external_image(&url, None).as_deref(), Some(SVG));
        let asked = answer.join().expect("an answer");
        let name = dui_core::source_model::PICTURE_USER_AGENT;
        assert!(
            asked.contains(&format!("User-Agent: {name}\r\n")),
            "{asked}"
        );
        assert!(!asked.contains("Referer"), "{asked}");
    }

    #[test]
    fn an_image_without_a_saved_copy_is_reported_as_not_drawn() {
        use_saved_images(|url| url.ends_with("saved.svg").then(|| SVG.to_vec()));
        let env = RenderEnv::default();
        let reason = |kind: &str, name: &str| {
            let url = format!("https://site.example/{name}");
            let layer = json!({"paint": {"kind": "image",
                "reference": {"kind": kind, "url": url, "asset": "asset-none.png"}}});
            let mask = crate::effects::unreadable(&layer, &env).map(str::to_owned);
            let fill = crate::fill_layers::validate(&json!({ "layers": [layer] }), &env)
                .map(|issue| issue.reason);
            if kind == "external" {
                assert_eq!(mask, fill, "a mask keeps the reason");
            }
            fill
        };
        assert_eq!(reason("external", "saved.svg"), None);
        let missing = reason("external", "gone.png").expect("a reason");
        assert!(missing.starts_with("offline: "), "{missing}");
        assert_eq!(reason("asset", "gone.png"), None);
    }
}
