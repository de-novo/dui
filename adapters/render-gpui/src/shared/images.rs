//! Loads each image once and keeps it for painting.

use super::{context::SharedPaintContext, image_content, image_view_box};
use crate::{RenderEnv, serialized_inline_svg_in_box, vector_image::Vector};
use serde_json::Value;
use std::{cell::RefCell, collections::BTreeMap, rc::Rc, sync::Arc};

pub(super) type Image = Arc<gpui::RenderImage>;

/// The columns and rows of a drawing, the bits of its unit and opacity, and the bits of
/// the content box it was laid out in.
type DrawnSize = (u32, u32, u32, u32, (u32, u32));
/// Inline SVG drawings by node id, at the last zoom level each was drawn at.
pub(super) type InlineSvgDrawings = BTreeMap<String, (DrawnSize, Option<Image>)>;

#[derive(Default)]
pub(crate) struct Images {
    pub(super) assets: BTreeMap<String, Arc<[u8]>>,
    decoded: BTreeMap<(String, u32), Option<Image>>,
    /// SVG files of content images, by source.
    pub(super) vectors: BTreeMap<String, Option<Rc<Vector>>>,
    /// This model's own drawings, by node id and what they were drawn for.
    own: BTreeMap<String, Option<Drawn>>,
    /// Those files at the last size each was drawn at.
    drawn: BTreeMap<(String, u32), (u32, u32, Option<Image>)>,
    /// Pictures of icon sets, likewise.
    pub(super) symbols: BTreeMap<String, ((u32, u32), Option<Image>)>,
    /// The visible texels of cropped images: see [`image_view_box`].
    pub(super) parts: image_view_box::Parts,
}

/// A drawing of the model: shapes for any size, or straight BGRA pixels for one.
#[derive(Clone)]
pub(super) enum Drawn {
    Shapes(Rc<Vector>),
    Pixels(Rc<image::RgbaImage>),
}

fn drawn(vector: &Vector) -> impl FnOnce(u32, u32) -> Option<image::RgbaImage> {
    move |width, height| image::RgbaImage::from_raw(width, height, vector.pixels(width, height)?)
}

impl Images {
    /// A picture with `columns` by `rows` device pixels and its adjustments, which `draw`
    /// makes at a number of columns and rows.
    fn adjusted_pixels(
        &mut self,
        (key, draw): (String, impl FnOnce(u32, u32) -> Option<image::RgbaImage>),
        (columns, rows): (u32, u32),
        opacity: f32,
        adjust: image_content::Adjust,
    ) -> Option<Image> {
        let key = (format!("{key}\u{0}{}", adjust.key()), opacity.to_bits());
        if let Some((width, height, image)) = self.drawn.get(&key)
            && (*width, *height) == (columns, rows)
        {
            return image.clone();
        }
        // A quarter turn swaps the sides after the drawing is made.
        let (width, height) = adjust.upright((columns, rows));
        let image = draw(width, height)
            .map(|pixels| crate::render_image(image_content::apply(pixels, adjust)))
            .and_then(|image| crate::image_with_opacity(image, opacity));
        if let Some((_, _, Some(old))) = self.drawn.insert(key, (columns, rows, image.clone())) {
            crate::raster::discard(old);
        }
        image
    }
}

impl SharedPaintContext {
    /// The store of this context's content images, to hand to other cards of the folder.
    pub(crate) fn image_store(&self) -> Rc<RefCell<Images>> {
        self.images.clone()
    }

    /// Draw content images from `store`, shared with other cards of the same folder.
    pub(crate) fn use_image_store(&mut self, store: Rc<RefCell<Images>>) {
        self.images = store;
    }

    /// Register archive bytes by assetSrc or src. Clones share this model's cache.
    pub fn insert_image_asset(&self, key: String, bytes: Arc<[u8]>) {
        let mut images = self.images.borrow_mut();
        images.assets.insert(key, bytes);
        images.decoded.clear();
        images.vectors.clear();
        images.drawn.clear();
        images.parts.clear();
        images.symbols.clear();
    }

    /// The bytes of an archive file by its path, for a picture inside a drawing.
    pub(super) fn asset_bytes(&self, asset: &str, env: &RenderEnv) -> Option<Arc<[u8]>> {
        let node = serde_json::json!({"props": {"assetSrc": {"kind": "literal", "value": asset}}});
        self.image_bytes(&node, env, &self.images.borrow())
    }

    /// The bytes of a content image: preloaded, in a data URL, or in the project.
    fn image_bytes(&self, node: &Value, env: &RenderEnv, images: &Images) -> Option<Arc<[u8]>> {
        let asset = crate::string_prop(node, "assetSrc");
        let src = crate::string_prop(node, "src");
        asset
            .iter()
            .chain(src.iter())
            .find_map(|key| images.assets.get(key).cloned())
            .or_else(|| data_bytes(src.as_deref()?))
            .or_else(|| {
                if self.archive_only {
                    None
                } else {
                    file_bytes(node, env)
                }
            })
            .filter(|bytes| bytes.len() <= MAX_IMAGE_BYTES)
    }

