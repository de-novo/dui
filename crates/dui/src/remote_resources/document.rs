//! The remote stylesheets and fonts the initial document loads.
use super::{
    CacheReads, RemoteDocumentResources, cross_origin, decode_attribute, document_cache::Resource,
    font_container, record, unavailable_entry,
};
use dui_built_css::remote;
use dui_core::html_parser::{self, HtmlDocument, HtmlNodeKind};
use dui_core::source_model as sm;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_STYLESHEETS: usize = 32;
const MAX_IMPORT_DEPTH: usize = 4;
const MAX_FONTS: usize = 96;
const MAX_TOTAL_FONT_BYTES: u64 = 24 * 1024 * 1024;

fn attribute(document: &HtmlDocument, index: usize, name: &str) -> Option<String> {
    document.nodes[index]
        .attr(name)
        .flatten()
        .map(decode_attribute)
}

fn rel_tokens(value: &str) -> impl Iterator<Item = String> + '_ {
    value
        .split_ascii_whitespace()
        .map(|token| token.to_ascii_lowercase())
}

pub(super) enum InitialStyle {
    /// A linked sheet's absolute URL.
    Link(url::Url),
    /// A `<style>` element's text.
    Inline(url::Url, String),
}

/// `link`, `style` and `base` elements outside templates, in document order.
fn walk(document: &HtmlDocument, index: usize, out: &mut Vec<usize>) {
    let node = &document.nodes[index];
    if let HtmlNodeKind::Element { tag, .. } = &node.kind {
        match tag.as_str() {
            "template" => return,
            "link" | "style" | "base" => {
                out.push(index);
                return;
            }
            _ => {}
        }
    }
    for &child in &node.children {
        walk(document, child, out);
    }
}

/// The initial document's style sources in document order.
pub(super) fn initial_styles(source: &str, base: &url::Url) -> Vec<InitialStyle> {
    let document = html_parser::parse(source);
    let mut found = Vec::new();
    walk(&document, 0, &mut found);
    // The first `<base href>` sets the document base URL.
    let document_base = found
        .iter()
        .find(|index| document.nodes[**index].tag() == Some("base"))
        .and_then(|index| attribute(&document, *index, "href"))
        .and_then(|href| base.join(href.trim()).ok())
        .unwrap_or_else(|| base.clone());
    found
        .into_iter()
        .filter_map(|index| match document.nodes[index].tag() {
            Some("link") => {
                let rel = attribute(&document, index, "rel")?;
                if !rel_tokens(&rel).any(|token| token == "stylesheet") {
                    return None;
                }
                let href = attribute(&document, index, "href")?;
                let href = href.trim();
                if href.is_empty() {
                    return None;
                }
                let mut url = document_base.join(href).ok()?;
                url.set_fragment(None);
                Some(InitialStyle::Link(url))
            }
            Some("style") => Some(InitialStyle::Inline(
                document_base.clone(),
                document.nodes[index]
                    .raw_text_range()
                    .and_then(|(start, end)| source.get(start..end))
                    .unwrap_or_default()
                    .to_owned(),
            )),
            _ => None,
        })
        .collect()
}

/// The file the executor serves for a same-origin URL: the artifact root, then its `dist`.
fn served_file(artifact_root: &Path, url: &url::Url) -> Option<PathBuf> {
    let path = url.to_file_path_like()?;
    let root = artifact_root.canonicalize().ok()?;
    for candidate in [root.join(&path), root.join("dist").join(&path)] {
        let Ok(file) = candidate.canonicalize() else {
            continue;
        };
        if file.starts_with(&root) && file.is_file() {
            return Some(file);
        }
    }
    None
}

trait UrlPath {
    fn to_file_path_like(&self) -> Option<PathBuf>;
}

