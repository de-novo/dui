use crate::expanded_json::Document;
use dui_core::image_header::{
    NaturalSize, jpeg_dimensions, jpeg_orientation, png_dimensions, png_orientation,
};
use dui_core::source_model::{self as sm, Node, SourceModel};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

mod natural_size;

const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Default)]
pub struct MaterializeOutcome {
    pub copied: usize,
    pub bytes: u64,
    pub linked: usize,
}

struct Materializer {
    project: Option<PathBuf>,
    /// The client build output an executed document was served from (`executedDocument`).
    served_root: Option<PathBuf>,
    archive: PathBuf,
    project_destinations: Vec<PathBuf>,
    archive_destinations: Vec<PathBuf>,
    by_digest: BTreeSet<String>,
    validated_archive_assets: BTreeMap<String, Option<NaturalSize>>,
    total: u64,
    written: BTreeSet<(PathBuf, String)>,
    written_names: BTreeSet<String>,
    /// The SVG images of this run, for their natural sizes.
    svg_bytes: BTreeMap<String, Vec<u8>>,
}

/// Share one bounded image budget across the executed screens in a viewport.
/// The combined document cannot retain any one screen's served directory.
pub(crate) struct ExecutedImages(Materializer);

impl ExecutedImages {
    pub(crate) fn new(output: &Path) -> Self {
        let destination = parent_directory(output).unwrap_or_default();
        Self(Materializer {
            project: None,
            served_root: None,
            archive: destination.clone(),
            project_destinations: vec![destination],
            archive_destinations: Vec::new(),
            by_digest: BTreeSet::new(),
            validated_archive_assets: BTreeMap::new(),
            total: 0,
            written: BTreeSet::new(),
            written_names: BTreeSet::new(),
            svg_bytes: BTreeMap::new(),
        })
    }

    pub(crate) fn attach(
        &mut self,
        model: &mut SourceModel,
        dependencies: &BTreeMap<String, String>,
    ) {
        let Some(root) = model
            .executed_document
            .as_ref()
            .and_then(|doc| served_root_path(&doc.served_root))
        else {
            return;
        };
        for component in &mut model.components {
            self.visit(&mut component.root, &root, dependencies);
            self.css_images(&mut component.root, &root);
        }
    }

    /// See [`materialize_css_images`]. A tree that does not read back keeps its images.
    fn css_images(&mut self, node: &mut Node, served_root: &Path) {
        let Ok(mut value) = serde_json::to_value(&*node) else {
            return;
        };
        self.0.served_root = Some(served_root.to_path_buf());
        materialize_css_images(&mut value, &mut self.0, &mut MaterializeOutcome::default());
        self.0.served_root = None;
        if let Ok(updated) = serde_json::from_value(value) {
            *node = updated;
        }
    }

    fn visit(&mut self, node: &mut Node, root: &Path, dependencies: &BTreeMap<String, String>) {
        if let Node::Element(element) = node
            && element.tag == "img"
        {
            let prop = |key: &str| match element.props.get(key) {
                Some(sm::Expr::Literal { value }) => value.as_str(),
                _ => None,
            };
            if prop("data-dui-image-status") == Some("loaded")
                && let Some(path) = prop(crate::browserless_expand::EXECUTED_IMAGE_PATH_PROP)
                && let Some(asset) = self.copy_loaded(root, path, dependencies)
            {
                element.props.insert(
                    "assetSrc".into(),
                    sm::Expr::Literal {
                        value: Value::String(asset),
                    },
                );
            }
        }
        if !matches!(node, Node::Branch(_)) {
            for child in node.children_mut() {
                self.visit(child, root, dependencies)
            }
        }
    }

    fn copy_loaded(
        &mut self,
        root: &Path,
        url: &str,
        dependencies: &BTreeMap<String, String>,
    ) -> Option<String> {
        use std::io::Read;
        if url.starts_with("//") || url.contains('\\') {
            return None;
        }
        let (path, extension) = served_image_path(root, url)?;
        let digest = dependencies.get(path.to_str()?)?;
        let mut bytes = Vec::new();
        fs::File::open(&path)
            .ok()?
            .take(MAX_IMAGE_BYTES + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if format!("{:x}", Sha256::digest(&bytes)) != *digest {
            return None;
        }
        self.0.validate_image(digest, extension, &bytes)?;
        let asset = format!("asset-{digest}.{extension}");
        self.0
            .write_asset(&self.0.project_destinations.clone(), &asset, &bytes)?;
        Some(asset)
    }
}

fn image_extension(path: &str) -> Option<&'static str> {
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

fn image_magic_matches(extension: &str, bytes: &[u8]) -> bool {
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

fn gif_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 10 || !(bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
        return None;
    }
    Some((
        u16::from_le_bytes(bytes[6..8].try_into().ok()?) as u32,
        u16::from_le_bytes(bytes[8..10].try_into().ok()?) as u32,
    ))
}

/// Canvas size from the first chunk of a WebP container (RFC 9649 §2.5–§2.7).
fn webp_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 30 || !bytes.starts_with(b"RIFF") || bytes.get(8..12) != Some(b"WEBP") {
        return None;
    }
    let le24 = |at: usize| -> Option<u32> {
        let part = bytes.get(at..at + 3)?;
        Some(u32::from(part[0]) | u32::from(part[1]) << 8 | u32::from(part[2]) << 16)
    };
    match bytes.get(12..16)? {
        b"VP8X" => Some((le24(24)? + 1, le24(27)? + 1)),
        b"VP8L" => {
            if bytes.get(20) != Some(&0x2f) {
                return None;
            }
            let bits = u32::from_le_bytes(bytes.get(21..25)?.try_into().ok()?);
            Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
        }
        b"VP8 " => {
            if bytes.get(23..26) != Some(&[0x9d, 0x01, 0x2a]) {
                return None;
            }
            let width = u16::from_le_bytes(bytes.get(26..28)?.try_into().ok()?) & 0x3fff;
            let height = u16::from_le_bytes(bytes.get(28..30)?.try_into().ok()?) & 0x3fff;
            Some((u32::from(width), u32::from(height)))
        }
        _ => None,
    }
}