    /// A content image that is an SVG file, with the name it is cached under.
    pub(super) fn vector_image(
        &self,
        node: &Value,
        env: &RenderEnv,
    ) -> Option<(String, Rc<Vector>)> {
        let key = crate::string_prop(node, "assetSrc").or(crate::string_prop(node, "src"))?;
        let mut images = self.images.borrow_mut();
        let vector = match images.vectors.get(&key) {
            Some(vector) => vector.clone(),
            None => {
                let vector = self
                    .image_bytes(node, env, &images)
                    .and_then(|bytes| Vector::read(&bytes))
                    .map(Rc::new);
                images.vectors.insert(key.clone(), vector.clone());
                vector
            }
        };
        vector.map(|vector| (key, vector))
    }

    /// An SVG content image with `columns` by `rows` device pixels and its adjustments.
    pub(super) fn vector_pixels(
        &self,
        vector: (String, Rc<Vector>),
        size: (u32, u32),
        opacity: f32,
        adjust: image_content::Adjust,
    ) -> Option<Image> {
        let (key, vector) = vector;
        self.images
            .borrow_mut()
            .adjusted_pixels((key, drawn(&vector)), size, opacity, adjust)
    }

    /// The pixels of the drawing of node `id`, which `write` gives as a picture. Ids are of
    /// one model, so these never meet the drawings of other cards.
    pub(super) fn drawing_pixels(
        &self,
        id: &str,
        write: impl FnOnce() -> Option<Drawn>,
        size: (u32, u32),
        opacity: f32,
        adjust: image_content::Adjust,
    ) -> Option<Image> {
        let mut own = self.own_drawings.borrow_mut();
        let picture = own.own.entry(id.to_owned()).or_insert_with(write).clone()?;
        let key = id.to_owned();
        match picture {
            Drawn::Shapes(vector) => {
                own.adjusted_pixels((key, drawn(&vector)), size, opacity, adjust)
            }
            Drawn::Pixels(pixels) => {
                let draw = |_, _| Some((*pixels).clone());
                own.adjusted_pixels((key, draw), size, opacity, adjust)
            }
        }
    }

    #[cfg(test)]
    fn image(&self, node: &Value, env: &RenderEnv, opacity: f32) -> Option<Image> {
        self.adjusted_image(node, env, opacity, image_content::FROM_IMAGE)
    }

    /// A content image with its orientation, tint and mirroring applied.
    pub(super) fn adjusted_image(
        &self,
        node: &Value,
        env: &RenderEnv,
        opacity: f32,
        adjust: image_content::Adjust,
    ) -> Option<Image> {
        let asset = crate::string_prop(node, "assetSrc");
        let src = crate::string_prop(node, "src");
        let mut images = self.images.borrow_mut();
        let key = asset.as_ref().or(src.as_ref())?;
        let cache_key = (format!("{key}\u{0}{}", adjust.key()), opacity.to_bits());
        if let Some(cached) = images.decoded.get(&cache_key) {
            return cached.clone();
        }
        let loaded = self
            .image_bytes(node, env, &images)
            .and_then(|bytes| crate::decode_raster(&bytes, adjust.exif))
            .map(|pixels| crate::render_image(image_content::apply(pixels, adjust)))
            .and_then(|image| crate::image_with_opacity(image, opacity));
        images.decoded.insert(cache_key, loaded.clone());
        loaded
    }

    /// The drawing rasterized into `columns` by `rows` pixels for a content box of `content`
    /// CSS pixels.
    pub(super) fn svg(
        &self,
        node: &Value,
        env: &RenderEnv,
        (columns, rows, unit): (u32, u32, f32),
        content: (f32, f32),
        (color, text): (Option<u32>, crate::inline_svg::RootText),
        opacity: f32,
    ) -> Option<Image> {
        // Inline drawings are this model's own, so they stay out of the shared store.
        let mut drawings = self.inline_svg.borrow_mut();
        let id = node.get("id")?.as_str()?;
        let size = (
            columns,
            rows,
            unit.to_bits(),
            opacity.to_bits(),
            (content.0.to_bits(), content.1.to_bits()),
        );
        if let Some((drawn, image)) = drawings.get(id)
            && *drawn == size
        {
            return image.clone();
        }
        let root_box = Some((f64::from(content.0), f64::from(content.1)));
        let loaded = serialized_inline_svg_in_box(node, color, env, (root_box, text))
            .ok()
            .and_then(|svg| Vector::read(svg.as_bytes())?.drawing(columns, rows, unit))
            .and_then(|image| crate::image_with_opacity(image, opacity));
        if let Some((_, Some(old))) = drawings.insert(id.into(), (size, loaded.clone())) {
            crate::raster::discard(old);
        }
        loaded
    }
}

const MAX_IMAGE_BYTES: usize = 32 * 1024 * 1024;

fn data_bytes(src: &str) -> Option<Arc<[u8]>> {
    let url = data_url::DataUrl::process(src).ok()?;
    let mut bytes = Vec::new();
    url.decode(|chunk| {
        if bytes.len() + chunk.len() > MAX_IMAGE_BYTES {
            return Err(());
        }
        bytes.extend_from_slice(chunk);
        Ok(())
    })
    .ok()?;
    Some(bytes.into())
}