impl UrlPath for url::Url {
    fn to_file_path_like(&self) -> Option<PathBuf> {
        let decoded = percent_decode(self.path())?;
        let relative = decoded.trim_start_matches('/');
        if relative.is_empty() || relative.contains('\0') {
            return None;
        }
        Some(PathBuf::from(relative))
    }
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = text.get(index + 1..index + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Top-level `@import` URLs and `@font-face` source lists of one sheet, resolved against the
/// sheet's own URL.
pub(super) fn sheet_references(
    sheet_url: &url::Url,
    css: &str,
) -> (Vec<url::Url>, Vec<Vec<url::Url>>) {
    let Ok(file) = dui_css::StylesheetFile::parse(sheet_url.as_str(), css.to_owned()) else {
        return (Vec::new(), Vec::new());
    };
    let scan = dui_css::fonts::scan_fonts(&file);
    let imports = scan
        .imports
        .iter()
        .filter_map(|import| sheet_url.join(&import.url).ok())
        .map(|mut url| {
            url.set_fragment(None);
            url
        })
        .collect();
    let faces = scan
        .faces
        .iter()
        .filter_map(|face| face.descriptors.get("src"))
        .map(|src| {
            dui_css::fonts::parse_font_src(src)
                .into_iter()
                // A browser tries the first source whose format it supports.
                .filter(|entry| {
                    entry
                        .format
                        .as_deref()
                        .is_none_or(dui_core::source_model::font_format_supported)
                        && entry
                            .tech
                            .iter()
                            .all(|tech| dui_core::source_model::font_tech_supported(tech))
                })
                .filter_map(|entry| entry.url)
                .filter(|url| !url.starts_with("data:"))
                .filter_map(|url| sheet_url.join(&url).ok())
                .filter(|url| matches!(url.scheme(), "http" | "https"))
                .map(|mut url| {
                    url.set_fragment(None);
                    url
                })
                .collect::<Vec<_>>()
        })
        .filter(|sources| !sources.is_empty())
        .collect();
    (imports, faces)
}

/// Reads one document's stylesheets breadth first, then the fonts their rules name.
struct DocumentIntake<'a> {
    base: &'a url::Url,
    reads: Option<&'a mut CacheReads>,
    out: RemoteDocumentResources,
    records: BTreeMap<String, sm::RemoteResource>,
    /// Remote stylesheets to read, with the depth of the `@import` that named each.
    sheets: VecDeque<(url::Url, usize)>,
    /// The remote sources of each font face, in the order a browser tries them.
    faces: Vec<Vec<url::Url>>,
    font_bytes: u64,
    font_count: usize,
}

impl DocumentIntake<'_> {
    fn sheet_unavailable(&mut self, key: String, reason: &str) {
        self.out.unavailable.push(format!("{key}: {reason}"));
        self.out.worker.insert(key, unavailable_entry(reason));
    }

    fn initial_style(&mut self, style: InitialStyle, artifact_root: &Path) {
        match style {
            InitialStyle::Link(url) if cross_origin(&url, self.base) => {
                self.sheets.push_back((url, 0));
            }
            InitialStyle::Link(url) => {
                if let Some(file) = served_file(artifact_root, &url)
                    && let Ok(css) = fs::read_to_string(file)
                {
                    self.local_sheet_references(&url, &css, 0);
                }
            }
            InitialStyle::Inline(base, css) => self.local_sheet_references(&base, &css, 0),
        }
    }

    fn local_sheet_references(&mut self, sheet_url: &url::Url, css: &str, depth: usize) {
        let (imports, faces) = sheet_references(sheet_url, css);
        let base = self.base;
        self.sheets
            .extend(imports.into_iter().map(|url| (url, depth + 1)));
        self.faces.extend(faces.into_iter().filter_map(|sources| {
            let remote: Vec<_> = sources
                .into_iter()
                .filter(|url| cross_origin(url, base))
                .collect();
            (!remote.is_empty()).then_some(remote)
        }));
    }

