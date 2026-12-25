//! Images a box paints with: decoding with orientation, caching by source, and opacity.

use crate::{RValue, RenderEnv};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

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
            if !url.starts_with("https://") && !url.starts_with("http://") {
                return None;
            }
            let output = std::process::Command::new("curl")
                .args([
                    "-L",
                    "--silent",
                    "--show-error",
                    "--fail",
                    "--max-time",
                    "8",
                    url,
                ])
                .output()
                .ok()?;
            output.status.success().then_some(output.stdout)
        }
        _ => None,
    }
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