#[cfg(not(target_family = "wasm"))]
fn file_bytes(node: &Value, env: &RenderEnv) -> Option<Arc<[u8]>> {
    std::fs::read(crate::proven_image_path(node, env)?)
        .ok()
        .map(Into::into)
}

#[cfg(target_family = "wasm")]
fn file_bytes(_: &Value, _: &RenderEnv) -> Option<Arc<[u8]>> {
    None
}

#[cfg(test)]
mod tests {
    use super::{Drawn, data_bytes};
    use crate::{
        RenderEnv,
        shared::{context::SharedPaintContext, image_content},
        vector_image::Vector,
    };
    use serde_json::json;
    use std::{rc::Rc, sync::Arc};

    const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAADklEQVR4nGP4z8AAQg0AD3oDfnfpf5cAAAAASUVORK5CYII=";

    #[test]
    fn data_images_decode_once_and_retain_straight_alpha() {
        let context = SharedPaintContext::default();
        let node = json!({"props":{"src":{"kind":"literal","value":PNG}}});
        let env = RenderEnv::default();
        let a = context.image(&node, &env, 0.5).expect("decoded PNG");
        let b = context.clone().image(&node, &env, 0.5).expect("cached");
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(a.as_bytes(0), Some(&[0, 0, 255, 128, 255, 0, 0, 64][..]));
        assert_eq!(
            context
                .image(&node, &env, 1.)
                .expect("opaque")
                .as_bytes(0)
                .expect("frame")[3],
            255
        );
        assert!(data_bytes("data:image/png;base64,??").is_none());
        assert_eq!(
            &*data_bytes("data:image/png,%89PNG").expect("URL escapes"),
            b"\x89PNG"
        );
    }

    #[test]
    fn drawings_of_equal_ids_stay_with_their_own_card() {
        let filled = |color: &str| {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"><rect width="1" height="1" fill="{color}"/></svg>"#
            );
            Vector::read(svg.as_bytes())
        };
        let first = SharedPaintContext::default();
        let mut second = SharedPaintContext::default();
        second.use_image_store(first.image_store());
        let pixel = |card: &SharedPaintContext, color: &str| {
            let write = || filled(color).map(|vector| Drawn::Shapes(Rc::new(vector)));
            card.drawing_pixels("a", write, (1, 1), 1., image_content::FROM_IMAGE)
                .and_then(|image| Some(image.as_bytes(0)?.to_vec()))
        };
        assert_eq!(pixel(&first, "#ff0000"), Some(vec![0, 0, 255, 255]));
        assert_eq!(pixel(&second, "#0000ff"), Some(vec![255, 0, 0, 255]));
    }

    #[test]
    fn svg_text_has_latin_and_hangul_fallback_for_missing_families() {
        for label in ["Tea", "쌀"] {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="32"><text x="1" y="22" font-family="Absent, serif">{label}</text></svg>"#
            );
            let image = Vector::read(svg.as_bytes())
                .and_then(|svg| svg.drawing(64, 32, 1.))
                .expect("visible SVG text");
            assert!(
                image
                    .as_bytes(0)
                    .expect("pixels")
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel[3] > 0)
            );
        }
    }

    #[test]
    fn archived_svg_uses_verified_bytes_and_never_resolves_external_images() {
        let env = RenderEnv::default();
        let context = SharedPaintContext {
            archive_only: true,
            ..Default::default()
        };
        let node = json!({"props":{"assetSrc":{"kind":"literal","value":"asset-icon.svg"},"intrinsicWidth":{"kind":"literal","value":2}}});
        let svg=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 2 1"><rect width="1" height="1" fill="red"/><image href="file:///private" x="1" width="1" height="1"/></svg>"#;
        context.insert_image_asset("asset-icon.svg".into(), Arc::from(&svg[..]));
        let vector = context.vector_image(&node, &env).expect("SVG");
        let image = context
            .vector_pixels(vector, (2, 1), 1., image_content::FROM_IMAGE)
            .expect("pixels");
        assert_eq!(image.as_bytes(0), Some(&[0, 0, 255, 255, 0, 0, 0, 0][..]));
    }

    #[test]
    fn preloaded_assets_invalidate_misses_and_are_scoped_to_the_archive() {
        let env = RenderEnv::default();
        let context = SharedPaintContext::default();
        let node = json!({"props":{"assetSrc":{"kind":"literal","value":"asset-poster"}}});
        assert!(context.image(&node, &env, 1.).is_none());
        context.insert_image_asset("asset-poster".into(), data_bytes(PNG).expect("bytes"));
        assert_eq!(
            context
                .image(&node, &env, 1.)
                .expect("memory image")
                .size(0)
                .width
                .0,
            2
        );
        assert!(
            SharedPaintContext::default()
                .image(&node, &env, 1.)
                .is_none()
        );
        context.insert_image_asset("asset-poster".into(), Arc::from(&b"invalid"[..]));
        assert!(context.image(&node, &env, 1.).is_none());
    }
}