    fn read_stylesheets(&mut self, artifact_root: &Path) {
        let mut local = BTreeSet::new();
        let mut seen = BTreeSet::new();
        while let Some((url, depth)) = self.sheets.pop_front() {
            let key = url.to_string();
            // A built sheet can import another local sheet before reaching a CDN.
            // Discover dependencies only. Never send same-origin paths to the
            // network or count local text as a fetched remote response.
            if !cross_origin(&url, self.base) {
                if !matches!(url.scheme(), "http" | "https") || local.contains(&key) {
                    continue;
                }
                if depth > MAX_IMPORT_DEPTH || local.len() >= MAX_STYLESHEETS {
                    self.out
                        .unavailable
                        .push(format!("{key}: local stylesheet import bound exceeded"));
                    continue;
                }
                local.insert(key.clone());
                if let Some(file) = served_file(artifact_root, &url)
                    && file
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("css"))
                    && fs::metadata(&file).is_ok_and(|m| m.len() <= remote::MAX_STYLESHEET_BYTES)
                    && let Ok(css) = fs::read_to_string(file)
                {
                    self.local_sheet_references(&url, &css, depth);
                } else {
                    self.out
                        .unavailable
                        .push(format!("{key}: local CSS import was not read"));
                }
                continue;
            }
            if !seen.insert(key.clone()) {
                continue;
            }
            if seen.len() > MAX_STYLESHEETS || depth > MAX_IMPORT_DEPTH {
                self.sheet_unavailable(key, "the remote stylesheet bound was exceeded");
                continue;
            }
            match Resource::Stylesheet.read(&key, self.reads.as_deref_mut()) {
                Ok(resource) => self.stylesheet(key, &url, depth, &resource),
                Err(reason) => self.sheet_unavailable(key, &reason),
            }
        }
    }

    fn stylesheet(
        &mut self,
        key: String,
        url: &url::Url,
        depth: usize,
        resource: &remote::RemoteResource,
    ) {
        self.records.insert(
            key.clone(),
            record(resource, sm::RemoteResourceKind::Stylesheet),
        );
        let mut body = "";
        if resource.mime_essence().as_deref() == Some("text/css") {
            let bytes = resource
                .bytes
                .strip_prefix(b"\xEF\xBB\xBF".as_slice())
                .unwrap_or(&resource.bytes);
            let Ok(css) = std::str::from_utf8(bytes) else {
                self.sheet_unavailable(key, "the stylesheet body is not UTF-8");
                return;
            };
            body = css;
            let sheet_url = url::Url::parse(&resource.final_url).unwrap_or_else(|_| url.clone());
            let (imports, faces) = sheet_references(&sheet_url, css);
            self.sheets
                .extend(imports.into_iter().map(|import| (import, depth + 1)));
            self.faces.extend(faces);
        }
        self.out.worker.insert(
            key,
            json!({
                "status": "fetched",
                "body": body,
                "contentType": resource.content_type,
                "finalUrl": resource.final_url,
                "sha256": resource.sha256,
                "stylesheetRefused": resource.stylesheet_refused(),
            }),
        );
    }

    /// Reads the first source of a face that answers, as a browser does.
    fn read_face(&mut self, sources: Vec<url::Url>) {
        let mut reasons = Vec::new();
        for url in sources {
            let key = url.to_string();
            if self.records.contains_key(&key) {
                return;
            }
            if self.font_count >= MAX_FONTS || self.font_bytes >= MAX_TOTAL_FONT_BYTES {
                self.out
                    .unavailable
                    .push(format!("{key}: the remote font bound was exceeded"));
                return;
            }
            match Resource::Font.read(&key, self.reads.as_deref_mut()) {
                Ok(resource) => {
                    self.font(key, &resource);
                    return;
                }
                Err(reason) => reasons.push(format!("{key}: {reason}")),
            }
        }
        self.out.unavailable.extend(reasons);
    }

    fn font(&mut self, key: String, resource: &remote::RemoteResource) {
        self.font_count += 1;
        self.font_bytes = self.font_bytes.saturating_add(resource.bytes.len() as u64);
        let entry = record(resource, sm::RemoteResourceKind::Font);
        let refusal =
            if !entry.url.starts_with("https://") || !entry.final_url.starts_with("https://") {
                Some("only public HTTPS font resources are materialized")
            } else if self.font_bytes > MAX_TOTAL_FONT_BYTES {
                Some("the remote font bound was exceeded")
            } else if let Some((ext, _)) = font_container(&entry) {
                (!dui_css::fonts::font_magic_matches(ext, &resource.bytes))
                    .then_some("font bytes are empty or do not match their content type")
            } else {
                Some("font response content type is not a supported font container")
            };
        if let Some(reason) = refusal {
            self.out.unavailable.push(format!("{key}: {reason}"));
        } else {
            self.out.font_inputs.push(entry.clone());
        }
        self.records.insert(key, entry);
    }

    fn finish(mut self) -> RemoteDocumentResources {
        self.out.records = self.records.into_values().collect();
        if !self.out.font_inputs.is_empty() {
            self.out.font_inputs.extend(
                self.out
                    .records
                    .iter()
                    .filter(|r| r.kind == sm::RemoteResourceKind::Stylesheet)
                    .cloned(),
            );
        }
        self.out.sorted()
    }
}

/// Read the remote stylesheets (with their `@import` closure) and font files the initial
/// document at `html` loads when served at `base_url` from `artifact_root`.
pub fn read_document_resources(
    html: &Path,
    artifact_root: &Path,
    base_url: &str,
) -> RemoteDocumentResources {
    collect(html, artifact_root, base_url, None)
}

/// Record both hits and misses on the initial document's resource path.
/// Discovery never populates the cache.
pub(crate) fn read_cached_document(
    html: &Path,
    artifact_root: &Path,
    base_url: &str,
    reads: &mut CacheReads,
) -> RemoteDocumentResources {
    collect(html, artifact_root, base_url, Some(reads))
}

fn collect(
    html: &Path,
    artifact_root: &Path,
    base_url: &str,
    reads: Option<&mut CacheReads>,
) -> RemoteDocumentResources {
    let (Ok(base), Ok(source)) = (url::Url::parse(base_url), fs::read_to_string(html)) else {
        return RemoteDocumentResources::default();
    };
    let mut intake = DocumentIntake {
        base: &base,
        reads,
        out: RemoteDocumentResources::default(),
        records: BTreeMap::new(),
        sheets: VecDeque::new(),
        faces: Vec::new(),
        font_bytes: 0,
        font_count: 0,
    };
    for style in initial_styles(&source, &base) {
        intake.initial_style(style, artifact_root);
    }
    intake.read_stylesheets(artifact_root);
    for sources in std::mem::take(&mut intake.faces) {
        intake.read_face(sources);
    }
    intake.finish()
}