fn intrinsic_dimensions(extension: &str, bytes: &[u8]) -> Option<NaturalSize> {
    let (width, height) = match extension {
        "png" => png_dimensions(bytes),
        "jpg" => jpeg_dimensions(bytes),
        "gif" => gif_dimensions(bytes),
        "webp" => webp_dimensions(bytes),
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

/// Put the natural size of an image on its element. The orientation goes with it, because
/// `imageOrientation: none` lays out the stored size while the natural size stays turned.
fn set_natural_size(props: &mut serde_json::Map<String, Value>, size: NaturalSize) {
    for (name, value) in [
        ("intrinsicWidth", size.width),
        ("intrinsicHeight", size.height),
    ] {
        props.insert(name.into(), literal_expr(serde_json::json!(value)));
    }
    if size.orientation == 1 {
        props.remove("intrinsicOrientation");
    } else {
        props.insert(
            "intrinsicOrientation".into(),
            literal_expr(serde_json::json!(size.orientation)),
        );
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct CssImageEvidence {
    width: Option<f64>,
    height: Option<f64>,
    ratio: Option<f64>,
}

// SVG Tiny 1.2/CSS lengths used as intrinsic dimensions. Percentages are not
// intrinsic lengths, so they deliberately yield no evidence (SVG 2 §8.3 and
// CSS Images 3 §5.2).
fn svg_absolute_length_px(raw: &str) -> Option<f64> {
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

fn svg_viewbox_ratio(raw: &str) -> Option<f64> {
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

fn svg_intrinsic_evidence(bytes: &[u8]) -> CssImageEvidence {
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

/// Map a same-origin path the executor loaded into the served build output, exactly as
/// `ExecutedDocument` defines it: the served root joined with the URL path. The file must
/// stay inside the served root.
fn served_image_path(served_root: &Path, url_path: &str) -> Option<(PathBuf, &'static str)> {
    if !url_path.starts_with('/') || url_path.contains('?') || url_path.contains('#') {
        return None;
    }
    let root = served_root.canonicalize().ok()?;
    let file = url::Url::from_directory_path(&root)
        .ok()?
        .join(url_path.trim_start_matches('/'))
        .ok()?
        .to_file_path()
        .ok()?;
    let extension = image_extension(file.to_str()?)?;
    let full = file.canonicalize().ok()?;
    (full.starts_with(&root) && full.is_file()).then_some((full, extension))
}

fn served_root_of(model: &Value) -> Option<PathBuf> {
    let root = model.get("executedDocument")?.get("servedRoot")?.as_str()?;
    served_root_path(root)
}

fn served_root_path(root: &str) -> Option<PathBuf> {
    url::Url::parse(root).ok()?.to_file_path().ok()
}

fn project_image_path(project: &Path, src: &str) -> Option<(PathBuf, &'static str)> {
    let src = src.split('#').next().unwrap_or(src);
    if src.is_empty()
        || src.contains('?')
        || src.contains('%')
        || src.contains('\\')
        || src.chars().any(char::is_control)
        || src.starts_with("//")
    {
        return None;
    }
    let first = src.split('/').next().unwrap_or_default();
    if first.contains(':') {
        return None;
    }
    let absolute = src.starts_with('/');
    let mut relative = src.trim_start_matches('/').to_owned();
    while let Some(rest) = relative.strip_prefix("./") {
        relative = rest.to_owned();
    }
    if relative.is_empty()
        || relative
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    let extension = image_extension(&relative)?;
    let root = project.canonicalize().ok()?;
    let mut candidates = vec![root.join(&relative)];
    if absolute {
        candidates.push(root.join("public").join(&relative));
    }
    for candidate in candidates {
        let Ok(full) = candidate.canonicalize() else {
            continue;
        };
        if full.starts_with(&root) && full.is_file() {
            return Some((full, extension));
        }
    }
    None
}

fn asset_name_parts(asset: &str) -> Option<(&str, &'static str)> {
    let rest = asset.strip_prefix("asset-")?;
    let (digest, extension) = rest.rsplit_once('.')?;
    if digest.len() != 64
        || !digest
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        || extension != extension.to_ascii_lowercase()
    {
        return None;
    }
    let canonical = image_extension(asset)?;
    Some((digest, canonical))
}

fn literal_string(expr: &Value) -> Option<&str> {
    (expr.get("kind")?.as_str()? == "literal")
        .then(|| expr.get("value")?.as_str())
        .flatten()
}

fn literal_expr(value: Value) -> Value {
    serde_json::json!({"kind":"literal","value":value})
}

/// Marks an image whose file the project does not have, so that the browser's own picture of
/// a broken image and the alternative text stand for it.
pub const BROKEN_IMAGE_PROP: &str = "imageBroken";

/// Whether an `<input>` is a button with a picture.
fn is_image_input(props: &serde_json::Map<String, Value>, input: bool) -> bool {
    input
        && props
            .get("type")
            .and_then(literal_string)
            .is_some_and(|kind| kind.eq_ignore_ascii_case("image"))
}

impl Materializer {
    /// Whether an address inside the project leads to nothing. An address elsewhere may exist.
    fn is_missing(&self, src: &str) -> bool {
        let head = src.split(['/', '?', '#']).next().unwrap_or_default();
        self.project.is_some() && !src.is_empty() && !src.starts_with("//") && !head.contains(':')
    }

    fn account_digest(&mut self, digest: &str, bytes: u64) -> Option<()> {
        if self.by_digest.contains(digest) {
            return Some(());
        }
        let total = self.total.checked_add(bytes)?;
        if total > MAX_TOTAL_BYTES {
            return None;
        }
        self.total = total;
        self.by_digest.insert(digest.to_owned());
        Some(())
    }

    fn write_asset(&mut self, destinations: &[PathBuf], asset: &str, bytes: &[u8]) -> Option<()> {
        let mut wrote = false;
        for destination in destinations {
            let key = (destination.clone(), asset.to_owned());
            let path = destination.join(asset);
            if fs::read(&path).is_ok_and(|existing| existing == bytes) {
                self.written.insert(key);
                continue;
            }
            if self.written.insert(key.clone()) {
                let written = tempfile::NamedTempFile::new_in(destination)
                    .ok()
                    .and_then(|mut temporary| {
                        temporary.write_all(bytes).ok()?;
                        temporary.persist(&path).ok()
                    })
                    .is_some();
                if !written {
                    self.written.remove(&key);
                    return None;
                }
                wrote = true;
            }
        }
        if wrote {
            self.written_names.insert(asset.to_owned());
        }
        Some(())
    }

    fn validate_image(
        &mut self,
        digest: &str,
        extension: &str,
        bytes: &[u8],
    ) -> Option<Option<NaturalSize>> {
        if bytes.is_empty()
            || bytes.len() as u64 > MAX_IMAGE_BYTES
            || !image_magic_matches(extension, bytes)
        {
            return None;
        }
        self.account_digest(digest, bytes.len() as u64)?;
        Some(intrinsic_dimensions(extension, bytes))
    }

    fn copy_archived(&mut self, asset: &str) -> Option<Option<NaturalSize>> {
        if let Some(dimensions) = self.validated_archive_assets.get(asset) {
            return Some(*dimensions);
        }
        let (digest, extension) = asset_name_parts(asset)?;
        let bytes = fs::read(self.archive.join(asset)).ok()?;
        if format!("{:x}", Sha256::digest(&bytes)) != digest {
            return None;
        }
        let dimensions = self.validate_image(digest, extension, &bytes)?;
        self.write_asset(&self.archive_destinations.clone(), asset, &bytes)?;
        self.validated_archive_assets
            .insert(asset.to_owned(), dimensions);
        Some(dimensions)
    }

    fn materialize(&mut self, src: &str) -> Option<(String, Option<NaturalSize>)> {
        let project = self.project.as_ref()?;
        let (path, extension) = project_image_path(project, src)?;
        self.materialize_file(&path, extension)
    }

    fn materialize_served(&mut self, url_path: &str) -> Option<(String, Option<NaturalSize>)> {
        let served_root = self.served_root.as_ref()?;
        let (path, extension) = served_image_path(served_root, url_path)?;
        self.materialize_file(&path, extension)
    }

    fn materialize_file(
        &mut self,
        path: &Path,
        extension: &'static str,
    ) -> Option<(String, Option<NaturalSize>)> {
        let bytes = fs::read(path).ok()?;
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let dimensions = self.validate_image(&digest, extension, &bytes)?;
        let asset = format!("asset-{digest}.{extension}");
        self.write_asset(&self.project_destinations.clone(), &asset, &bytes)?;
        if extension == "svg" {
            self.svg_bytes.insert(asset.clone(), bytes);
        }
        Some((asset, dimensions))
    }

    fn validate_css_image_bytes(
        &mut self,
        digest: &str,
        extension: &str,
        bytes: &[u8],
    ) -> Option<CssImageEvidence> {
        let raster = self.validate_image(digest, extension, bytes)?;
        if extension == "svg" {
            return Some(svg_intrinsic_evidence(bytes));
        }
        let dimensions = raster.map(|size| (f64::from(size.width), f64::from(size.height)));
        Some(match dimensions {
            Some((width, height)) => CssImageEvidence {
                width: Some(width),
                height: Some(height),
                ratio: (width > 0.0 && height > 0.0).then_some(width / height),
            },
            None => CssImageEvidence::default(),
        })
    }

    fn validate_css_file(
        &mut self,
        path: &Path,
        extension: &'static str,
    ) -> Option<CssImageEvidence> {
        let bytes = fs::read(path).ok()?;
        let digest = format!("{:x}", Sha256::digest(&bytes));
        self.validate_css_image_bytes(&digest, extension, &bytes)
    }

    fn project_css_image(&mut self, path: &str) -> Option<Option<CssImageEvidence>> {
        let project = self.project.as_ref()?;
        let (file, extension) = project_image_path(project, path)?;
        Some(self.validate_css_file(&file, extension))
    }

    fn served_css_image(&mut self, path: &str) -> Option<Option<CssImageEvidence>> {
        let served_root = self.served_root.as_ref()?;
        let url_path = format!("/{}", path.trim_start_matches('/'));
        let (file, extension) = served_image_path(served_root, &url_path)?;
        Some(self.validate_css_file(&file, extension))
    }

    fn archived_css_image(&mut self, asset: &str) -> Option<CssImageEvidence> {
        let (digest, extension) = asset_name_parts(asset)?;
        let bytes = fs::read(self.archive.join(asset)).ok()?;
        if format!("{:x}", Sha256::digest(&bytes)) != digest {
            return None;
        }
        self.validate_css_image_bytes(digest, extension, &bytes)
    }

    /// Copy the image a CSS `url()` names (a list-marker image) beside the model, with
    /// its natural size. Served output first, then the project, like
    /// [`Self::css_image_evidence`].
    fn publish_css_image(&mut self, path: &str) -> Option<(Value, CssImageEvidence)> {
        let url_path = format!("/{}", path.trim_start_matches('/'));
        let (file, extension) = self
            .served_root
            .as_ref()
            .and_then(|root| served_image_path(root, &url_path))
            .or_else(|| project_image_path(self.project.as_ref()?, path))?;
        let bytes = fs::read(file).ok()?;
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let evidence = self.validate_css_image_bytes(&digest, extension, &bytes)?;
        let asset = format!("asset-{digest}.{extension}");
        self.write_asset(&self.project_destinations.clone(), &asset, &bytes)?;
        let reference = serde_json::json!({
            "kind": "asset", "asset": asset, "sha256": digest, "bytes": bytes.len(),
        });
        Some((reference, evidence))
    }

    /// Evidence for one CSS image reference. Executed same-origin resources are
    /// served-output paths; project references remain the fallback because the
    /// neutral model does not distinguish those two source forms yet. Missing or
    /// invalid bytes are deliberately not negative proof: relative URL resolution
    /// is bounded in the current model, so absence of evidence stays unknown.
    fn css_image_evidence(
        &mut self,
        reference: &sm::FillImageReference,
    ) -> Option<CssImageEvidence> {
        match reference {
            sm::FillImageReference::Project { path } => {
                if let Some(result) = self.served_css_image(path) {
                    return result;
                }
                self.project_css_image(path).flatten()
            }
            sm::FillImageReference::Asset { asset, .. } => self.archived_css_image(asset),
            sm::FillImageReference::External { .. } => None,
        }
    }
}

fn annotate_image_style_value(value: &mut sm::StyleValue, materializer: &mut Materializer) {
    let original = std::mem::replace(
        value,
        sm::StyleValue::Keyword {
            value: "none".into(),
        },
    );
    *value = match original {
        sm::StyleValue::Image {
            paint,
            mut intrinsic_width,
            mut intrinsic_height,
            mut intrinsic_ratio,
        } => {
            if let sm::FillPaint::Image { reference } = &paint
                && let Some(evidence) = materializer.css_image_evidence(reference)
            {
                intrinsic_width = evidence.width;
                intrinsic_height = evidence.height;
                intrinsic_ratio = evidence.ratio;
            }
            sm::StyleValue::Image {
                paint,
                intrinsic_width,
                intrinsic_height,
                intrinsic_ratio,
            }
        }
        sm::StyleValue::Token { token, resolved } => {
            if let Some(mut resolved) = resolved {
                annotate_image_style_value(&mut resolved, materializer);
                sm::StyleValue::Token {
                    token,
                    resolved: Some(resolved),
                }
            } else {
                sm::StyleValue::Token {
                    token,
                    resolved: None,
                }
            }
        }
        sm::StyleValue::Unresolved {
            text,
            reason,
            refinement,
        } => {
            if let Some(mut refinement) = refinement {
                annotate_image_style_value(&mut refinement, materializer);
                sm::StyleValue::Unresolved {
                    text,
                    reason,
                    refinement: Some(refinement),
                }
            } else {
                sm::StyleValue::Unresolved {
                    text,
                    reason,
                    refinement: None,
                }
            }
        }
        other => other,
    };
}

fn annotate_image_styles(element: &mut sm::Element, materializer: &mut Materializer) {
    for declaration in &mut element.style {
        if declaration.property == sm::StyleProperty::ListStyleImage {
            annotate_image_style_value(&mut declaration.value, materializer);
        }
    }
    // The cascade copies the winning image into the marker, which layout reads.
    if let Some(marker) = element.marker.as_deref_mut()
        && let sm::ListMarkerContent::Image { image, .. } = &mut marker.content
    {
        annotate_image_style_value(image, materializer);
    }
}

/// Publish the project image of a CSS image value (`list-style-image`, a marker image):
/// copy its bytes as an archive asset, point the value at it and stamp its natural size.
fn materialize_css_image(
    value: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    match value.get("kind").and_then(Value::as_str) {
        Some("token") => {
            if let Some(resolved) = value.get_mut("resolved") {
                materialize_css_image(resolved, materializer, outcome);
            }
        }
        Some("image") => {
            let Some(path) = value
                .pointer("/paint/reference")
                .filter(|reference| reference["kind"] == "project")
                .and_then(|reference| reference["path"].as_str())
                .map(str::to_owned)
            else {
                return;
            };
            let Some((reference, evidence)) = materializer.publish_css_image(&path) else {
                return;
            };
            value["paint"]["reference"] = reference;
            for (key, side) in [
                ("intrinsicWidth", evidence.width),
                ("intrinsicHeight", evidence.height),
                ("intrinsicRatio", evidence.ratio),
            ] {
                if let (Some(side), Some(object)) = (side, value.as_object_mut()) {
                    object.insert(key.into(), serde_json::json!(side));
                }
            }
            outcome.linked += 1;
        }
        _ => {}
    }
}

/// The list-marker image of an element: its marker content and its `listStyleImage` winners.
fn materialize_marker_images(
    node: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    if let Some(image) = node
        .pointer_mut("/marker/content")
        .filter(|content| content["kind"] == "image")
        .and_then(|content| content.get_mut("image"))
    {
        materialize_css_image(image, materializer, outcome);
    }
    for declaration in node
        .get_mut("style")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if declaration["property"] == "listStyleImage"
            && let Some(value) = declaration.get_mut("value")
        {
            materialize_css_image(value, materializer, outcome);
        }
    }
}

/// Generated boxes hold the anonymous image boxes of `content: url()`.
fn materialize_generated_boxes(
    node: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    if let Some(boxes) = node
        .get_mut("generatedBoxes")
        .and_then(Value::as_object_mut)
    {
        for side in ["before", "after"] {
            if let Some(generated) = boxes.get_mut(side) {
                materialize_node_in(generated, materializer, outcome, true);
            }
        }
    }
}

/// The CSS images of an executed tree: list-marker images and the image boxes of
/// `content: url()`. They come from the built CSS, not from a load the runtime saw, so they
/// are read from the served output with the containment, digest and magic checks of
/// published CSS images. Elements' own `img` loads are left to [`ExecutedImages::visit`].
fn materialize_css_images(
    node: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    if node.get("kind").and_then(Value::as_str) == Some("element") {
        materialize_marker_images(node, materializer, outcome);
        materialize_generated_boxes(node, materializer, outcome);
    }
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            materialize_css_images(child, materializer, outcome);
        }
    }
}

fn materialize_node(
    node: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    materialize_node_in(node, materializer, outcome, false);
}

/// `generated` marks the image boxes of a `content: url()` list, whose URL is CSS and is
/// served output first, like any other CSS image.
fn materialize_node_in(
    node: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
    generated: bool,
) {
    if node.get("kind").and_then(Value::as_str) == Some("element") {
        materialize_marker_images(node, materializer, outcome);
        let is_img = node.get("tag").and_then(Value::as_str) == Some("img");
        let is_input = node.get("tag").and_then(Value::as_str) == Some("input");
        // A video that does not play shows its poster.
        let is_poster = node.get("tag").and_then(Value::as_str) == Some("video")
            && node.pointer("/props/poster").is_some();
        let address = if is_poster { "poster" } else { "src" };
        // A page of a static site names its images from its own folder.
        let page = node
            .pointer("/location/file")
            .and_then(Value::as_str)
            .filter(|file| {
                Path::new(file)
                    .extension()
                    .is_some_and(|extension| extension == "html" || extension == "htm")
            })
            .map(|file| {
                file.rsplit_once('/')
                    .map_or("", |(folder, _)| folder)
                    .to_owned()
            });
        if let Some(props) = node.get_mut("props").and_then(Value::as_object_mut) {
            let archived = props
                .get("assetSrc")
                .and_then(literal_string)
                .map(str::to_owned);
            if let Some(asset) = archived {
                if let Some(dimensions) = materializer.copy_archived(&asset) {
                    if let Some(size) = dimensions {
                        set_natural_size(props, size);
                    }
                    outcome.linked += 1;
                } else {
                    props.remove("assetSrc");
                }
            } else if (is_img || is_input || is_poster)
                && let Some((asset, dimensions)) = props
                    .get(crate::browserless_expand::EXECUTED_IMAGE_PATH_PROP)
                    .and_then(literal_string)
                    .map(str::to_owned)
                    .and_then(|path| materializer.materialize_served(&path))
                    .or_else(|| {
                        if props.contains_key(crate::browserless_expand::EXECUTED_ASSET_PREFIX_PROP)
                        {
                            return None;
                        }
                        let src = props.get(address).and_then(literal_string)?.to_owned();
                        if generated
                            && let Some(found) = materializer
                                .materialize_served(&format!("/{}", src.trim_start_matches('/')))
                        {
                            return Some(found);
                        }
                        page.as_ref()
                            .filter(|folder| !folder.is_empty() && !src.starts_with('/'))
                            .and_then(|folder| materializer.materialize(&format!("{folder}/{src}")))
                            .or_else(|| materializer.materialize(&src))
                    })
            {
                if let Some(size) = dimensions {
                    set_natural_size(props, size);
                } else if let Some(bytes) = materializer.svg_bytes.get(&asset) {
                    natural_size::set_svg_size(props, bytes);
                }
                props.insert("assetSrc".into(), literal_expr(Value::String(asset)));
                outcome.linked += 1;
            } else if (is_img || is_image_input(props, is_input))
                && page.is_some()
                && !["src", "srcSet", "srcset"]
                    .iter()
                    .any(|name| props.contains_key(*name))
            {
                props.insert(BROKEN_IMAGE_PROP.into(), literal_expr(Value::Bool(true)));
            } else if (is_img || is_input || is_poster)
                && let Some(url) = props
                    .get(address)
                    .and_then(literal_string)
                    .map(str::to_owned)
            {
                natural_size::set_data_url_size(props, &url);
                if !is_poster && page.is_some() && materializer.is_missing(&url) {
                    props.insert(BROKEN_IMAGE_PROP.into(), literal_expr(Value::Bool(true)));
                }
            }
        }
        materialize_generated_boxes(node, materializer, outcome);
        if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
            for child in children {
                materialize_node_in(child, materializer, outcome, generated);
            }
        }
    } else if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            materialize_node_in(child, materializer, outcome, generated);
        }
    }
}

fn parent_directory(path: &Path) -> Option<PathBuf> {
    path.parent().map(|parent| {
        if parent.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            parent.to_path_buf()
        }
    })
}

