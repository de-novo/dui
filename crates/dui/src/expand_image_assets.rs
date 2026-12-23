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

/// The folder of the page of a static site a node is written in.
fn page_folder(node: &Value) -> Option<String> {
    let file = node.pointer("/location/file").and_then(Value::as_str)?;
    Path::new(file)
        .extension()
        .filter(|extension| *extension == "html" || *extension == "htm")?;
    Some(
        file.rsplit_once('/')
            .map_or("", |(folder, _)| folder)
            .to_owned(),
    )
}

/// The file an image shows: the one execution named, else the one its address names. A page of
/// a static site names its images from its own folder.
fn find_image(
    props: &serde_json::Map<String, Value>,
    materializer: &mut Materializer,
    address: &str,
    page: Option<&str>,
    generated: bool,
) -> Option<(String, Option<NaturalSize>)> {
    if let Some(found) = props
        .get(crate::browserless_expand::EXECUTED_IMAGE_PATH_PROP)
        .and_then(literal_string)
        .and_then(|path| materializer.materialize_served(path))
    {
        return Some(found);
    }
    if props.contains_key(crate::browserless_expand::EXECUTED_ASSET_PREFIX_PROP) {
        return None;
    }
    let src = props.get(address).and_then(literal_string)?;
    if generated
        && let Some(found) =
            materializer.materialize_served(&format!("/{}", src.trim_start_matches('/')))
    {
        return Some(found);
    }
    page.filter(|folder| !folder.is_empty() && !src.starts_with('/'))
        .and_then(|folder| materializer.materialize(&format!("{folder}/{src}")))
        .or_else(|| materializer.materialize(src))
}

/// Links the image an element shows to its file, or marks it as broken.
fn materialize_own_image(
    node: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
    generated: bool,
) {
    let is_img = node.get("tag").and_then(Value::as_str) == Some("img");
    let is_input = node.get("tag").and_then(Value::as_str) == Some("input");
    // A video that does not play shows its poster.
    let is_poster = node.get("tag").and_then(Value::as_str) == Some("video")
        && node.pointer("/props/poster").is_some();
    let address = if is_poster { "poster" } else { "src" };
    let page = page_folder(node);
    let Some(props) = node.get_mut("props").and_then(Value::as_object_mut) else {
        return;
    };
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
        && let Some((asset, dimensions)) =
            find_image(props, materializer, address, page.as_deref(), generated)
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
        materialize_own_image(node, materializer, outcome, generated);
        materialize_generated_boxes(node, materializer, outcome);
    }
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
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
mod tests;
