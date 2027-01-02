mod executed;
mod files_read;
mod fill_images;
mod format;
mod natural_size;
mod paths;
mod remote;
mod style_images;
mod wrap_shape_alpha;

use crate::expanded_json::Document;
use dui_core::image_header::NaturalSize;
use dui_core::source_model as sm;
use dui_core::source_model::{Node, SourceModel};
use dui_lang_html::shown_image_type;
pub(crate) use executed::ExecutedImages;
pub(crate) use files_read::FilesRead;
use files_read::Place;
pub(crate) use fill_images::paints_with_a_picture;
use format::{CssImageEvidence, image_magic_matches, intrinsic_dimensions, svg_intrinsic_evidence};
use paths::{
    asset_name_parts, page_folder, parent_directory, project_root_near_model, served_root_of,
    served_root_path,
};
use remote::RemoteImages;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use style_images::{annotate_image_styles, materialize_generated_boxes, materialize_marker_images};

pub(crate) use dui_built_css::remote::MAX_IMAGE_BYTES;

const MAX_TOTAL_BYTES: u64 = 32 * 1024 * 1024;

/// Reject oversized inputs before hashing or decoding them. The file can grow
/// after metadata is read, so keep a bound on the stream as well.
fn read_image(path: &Path) -> Option<Vec<u8>> {
    let file = fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    if size > MAX_IMAGE_BYTES {
        return None;
    }
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(MAX_IMAGE_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_IMAGE_BYTES).then_some(bytes)
}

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
    /// The address that document had.
    page: Option<url::Url>,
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
    remote: RemoteImages,
    files: FilesRead,
}

/// The loaded candidate's CSS size already includes density and orientation.
/// Copying or reopening the same file must not replace it with encoded pixels.
fn has_responsive_size(props: &serde_json::Map<String, Value>) -> bool {
    (props.contains_key("srcset") || props.contains_key("srcSet"))
        && props.contains_key("data-dui-execution-xpath")
        && props.get("data-dui-image-status").and_then(literal_string) == Some("loaded")
        && props.get("data-dui-image-reason").and_then(literal_string) == Some("loaded")
}

/// Put the natural size of an image on its element. The orientation goes with it, because
/// `imageOrientation: none` lays out the stored size while the natural size stays turned.
fn set_natural_size(props: &mut serde_json::Map<String, Value>, size: NaturalSize) {
    if has_responsive_size(props) {
        return;
    }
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
        let bytes = read_image(&self.archive.join(asset))?;
        if format!("{:x}", Sha256::digest(&bytes)) != digest {
            return None;
        }
        let dimensions = self.validate_image(digest, extension, &bytes)?;
        self.write_asset(&self.archive_destinations.clone(), asset, &bytes)?;
        self.validated_archive_assets
            .insert(asset.to_owned(), dimensions);
        Some(dimensions)
    }

    fn in_project(&mut self, src: &str) -> Option<(PathBuf, &'static str)> {
        let place = Place::Project(self.project.clone()?, src.to_owned());
        self.files.find(place)
    }

    fn in_served_output(&mut self, url_path: &str) -> Option<(PathBuf, &'static str)> {
        let place = Place::Served(self.served_root.clone()?, url_path.to_owned());
        self.files.find(place)
    }

    fn materialize(&mut self, src: &str) -> Option<(String, Option<NaturalSize>)> {
        let (path, extension) = self.in_project(src)?;
        self.materialize_file(&path, extension)
    }

    fn materialize_served(&mut self, url_path: &str) -> Option<(String, Option<NaturalSize>)> {
        let (path, extension) = self.in_served_output(url_path)?;
        self.materialize_file(&path, extension)
    }

    fn materialize_file(
        &mut self,
        path: &Path,
        extension: &'static str,
    ) -> Option<(String, Option<NaturalSize>)> {
        self.materialize_bytes(read_image(path)?, extension)
    }

    /// The image the executor loaded from another origin, from the bytes it read then.
    fn materialize_remote(&mut self, url: &str) -> Option<(String, Option<NaturalSize>)> {
        let (bytes, extension) = self.remote.read(url)?;
        self.materialize_bytes(bytes, extension)
    }

    /// The image that a running server answered, from the bytes that were kept then.
    fn materialize_kept(&mut self, digest: &str) -> Option<(String, Option<NaturalSize>)> {
        let (bytes, extension) = remote::kept_image(digest)?;
        self.materialize_bytes(bytes, extension)
    }

    fn materialize_bytes(
        &mut self,
        bytes: Vec<u8>,
        extension: &'static str,
    ) -> Option<(String, Option<NaturalSize>)> {
        let extension = shown_image_type(extension, &bytes)?;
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
        let bytes = read_image(path)?;
        let extension = shown_image_type(extension, &bytes)?;
        let digest = format!("{:x}", Sha256::digest(&bytes));
        self.validate_css_image_bytes(&digest, extension, &bytes)
    }

    fn project_css_image(&mut self, path: &str) -> Option<Option<CssImageEvidence>> {
        let (file, extension) = self.in_project(path)?;
        Some(self.validate_css_file(&file, extension))
    }

    fn served_css_image(&mut self, path: &str) -> Option<Option<CssImageEvidence>> {
        let url_path = format!("/{}", path.trim_start_matches('/'));
        let (file, extension) = self.in_served_output(&url_path)?;
        Some(self.validate_css_file(&file, extension))
    }

    fn archived_css_image(&mut self, asset: &str) -> Option<CssImageEvidence> {
        let (digest, extension) = asset_name_parts(asset)?;
        let bytes = read_image(&self.archive.join(asset))?;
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
            .in_served_output(&url_path)
            .or_else(|| self.in_project(path))?;
        let bytes = read_image(&file)?;
        let extension = shown_image_type(extension, &bytes)?;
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

fn materialize_node(
    node: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    materialize_node_in(node, materializer, outcome, false);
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
    // What the page got from its server comes before any file that its address could name.
    if let Some(found) = props
        .get(crate::browserless_expand::EXECUTED_IMAGE_DIGEST_PROP)
        .and_then(literal_string)
        .and_then(|digest| materializer.materialize_kept(digest))
    {
        return Some(found);
    }
    if let Some(found) = props
        .get(crate::browserless_expand::EXECUTED_IMAGE_PATH_PROP)
        .and_then(literal_string)
        .and_then(|path| materializer.materialize_served(path))
    {
        return Some(found);
    }
    if let Some(found) = props
        .get(crate::browserless_expand::EXECUTED_IMAGE_URL_PROP)
        .and_then(literal_string)
        .and_then(|url| materializer.materialize_remote(url))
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
        fill_images::materialize_fill_images(node, materializer, outcome);
        wrap_shape_alpha::materialize_wrap_shapes(node, materializer, outcome);
        materialize_own_image(node, materializer, outcome, generated);
        materialize_generated_boxes(node, materializer, outcome);
        if let Some(document) = node.get_mut("embeddedDocument") {
            materialize_document(document, materializer, outcome);
        }
    }
    if let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            materialize_node_in(child, materializer, outcome, generated);
        }
    }
}