fn project_root_near_model(model_path: &Path) -> Option<PathBuf> {
    let snapshot = model_path.parent()?.join("snapshot.json");
    let value: Value = serde_json::from_slice(&fs::read(snapshot).ok()?).ok()?;
    let root = value.get("projectRoot")?.as_str()?;
    (!root.is_empty()).then(|| PathBuf::from(root))
}

/// Stamp intrinsic image dimensions without copying any asset bytes. Browserless
/// execution measures a document whose images have finished loading, so the
/// deterministic layout feedback needs the same intrinsic evidence before it can
/// answer those measurements. Resolution, containment, digest, size, and magic
/// validation are identical to materialization; only the file copies are skipped.
pub fn annotate_intrinsic_dimensions(model: &mut SourceModel, model_path: &Path) {
    let Some(archive) = parent_directory(model_path) else {
        return;
    };
    let project = project_root_near_model(model_path);
    let served_root = model
        .executed_document
        .as_ref()
        .and_then(|doc| served_root_path(&doc.served_root));
    let mut materializer = Materializer {
        project,
        served_root,
        archive,
        project_destinations: Vec::new(),
        archive_destinations: Vec::new(),
        by_digest: BTreeSet::new(),
        validated_archive_assets: BTreeMap::new(),
        total: 0,
        written: BTreeSet::new(),
        written_names: BTreeSet::new(),
        svg_bytes: BTreeMap::new(),
    };
    let mut outcome = MaterializeOutcome::default();
    for component in &mut model.components {
        annotate_node(&mut component.root, &mut materializer, &mut outcome);
    }
}

// Share all validation and ordering with publication. Give the JSON materializer
// only the props it can update; list-marker image evidence is annotated separately
// in the typed style model.
fn annotate_node(
    node: &mut Node,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    if let Node::Element(element) = node {
        annotate_image_styles(element, materializer);
        if let Some(boxes) = element.generated_boxes.as_deref_mut() {
            for generated in [&mut boxes.before, &mut boxes.after].into_iter().flatten() {
                annotate_node(generated, materializer, outcome);
            }
        }
        if (matches!(element.tag.as_str(), "img" | "input" | "video")
            || element.props.contains_key("assetSrc"))
            && let Ok(props) = serde_json::to_value(&element.props)
        {
            let mut image = serde_json::json!({
                "kind": "element", "tag": element.tag, "props": props,
                "location": {"file": element.location.file},
            });
            materialize_node(&mut image, materializer, outcome);
            if let Ok(updated) = serde_json::from_value(image["props"].take()) {
                element.props = updated;
            }
        }
    }
    // Like materialize_node, follow direct children only, never unresolved arms.
    if !matches!(node, Node::Branch(_)) {
        for child in node.children_mut() {
            annotate_node(child, materializer, outcome);
        }
    }
}

fn materialize_expanded_model_with_destinations(
    document: &mut Document,
    model_path: &Path,
    project_destinations: Vec<PathBuf>,
    archive_destinations: Vec<PathBuf>,
) -> MaterializeOutcome {
    let mut outcome = MaterializeOutcome::default();
    let Some(archive) = parent_directory(model_path) else {
        return outcome;
    };
    let project = project_root_near_model(model_path);
    let served_root = served_root_of(&document.metadata);
    let mut materializer = Materializer {
        project,
        served_root,
        archive,
        project_destinations,
        archive_destinations,
        by_digest: BTreeSet::new(),
        validated_archive_assets: BTreeMap::new(),
        total: 0,
        written: BTreeSet::new(),
        written_names: BTreeSet::new(),
        svg_bytes: BTreeMap::new(),
    };
    document.visit_assets(|node| materialize_node(node, &mut materializer, &mut outcome));
    outcome.copied = materializer.written_names.len();
    outcome.bytes = materializer.total;
    outcome
}