/// The images of the document inside a frame, which was served and loaded on its own.
fn materialize_document(
    document: &mut Value,
    materializer: &mut Materializer,
    outcome: &mut MaterializeOutcome,
) {
    let served_root = std::mem::replace(&mut materializer.served_root, served_root_of(document));
    let own = RemoteImages::of_metadata(document);
    let remote = std::mem::replace(&mut materializer.remote, own);
    let page = std::mem::replace(&mut materializer.page, fill_images::page_of(document));
    let components = document.get_mut("components").and_then(Value::as_array_mut);
    for component in components.into_iter().flatten() {
        if let Some(root) = component.get_mut("root") {
            materialize_node(root, materializer, outcome);
        }
    }
    materializer.served_root = served_root;
    materializer.remote = remote;
    materializer.page = page;
}

/// Stamp intrinsic image dimensions without copying any asset bytes. Browserless
/// execution measures a document whose images have finished loading, so the
/// deterministic layout feedback needs the same intrinsic evidence before it can
/// answer those measurements. Resolution, containment, digest, size, and magic
/// validation are identical to materialization; only the file copies are skipped. Gives the
/// files that it looked for.
pub fn annotate_intrinsic_dimensions(model: &mut SourceModel, model_path: &Path) -> FilesRead {
    let Some(archive) = parent_directory(model_path) else {
        return FilesRead::default();
    };
    let project = project_root_near_model(model_path);
    let served_root = model
        .executed_document
        .as_ref()
        .and_then(|doc| served_root_path(&doc.served_root));
    let mut materializer = Materializer {
        project,
        served_root,
        page: None,
        archive,
        project_destinations: Vec::new(),
        archive_destinations: Vec::new(),
        by_digest: BTreeSet::new(),
        validated_archive_assets: BTreeMap::new(),
        total: 0,
        written: BTreeSet::new(),
        written_names: BTreeSet::new(),
        svg_bytes: BTreeMap::new(),
        remote: RemoteImages::of(model.executed_document.as_ref()),
        files: FilesRead::default(),
    };
    let mut outcome = MaterializeOutcome::default();
    for component in &mut model.components {
        annotate_node(&mut component.root, &mut materializer, &mut outcome);
    }
    materializer.files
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
        page: fill_images::page_of(&document.metadata),
        archive,
        project_destinations,
        archive_destinations,
        by_digest: BTreeSet::new(),
        validated_archive_assets: BTreeMap::new(),
        total: 0,
        written: BTreeSet::new(),
        written_names: BTreeSet::new(),
        svg_bytes: BTreeMap::new(),
        remote: RemoteImages::of_metadata(&document.metadata),
        files: FilesRead::default(),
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