/// Materialize expansion-proven project-file image bytes and copy image bytes already
/// materialized in the run archive beside the expanded model. The pure expander stays
/// I/O-free; this composition-root shell performs containment, digest, size and magic
/// validation and writes only content-addressed names.
pub fn materialize_output(
    document: &mut Document,
    model_path: &Path,
    out_path: Option<&Path>,
) -> MaterializeOutcome {
    let Some(archive) = parent_directory(model_path) else {
        return MaterializeOutcome::default();
    };
    let output = out_path.and_then(parent_directory);
    let mut project_destinations = vec![archive.clone()];
    if let Some(parent) = output.as_ref()
        && parent != &archive
    {
        project_destinations.push(parent.clone());
    }
    let archive_destinations = output
        .filter(|parent| parent != &archive)
        .into_iter()
        .collect();
    materialize_expanded_model_with_destinations(
        document,
        model_path,
        project_destinations,
        archive_destinations,
    )
}

/// Materialize every image reference into one caller-owned destination. Live viewer
/// execution uses this ephemeral cache so the immutable run archive is never amended.
pub fn materialize_expanded_model_into(
    model: &mut Value,
    model_path: &Path,
    destination: &Path,
) -> MaterializeOutcome {
    let destination = destination.to_path_buf();
    let mut document = Document::cached(model.take());
    let result = materialize_expanded_model_with_destinations(
        &mut document,
        model_path,
        vec![destination.clone()],
        vec![destination],
    );
    *model = document.metadata;
    result
}

#[cfg(test)]
fn materialize_expanded_model(
    model: &mut Value,
    model_path: &Path,
    out_path: Option<&Path>,
) -> MaterializeOutcome {
    let mut output = Document::cached(model.take());
    let result = materialize_output(&mut output, model_path, out_path);
    *model = output.metadata;
    result
}

#[cfg(test)]
mod tests {
    #[test]
    fn executed_image_requires_matching_served_bytes_and_dependency() {
        let site = tempfile::tempdir().expect("site");
        let output = tempfile::tempdir().expect("output");
        let mut images = super::ExecutedImages::new(&output.path().join("expanded.json"));
        let file = site.path().join("product.svg");
        let bytes = b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1 1'/>";
        std::fs::write(&file, bytes).expect("image");
        let digest = format!("{:x}", sha2::Sha256::digest(bytes));
        let files = std::collections::BTreeMap::from([(
            file.canonicalize()
                .expect("canonical")
                .to_string_lossy()
                .into_owned(),
            digest.clone(),
        )]);
        let copy = |images: &mut super::ExecutedImages, url: &str| {
            images.copy_loaded(site.path(), url, &files)
        };
        assert!(
            images
                .copy_loaded(site.path(), "/product.svg", &Default::default())
                .is_none()
        );
        for path in [
            "//product.svg",
            "https://example.org/product.svg",
            "/../product.svg",
            "/product.svg?x",
        ] {
            assert!(copy(&mut images, path).is_none());
        }
        let name = copy(&mut images, "/product.svg").expect("copied");
        assert_eq!(name, format!("asset-{digest}.svg"));
        assert_eq!(
            std::fs::read(output.path().join(name)).expect("sibling"),
            bytes
        );
        std::fs::write(&file, b"<svg/>").expect("changed");
        assert!(copy(&mut images, "/product.svg").is_none());
    }

    #[test]
    fn executed_css_images_are_read_from_the_served_output() {
        // `.icon::before { content: url(dot.png) }` and `list-style-image: url(dot.png)` on
        // an executed page: the runtime loads no CSS image, so the bytes come from the
        // served output.
        let site = tempfile::tempdir().expect("site");
        let output = tempfile::tempdir().expect("output");
        let mut images = super::ExecutedImages::new(&output.path().join("expanded.json"));
        let bytes = b"<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10'/>";
        std::fs::write(site.path().join("dot.svg"), bytes).expect("image");
        let digest = format!("{:x}", sha2::Sha256::digest(bytes));
        let location = serde_json::json!({"file":"a.css","line":1,"column":1,"start":0,"end":0});
        let image = serde_json::json!({"kind":"image","paint":{"kind":"image",
            "reference":{"kind":"project","path":"dot.svg"}}});
        let mut node: super::Node = serde_json::from_value(serde_json::json!({
            "kind":"element","id":"li","tag":"li","location":location,
            "marker":{"position":{"kind":"outside"},
                "content":{"kind":"image","image":image},
                "font":{"kind":"unresolved","reason":"test"},"location":location},
            "generatedBoxes":{"before":{"kind":"element","id":"li::before","tag":"dui:before",
                "location":location,"children":[{"kind":"element","id":"li::before/image-0",
                "tag":"img","location":location,
                "props":{"src":{"kind":"literal","value":"dot.svg"}}}]}},
        }))
        .expect("node");
        images.css_images(&mut node, site.path());
        let value = serde_json::to_value(&node).expect("value");
        let asset = format!("asset-{digest}.svg");
        assert_eq!(
            value.pointer("/marker/content/image/paint/reference/asset"),
            Some(&serde_json::json!(asset))
        );
        assert_eq!(
            value.pointer("/generatedBoxes/before/children/0/props/assetSrc/value"),
            Some(&serde_json::json!(asset))
        );
        assert!(output.path().join(&asset).is_file());
    }

    #[test]
    fn gif_and_webp_headers_give_natural_dimensions() {
        let sides = |extension, bytes: &[u8]| {
            intrinsic_dimensions(extension, bytes).map(|size| (size.width, size.height))
        };
        assert_eq!(
            sides("gif", b"GIF89a\x03\x00\x02\x00\x00\x00\x00;"),
            Some((3, 2))
        );
        let mut extended = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\x30\0\0\0".to_vec();
        extended.extend_from_slice(&[0x3f, 0x01, 0x00, 0x3f, 0x01, 0x00]);
        assert_eq!(sides("webp", &extended), Some((320, 320)));
        let mut lossless = b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2f".to_vec();
        // width 17 and height 9, each stored minus one in 14 bits.
        let bits: u32 = 16 | (8 << 14);
        lossless.extend_from_slice(&bits.to_le_bytes());
        lossless.resize(30, 0);
        assert_eq!(sides("webp", &lossless), Some((17, 9)));
        let mut lossy = b"RIFF\0\0\0\0WEBPVP8 \0\0\0\0\0\0\0\x9d\x01\x2a".to_vec();
        lossy.extend_from_slice(&40u16.to_le_bytes());
        lossy.extend_from_slice(&30u16.to_le_bytes());
        assert_eq!(sides("webp", &lossy), Some((40, 30)));
        assert_eq!(sides("webp", b"RIFF\0\0\0\0WEBPVP8X"), None);
    }

    #[test]
    fn a_quarter_turn_in_the_exif_data_swaps_the_natural_sides() {
        // A 40×20 image. Chrome 151 gives naturalWidth 20 and naturalHeight 40 for the
        // orientations 5 to 8 of JPEG and PNG, and ignores the Exif data of WebP.
        let exif = |orientation: u8, little: bool| -> Vec<u8> {
            let mut out = Vec::new();
            if little {
                out.extend_from_slice(b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0");
                out.extend_from_slice(&[orientation, 0, 0, 0]);
            } else {
                out.extend_from_slice(b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01");
                out.extend_from_slice(&[0, orientation, 0, 0]);
            }
            out.extend_from_slice(&[0; 4]);
            out
        };
        let png = |exif: &[u8]| {
            let mut out =
                b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x28\0\0\0\x14\x08\x02\0\0\0".to_vec();
            out.extend_from_slice(&[0; 4]);
            out.extend_from_slice(&(exif.len() as u32).to_be_bytes());
            out.extend_from_slice(b"eXIf");
            out.extend_from_slice(exif);
            out.extend_from_slice(b"\0\0\0\0\0\0\0\0IDAT\0\0\0\0");
            out
        };
        let jpeg = |exif: &[u8]| {
            let mut out = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xe1];
            out.extend_from_slice(&(exif.len() as u16 + 8).to_be_bytes());
            out.extend_from_slice(b"Exif\0\0");
            out.extend_from_slice(exif);
            out.extend_from_slice(&[0xff, 0xc0, 0, 11, 8, 0, 20, 0, 40, 1, 1, 0x11, 0]);
            out
        };
        for orientation in 1..=8 {
            let (width, height) = if orientation >= 5 { (20, 40) } else { (40, 20) };
            for little in [true, false] {
                let exif = exif(orientation, little);
                for (extension, bytes) in [("png", png(&exif)), ("jpg", jpeg(&exif))] {
                    assert_eq!(
                        intrinsic_dimensions(extension, &bytes),
                        Some(NaturalSize {
                            width,
                            height,
                            orientation: u16::from(orientation),
                        }),
                        "{extension} {orientation}"
                    );
                }
            }
        }
        // Broken data is no orientation.
        for exif in [
            &b""[..],
            b"II*\0",
            b"II*\0\xff\xff\xff\xff",
            b"XX*\0\x08\0\0\0",
        ] {
            let size = intrinsic_dimensions("png", &png(exif)).expect("size");
            assert_eq!((size.width, size.orientation), (40, 1));
        }
    }

    #[test]
    fn svg_intrinsic_evidence_follows_css_images_sizing_rules() {
        let svg =
            |attrs: &str| format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {attrs}></svg>"#);
        let both = svg_intrinsic_evidence(svg(r#"width="4" height="8""#).as_bytes());
        assert_eq!(both.width, Some(4.0));
        assert_eq!(both.height, Some(8.0));
        assert_eq!(both.ratio, Some(0.5));
        // Absolute CSS units convert at 96px per inch (CSS Values 4 §5.2).
        let units = svg_intrinsic_evidence(svg(r#"width="1in" height="72pt""#).as_bytes());
        assert_eq!(units.width, Some(96.0));
        assert_eq!(units.height, Some(96.0));
        // A viewBox alone gives the intrinsic ratio but no concrete axis.
        let ratio_only = svg_intrinsic_evidence(svg(r#"viewBox="0 0 10 20""#).as_bytes());
        assert_eq!(ratio_only.width, None);
        assert_eq!(ratio_only.ratio, Some(0.5));
        // One axis plus the ratio determines the concrete size exactly.
        let partial = svg_intrinsic_evidence(svg(r#"width="5" viewBox="0 0 1 2""#).as_bytes());
        assert_eq!(partial.width, Some(5.0));
        assert_eq!(partial.height, None);
        assert_eq!(partial.ratio, Some(0.5));
        // Percentages are not intrinsic lengths, and a missing ratio keeps them
        // indistinguishable from absent attributes: no evidence.
        for attrs in [
            r#"width="100%" height="20""#,
            r#"width="4""#,
            r#"height="4""#,
            r#"width="100%" viewBox="0 0 x 2""#,
        ] {
            assert_eq!(
                svg_intrinsic_evidence(svg(attrs).as_bytes()),
                CssImageEvidence::default(),
                "{attrs}"
            );
        }
        assert_eq!(
            svg_intrinsic_evidence(b"<html></html>"),
            CssImageEvidence::default()
        );
    }

    use super::*;
    use serde_json::json;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
        bytes.extend_from_slice(&0u32.to_be_bytes());
        bytes
    }

    fn model(src: &str) -> Value {
        json!({"components":[{"root":{"kind":"element","tag":"img","props":{"src":{"kind":"literal","value":src}},"children":[]}}]})
    }

    #[test]
    fn feedback_matches_published_image_props_without_writing_assets() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().join("public");
        fs::create_dir(&project).expect("project");
        fs::write(project.join("image.png"), png(31, 17)).expect("image");
        let served = url::Url::from_directory_path(&project).expect("served root");
        let location = json!({"file":"src/app.ts","line":1,"column":1,"start":0,"end":1});
        let mut wire = json!({
            "schemaVersion":1, "extractor":{"name":"test","version":"0"},
            "files":[], "screens":[], "motion":[], "itemSchemas":[], "tokens":[],
            "edges":[], "diagnostics":[], "mockValues":[],
            "executedDocument":{"url":"https://example.test/","servedRoot":served.as_str()},
            "components":[{"id":"x","name":"X","location":location,
                "root":{"kind":"fragment","id":"root","location":location,"children":[
                    {"kind":"element","id":"image","tag":"img","location":location,"props":{
                        (crate::browserless_expand::EXECUTED_IMAGE_PATH_PROP):{"kind":"literal","value":"/image.png"},
                        "alt":{"kind":"literal","value":"sample"}}},
                    {"kind":"element","id":"broken","tag":"div","location":location,"props":{
                        "assetSrc":{"kind":"literal","value":"missing.png"}}}
                ]}}]
        });
        let mut typed: SourceModel = serde_json::from_value(wire.clone()).expect("typed model");
        let path = dir.path().join("source-model.json");
        let mut document = Document::new(typed.clone()).expect("document");
        annotate_intrinsic_dimensions(&mut typed, &path);
        assert_eq!(fs::read_dir(dir.path()).expect("archive").count(), 1);
        let measured = serde_json::to_value(&typed).expect("feedback");
        let children = &measured["components"][0]["root"]["children"];
        assert_eq!(children[0]["props"]["intrinsicWidth"]["value"], 31);
        assert_eq!(children[0]["props"]["intrinsicHeight"]["value"], 17);
        assert!(children[1]["props"].get("assetSrc").is_none());
        let out = dir.path().join("out.json");
        let streamed = materialize_output(&mut document, &path, Some(&out));
        let stream_json = serde_json::to_value(&document).expect("materialized");
        // Both first writes must start with an empty archive.
        let reference = tempfile::tempdir().expect("reference");
        let published = materialize_expanded_model(
            &mut wire,
            &reference.path().join("source-model.json"),
            Some(&reference.path().join("out.json")),
        );
        assert_eq!(stream_json["components"], wire["components"]);
        assert_eq!(streamed.copied, 1);
        let repeated = materialize_expanded_model(&mut wire, &path, Some(&out));
        assert_eq!(repeated.copied, 0);
        assert_eq!(
            (streamed.linked, streamed.copied, streamed.bytes),
            (published.linked, published.copied, published.bytes)
        );
        assert_eq!(
            typed,
            serde_json::from_value::<SourceModel>(wire).expect("published")
        );
    }

    #[test]
    fn published_output_carries_marker_and_generated_content_images() {
        // `ul { list-style-image: url(dot.png) }` and `.icon::before { content: url(...) }`
        // must reach `dui expand` output with copied bytes and natural sizes, or layout
        // drops the marker and the image box.
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().join("project");
        fs::create_dir_all(project.join("images")).expect("project");
        fs::write(project.join("images/dot.png"), png(20, 10)).expect("png");
        fs::write(
            dir.path().join("snapshot.json"),
            json!({"projectRoot":project}).to_string(),
        )
        .expect("snapshot");
        let location = json!({"file":"src/app.ts","line":1,"column":1,"start":0,"end":1});
        let image = json!({"kind":"image","paint":{"kind":"image","reference":{"kind":"project","path":"images/dot.png"}}});
        let marker = json!({"position":{"kind":"outside"},
            "content":{"kind":"image","image":image},
            "font":{"kind":"unresolved","reason":"test"},
            "location":location});
        let generated_image = json!({"kind":"element","id":"icon::before/image-0","tag":"img",
            "location":location,
            "props":{"src":{"kind":"literal","value":"images/dot.png"}}});
        let before = json!({"kind":"element","id":"icon::before",
            "tag":"dui:before","location":location,"children":[generated_image]});
        let wire = json!({
            "schemaVersion":1, "extractor":{"name":"test","version":"0"},
            "files":[], "screens":[], "motion":[], "itemSchemas":[], "tokens":[],
            "edges":[], "diagnostics":[], "mockValues":[],
            "components":[{"id":"x","name":"X","location":location,
                "root":{"kind":"fragment","id":"root","location":location,"children":[
                    {"kind":"element","id":"item","tag":"li","location":location,
                        "marker":marker},
                    {"kind":"element","id":"icon","tag":"i","location":location,
                        "generatedBoxes":{"before":before}}
                ]}}]
        });
        let typed: SourceModel = serde_json::from_value(wire).expect("typed model");
        let path = dir.path().join("source-model.json");
        let mut document = Document::new(typed).expect("document");
        let outcome = materialize_output(&mut document, &path, None);
        assert_eq!(outcome.linked, 2);
        let published = serde_json::to_value(&document).expect("published");
        let children = &published["components"][0]["root"]["children"];
        let marker = &children[0]["marker"]["content"]["image"];
        assert_eq!(marker["intrinsicWidth"], 20.0, "{marker}");
        assert_eq!(marker["intrinsicHeight"], 10.0, "{marker}");
        let reference = &marker["paint"]["reference"];
        assert_eq!(reference["kind"], "asset", "{reference}");
        let asset = reference["asset"].as_str().expect("asset name");
        assert!(dir.path().join(asset).is_file());
        let props = &children[1]["generatedBoxes"]["before"]["children"][0]["props"];
        assert_eq!(props["assetSrc"]["value"], asset, "{props}");
        assert_eq!(props["intrinsicWidth"]["value"], 20, "{props}");
        // The published model is still a valid model.
        serde_json::from_value::<SourceModel>(published).expect("valid published model");
    }

    #[test]
    fn materializes_a_contained_png_and_links_content_addressed_bytes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().join("project");
        fs::create_dir_all(project.join("images")).expect("project");
        fs::write(project.join("images/a.png"), png(17, 11)).expect("png");
        fs::write(
            dir.path().join("snapshot.json"),
            json!({"projectRoot":project}).to_string(),
        )
        .expect("snapshot");
        let model_path = dir.path().join("source-model.json");
        let out = dir.path().join("expanded.json");
        let mut value = model("./images/a.png");
        let outcome = materialize_expanded_model(&mut value, &model_path, Some(&out));
        assert_eq!(outcome.linked, 1);
        let props = &value["components"][0]["root"]["props"];
        let asset = props["assetSrc"]["value"].as_str().expect("asset");
        assert!(asset.starts_with("asset-"), "{asset}");
        assert!(dir.path().join(asset).is_file());
        assert_eq!(props["intrinsicWidth"]["value"], 17);
        assert_eq!(props["intrinsicHeight"]["value"], 11);
    }

    #[test]
    fn list_marker_images_gain_intrinsic_evidence_without_copying_bytes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().join("project");
        fs::create_dir_all(project.join("images")).expect("project");
        fs::write(project.join("images/dot.png"), png(6, 6)).expect("png");
        fs::write(
            project.join("images/icon.svg"),
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="8"></svg>"#,
        )
        .expect("svg");
        fs::write(
            dir.path().join("snapshot.json"),
            json!({"projectRoot":project}).to_string(),
        )
        .expect("snapshot");
        let model_path = dir.path().join("source-model.json");
        let location = json!({"file":"src/app.ts","line":1,"column":1,"start":0,"end":1});
        let image_style = |path: &str| {
            json!({
                "property":"listStyleImage",
                "value":{"kind":"image","paint":{"kind":"image","reference":{"kind":"project","path":path}}},
                "from":{"syntax":"stylesheet","text":format!("list-style-image: url({path})"),"location":location}
            })
        };
        let wire = json!({
            "schemaVersion":1, "extractor":{"name":"test","version":"0"},
            "files":[], "screens":[], "motion":[], "itemSchemas":[], "tokens":[],
            "edges":[], "diagnostics":[], "mockValues":[],
            "components":[{"id":"x","name":"X","location":location,
                "root":{"kind":"fragment","id":"root","location":location,"children":[
                    {"kind":"element","id":"png-item","tag":"li","location":location,
                        "style":[image_style("images/dot.png")]},
                    {"kind":"element","id":"svg-item","tag":"li","location":location,
                        "style":[image_style("images/icon.svg")]},
                    {"kind":"element","id":"missing-item","tag":"li","location":location,
                        "style":[image_style("images/missing.png")]}
                ]}}]
        });
        let mut typed: SourceModel = serde_json::from_value(wire).expect("typed model");
        annotate_intrinsic_dimensions(&mut typed, &model_path);
        assert_eq!(
            fs::read_dir(dir.path())
                .expect("archive")
                .filter_map(Result::ok)
                .filter(|entry| entry.file_name().to_string_lossy().starts_with("asset-"))
                .count(),
            0,
            "feedback must not copy asset bytes"
        );
        let measured = serde_json::to_value(&typed).expect("feedback");
        let children = &measured["components"][0]["root"]["children"];
        let png_value = &children[0]["style"][0]["value"];
        assert_eq!(png_value["intrinsicWidth"], 6.0, "{png_value}");
        assert_eq!(png_value["intrinsicHeight"], 6.0, "{png_value}");
        assert_eq!(png_value["intrinsicRatio"], 1.0, "{png_value}");
        let svg_value = &children[1]["style"][0]["value"];
        assert_eq!(svg_value["intrinsicWidth"], 4.0, "{svg_value}");
        assert_eq!(svg_value["intrinsicHeight"], 8.0, "{svg_value}");
        let missing_value = &children[2]["style"][0]["value"];
        assert!(
            missing_value.get("intrinsicWidth").is_none(),
            "missing bytes are not negative evidence: {missing_value}"
        );
    }

    #[test]
    fn marker_images_and_generated_content_images_gain_intrinsic_evidence() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().join("project");
        fs::create_dir_all(project.join("images")).expect("project");
        fs::write(project.join("images/dot.png"), png(20, 10)).expect("png");
        fs::write(
            dir.path().join("snapshot.json"),
            json!({"projectRoot":project}).to_string(),
        )
        .expect("snapshot");
        let model_path = dir.path().join("source-model.json");
        let location = json!({"file":"src/app.ts","line":1,"column":1,"start":0,"end":1});
        let image = json!({"kind":"image","paint":{"kind":"image","reference":{"kind":"project","path":"images/dot.png"}}});
        let wire = json!({
            "schemaVersion":1, "extractor":{"name":"test","version":"0"},
            "files":[], "screens":[], "motion":[], "itemSchemas":[], "tokens":[],
            "edges":[], "diagnostics":[], "mockValues":[],
            "components":[{"id":"x","name":"X","location":location,
                "root":{"kind":"element","id":"item","tag":"li","location":location,
                    "marker":{"position":{"kind":"outside"},
                        "content":{"kind":"image","image":image},
                        "font":{"kind":"unresolved","reason":"test"},
                        "location":location},
                    "generatedBoxes":{"before":{"kind":"element","id":"item::before",
                        "tag":"dui:before","location":location,"children":[
                            {"kind":"element","id":"item::before/image-0","tag":"img",
                                "location":location,
                                "props":{"src":{"kind":"literal","value":"images/dot.png"}}}
                        ]}}
                }}]
        });
        let mut typed: SourceModel = serde_json::from_value(wire).expect("typed model");
        annotate_intrinsic_dimensions(&mut typed, &model_path);
        let measured = serde_json::to_value(&typed).expect("feedback");
        let root = &measured["components"][0]["root"];
        let marker = &root["marker"]["content"]["image"];
        assert_eq!(marker["intrinsicWidth"], 20.0, "{marker}");
        assert_eq!(marker["intrinsicHeight"], 10.0, "{marker}");
        let props = &root["generatedBoxes"]["before"]["children"][0]["props"];
        assert_eq!(props["intrinsicWidth"]["value"], 20, "{props}");
        assert_eq!(props["intrinsicHeight"]["value"], 10, "{props}");
    }

    #[test]
    fn execution_materialization_writes_only_the_caller_owned_cache() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().join("project");
        let archive = dir.path().join("archive");
        let cache = dir.path().join("execution-cache");
        fs::create_dir_all(&project).expect("project");
        fs::create_dir_all(&archive).expect("archive");
        fs::create_dir_all(&cache).expect("cache");
        fs::write(project.join("pixel.png"), png(13, 7)).expect("png");
        fs::write(
            archive.join("snapshot.json"),
            json!({"projectRoot":project}).to_string(),
        )
        .expect("snapshot");
        let model_path = archive.join("source-model.json");
        let mut value = model("pixel.png");
        let outcome = materialize_expanded_model_into(&mut value, &model_path, &cache);
        assert_eq!(outcome.linked, 1);
        let props = &value["components"][0]["root"]["props"];
        let asset = props["assetSrc"]["value"].as_str().expect("asset");
        assert!(cache.join(asset).is_file());
        assert!(!archive.join(asset).exists());
        assert_eq!(props["intrinsicWidth"]["value"], 13);
        assert_eq!(props["intrinsicHeight"]["value"], 7);
    }

    #[test]
    fn refuses_traversal_remote_and_wrong_magic_sources() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().join("project");
        fs::create_dir_all(&project).expect("project");
        fs::write(project.join("fake.png"), b"not an image").expect("fake");
        fs::write(
            dir.path().join("snapshot.json"),
            json!({"projectRoot":project}).to_string(),
        )
        .expect("snapshot");
        let model_path = dir.path().join("source-model.json");
        for src in [
            "../outside.png",
            "https://example.invalid/a.png",
            "fake.png",
        ] {
            let mut value = model(src);
            let outcome = materialize_expanded_model(&mut value, &model_path, None);
            assert_eq!(outcome.linked, 0, "{src}");
            assert!(
                value["components"][0]["root"]["props"]
                    .get("assetSrc")
                    .is_none()
            );
        }
    }
    #[test]
    fn accepts_the_individual_byte_bound_and_rejects_one_byte_beyond_it() {
        for (byte_len, expected) in [
            (MAX_IMAGE_BYTES as usize, 1),
            (MAX_IMAGE_BYTES as usize + 1, 0),
        ] {
            let dir = tempfile::tempdir().expect("tempdir");
            let project = dir.path().join("project");
            fs::create_dir_all(&project).expect("project");
            let mut bytes = png(31, 29);
            bytes.resize(byte_len, 0);
            fs::write(project.join("bounded.png"), bytes).expect("png");
            fs::write(
                dir.path().join("snapshot.json"),
                json!({"projectRoot":project}).to_string(),
            )
            .expect("snapshot");
            let model_path = dir.path().join("source-model.json");
            let mut value = model("bounded.png");
            let outcome = materialize_expanded_model(&mut value, &model_path, None);
            assert_eq!(outcome.linked, expected, "{byte_len}");
            assert_eq!(
                value["components"][0]["root"]["props"]
                    .get("assetSrc")
                    .is_some(),
                expected == 1,
                "{byte_len}"
            );
        }
    }

    #[test]
    fn enforces_the_total_unique_image_byte_bound() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = dir.path().join("project");
        fs::create_dir_all(&project).expect("project");
        let image_len = 7 * 1024 * 1024;
        let mut srcs = Vec::new();
        for index in 0..5u32 {
            let name = format!("image-{index}.png");
            let mut bytes = png(40 + index, 41 + index);
            bytes.resize(image_len, index as u8);
            fs::write(project.join(&name), bytes).expect("png");
            srcs.push(name);
        }
        fs::write(
            dir.path().join("snapshot.json"),
            json!({"projectRoot":project}).to_string(),
        )
        .expect("snapshot");
        let model_path = dir.path().join("source-model.json");
        let children = srcs
            .iter()
            .map(|src| {
                json!({"kind":"element","tag":"img","props":{"src":{"kind":"literal","value":src}},"children":[]})
            })
            .collect::<Vec<_>>();
        let mut value = json!({"components":[{"root":{"kind":"element","tag":"div","props":{},"children":children}}]});
        let outcome = materialize_expanded_model(&mut value, &model_path, None);
        assert_eq!(outcome.linked, 4);
        assert_eq!(outcome.bytes, 4 * image_len as u64);
        assert!(outcome.bytes <= MAX_TOTAL_BYTES);
        let children = value["components"][0]["root"]["children"]
            .as_array()
            .expect("children");
        for child in &children[..4] {
            assert!(child["props"].get("assetSrc").is_some(), "{child}");
        }
        assert!(
            children[4]["props"].get("assetSrc").is_none(),
            "the image that crosses the 32 MiB total bound must stay unmaterialized"
        );
    }

    #[test]
    fn rejects_an_archived_asset_beyond_the_individual_byte_bound() {
        let dir = tempfile::tempdir().expect("tempdir");
        let archive = dir.path().join("archive");
        let output = dir.path().join("out");
        fs::create_dir_all(&archive).expect("archive");
        fs::create_dir_all(&output).expect("output");
        let mut bytes = png(23, 19);
        bytes.resize(MAX_IMAGE_BYTES as usize + 1, 0);
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let asset = format!("asset-{digest}.png");
        fs::write(archive.join(&asset), &bytes).expect("archive asset");
        let model_path = archive.join("source-model.json");
        let out = output.join("expanded.json");
        let mut value = json!({"components":[{"root":{"kind":"element","tag":"img","props":{"assetSrc":{"kind":"literal","value":asset}},"children":[]}}]});
        let outcome = materialize_expanded_model(&mut value, &model_path, Some(&out));
        assert_eq!(outcome.linked, 0);
        assert_eq!(outcome.copied, 0);
        assert!(!output.join(&asset).exists());
        assert!(
            value["components"][0]["root"]["props"]
                .get("assetSrc")
                .is_none()
        );
    }

    #[test]
    fn copies_a_valid_archived_asset_beside_the_expanded_model() {
        let dir = tempfile::tempdir().expect("tempdir");
        let archive = dir.path().join("archive");
        let output = dir.path().join("out");
        fs::create_dir_all(&archive).expect("archive");
        fs::create_dir_all(&output).expect("output");
        let bytes = png(23, 19);
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let asset = format!("asset-{digest}.png");
        fs::write(archive.join(&asset), &bytes).expect("archive asset");
        let model_path = archive.join("source-model.json");
        let out = output.join("expanded.json");
        let mut value = json!({"components":[{"root":{"kind":"element","tag":"img","props":{"assetSrc":{"kind":"literal","value":asset}},"children":[]}}]});
        let outcome = materialize_expanded_model(&mut value, &model_path, Some(&out));
        assert_eq!(outcome.linked, 1);
        assert_eq!(outcome.copied, 1);
        assert_eq!(fs::read(output.join(&asset)).expect("copied asset"), bytes);
        let props = &value["components"][0]["root"]["props"];
        assert_eq!(props["assetSrc"]["value"], asset);
        assert_eq!(props["intrinsicWidth"]["value"], 23);
        assert_eq!(props["intrinsicHeight"]["value"], 19);
    }

    #[test]
    fn drops_an_archived_asset_whose_bytes_do_not_match_the_content_digest() {
        let dir = tempfile::tempdir().expect("tempdir");
        let archive = dir.path().join("archive");
        let output = dir.path().join("out");
        fs::create_dir_all(&archive).expect("archive");
        fs::create_dir_all(&output).expect("output");
        let asset = format!("asset-{}.png", "0".repeat(64));
        fs::write(archive.join(&asset), png(23, 19)).expect("archive asset");
        let model_path = archive.join("source-model.json");
        let out = output.join("expanded.json");
        let mut value = json!({"components":[{"root":{"kind":"element","tag":"img","props":{"assetSrc":{"kind":"literal","value":asset}},"children":[]}}]});
        let outcome = materialize_expanded_model(&mut value, &model_path, Some(&out));
        assert_eq!(outcome.linked, 0);
        assert_eq!(outcome.copied, 0);
        assert!(!output.join(&asset).exists());
        assert!(
            value["components"][0]["root"]["props"]
                .get("assetSrc")
                .is_none()
        );
    }
}
