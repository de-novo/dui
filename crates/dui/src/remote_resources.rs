//! Remote stylesheets and fonts an executed document loads (#935).
//!
//! The confined executor has no network. Before it runs, this shell step reads the initial
//! document the way a browser starts loading it: every `<link rel="stylesheet">` whose URL is
//! on another origin, and every remote `@import` in the document's own `<style>` elements and
//! same-origin linked sheets. Each sheet's own `@import`s and `@font-face` sources follow.
//! Bytes come from `dui_built_css::remote` (bounded GET, content-addressed cache with
//! provenance, offline replay). The executor receives the stylesheet bodies as data; the
//! renderer receives every body as a content-addressed asset beside the expanded model.
//! Nothing is guessed: a resource that cannot be read is passed on with its reason.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use dui_built_css::remote;
use dui_core::html_parser::{self, HtmlDocument, HtmlNodeKind};
use dui_core::source_model as sm;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

const MAX_STYLESHEETS: usize = 32;
const MAX_IMPORT_DEPTH: usize = 4;
const MAX_FONTS: usize = 96;
const MAX_TOTAL_FONT_BYTES: u64 = 24 * 1024 * 1024;

/// What the shell read for one execution.
#[derive(Clone, Debug, Default)]
pub struct RemoteDocumentResources {
    /// Executor input keyed by absolute URL: `{status: "fetched", body, contentType,
    /// finalUrl, sha256}` for a stylesheet or runtime non-font resource, or
    /// `{status: "unavailable", reason}`.
    pub worker: Map<String, Value>,
    /// Runtime font responses keyed by absolute URL. They are separate because a font
    /// fetch is CORS-mode while other runtime resource kinds can use another mode for
    /// the same URL.
    pub font_worker: Map<String, Value>,
    /// Provenance of every response read, sorted by URL.
    pub records: Vec<sm::RemoteResource>,
    /// Subset of intake eligible for executed font rules. Keep all responses
    /// as provenance even if a font container contradicts its content type.
    pub font_inputs: Vec<sm::RemoteResource>,
    /// `url: reason` for every resource that could not be read.
    pub unavailable: Vec<String>,
}

/// Decode the character references an attribute value may carry. Only the references a URL
/// can contain are decoded; anything else stays literal, so a mismatch leaves the resource
/// unread rather than misread.
pub(crate) fn decode_attribute(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(index) = rest.find('&') {
        out.push_str(&rest[..index]);
        rest = &rest[index..];
        let Some(end) = rest.find(';').filter(|end| *end <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let decoded = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => name
                .strip_prefix("#x")
                .or_else(|| name.strip_prefix("#X"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                .and_then(char::from_u32),
        };
        if let Some(ch) = decoded {
            out.push(ch);
            rest = &rest[end + 1..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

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

enum InitialStyle {
    /// A linked sheet's absolute URL.
    Link(url::Url),
    /// A `<style>` element's text.
    Inline(String),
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
fn initial_styles(source: &str, base: &url::Url) -> Vec<InitialStyle> {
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

fn cross_origin(url: &url::Url, base: &url::Url) -> bool {
    matches!(url.scheme(), "http" | "https") && url.origin() != base.origin()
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
fn sheet_references(sheet_url: &url::Url, css: &str) -> (Vec<url::Url>, Vec<Vec<url::Url>>) {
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

pub(crate) fn font_container(font: &sm::RemoteResource) -> Option<(&'static str, &'static str)> {
    remote::font_container(font.content_type.as_deref())
}

fn record(resource: &remote::RemoteResource, kind: sm::RemoteResourceKind) -> sm::RemoteResource {
    sm::RemoteResource {
        url: resource.url.clone(),
        final_url: resource.final_url.clone(),
        kind,
        content_type: resource.content_type.clone(),
        access_control_allow_origin: resource.access_control_allow_origin.clone(),
        request_origin: resource.request_origin.clone(),
        sha256: resource.sha256.clone(),
        bytes: resource.bytes.len() as u64,
        fetched_at: resource.fetched_at.clone(),
        asset: format!("remote-{}", resource.sha256),
    }
}

/// Read the remote stylesheets (with their `@import` closure) and font files the initial
/// document at `html` loads when served at `base_url` from `artifact_root`.
pub fn read_document_resources(
    html: &Path,
    artifact_root: &Path,
    base_url: &str,
) -> RemoteDocumentResources {
    let mut out = RemoteDocumentResources::default();
    let Ok(base) = url::Url::parse(base_url) else {
        return out;
    };
    let Ok(source) = fs::read_to_string(html) else {
        return out;
    };
    let mut queue = VecDeque::<(url::Url, usize)>::new();
    let mut fonts = Vec::<Vec<url::Url>>::new();
    let enqueue_initial_references =
        |sheet_url: &url::Url,
         css: &str,
         queue: &mut VecDeque<_>,
         fonts: &mut Vec<Vec<url::Url>>| {
            let (imports, faces) = sheet_references(sheet_url, css);
            for import in imports {
                if cross_origin(&import, &base) {
                    queue.push_back((import, 1));
                }
            }
            fonts.extend(faces.into_iter().filter_map(|sources| {
                let remote: Vec<_> = sources
                    .into_iter()
                    .filter(|url| cross_origin(url, &base))
                    .collect();
                (!remote.is_empty()).then_some(remote)
            }));
        };
    for style in initial_styles(&source, &base) {
        match style {
            InitialStyle::Link(url) if cross_origin(&url, &base) => queue.push_back((url, 0)),
            InitialStyle::Link(url) => {
                if let Some(file) = served_file(artifact_root, &url)
                    && let Ok(css) = fs::read_to_string(file)
                {
                    enqueue_initial_references(&url, &css, &mut queue, &mut fonts);
                }
            }
            InitialStyle::Inline(css) if !css.is_empty() => {
                enqueue_initial_references(&base, &css, &mut queue, &mut fonts);
            }
            InitialStyle::Inline(_) => {}
        }
    }
    let mut seen = BTreeSet::new();
    let mut records = BTreeMap::<String, sm::RemoteResource>::new();
    while let Some((url, depth)) = queue.pop_front() {
        let key = url.to_string();
        if !seen.insert(key.clone()) {
            continue;
        }
        if seen.len() > MAX_STYLESHEETS || depth > MAX_IMPORT_DEPTH {
            let reason = "the remote stylesheet bound was exceeded".to_owned();
            out.unavailable.push(format!("{key}: {reason}"));
            out.worker
                .insert(key, json!({"status": "unavailable", "reason": reason}));
            continue;
        }
        let resource = match remote::fetch(
            &key,
            remote::MAX_STYLESHEET_BYTES,
            remote::RequestMode::NoCors,
        ) {
            Ok(resource) => resource,
            Err(reason) => {
                out.unavailable.push(format!("{key}: {reason}"));
                out.worker
                    .insert(key, json!({"status": "unavailable", "reason": reason}));
                continue;
            }
        };
        records.insert(
            key.clone(),
            record(&resource, sm::RemoteResourceKind::Stylesheet),
        );
        let is_css = resource.mime_essence().as_deref() == Some("text/css");
        let refused = resource.stylesheet_refused();
        let body = if is_css {
            let bytes = resource
                .bytes
                .strip_prefix(b"\xEF\xBB\xBF".as_slice())
                .unwrap_or(&resource.bytes);
            match String::from_utf8(bytes.to_vec()) {
                Ok(body) => Some(body),
                Err(_) => {
                    let reason = "the stylesheet body is not UTF-8".to_owned();
                    out.unavailable.push(format!("{key}: {reason}"));
                    out.worker
                        .insert(key, json!({"status": "unavailable", "reason": reason}));
                    continue;
                }
            }
        } else {
            None
        };
        if let Some(body) = body.as_deref() {
            let sheet_url = url::Url::parse(&resource.final_url).unwrap_or_else(|_| url.clone());
            let (imports, faces) = sheet_references(&sheet_url, body);
            for import in imports {
                queue.push_back((import, depth + 1));
            }
            fonts.extend(faces);
        }
        out.worker.insert(
            key,
            json!({
                "status": "fetched",
                "body": body.unwrap_or_default(),
                "contentType": resource.content_type,
                "finalUrl": resource.final_url,
                "sha256": resource.sha256,
                "stylesheetRefused": refused,
            }),
        );
    }
    let mut font_bytes = 0u64;
    let mut font_count = 0usize;
    'faces: for sources in fonts {
        let mut reasons = Vec::new();
        for url in sources {
            let key = url.to_string();
            if records.contains_key(&key) {
                continue 'faces;
            }
            if font_count >= MAX_FONTS || font_bytes >= MAX_TOTAL_FONT_BYTES {
                out.unavailable
                    .push(format!("{key}: the remote font bound was exceeded"));
                continue 'faces;
            }
            match remote::fetch(&key, remote::MAX_FONT_BYTES, remote::RequestMode::Cors) {
                Ok(resource) => {
                    font_count += 1;
                    font_bytes = font_bytes.saturating_add(resource.bytes.len() as u64);
                    let entry = record(&resource, sm::RemoteResourceKind::Font);
                    let reason = if !entry.url.starts_with("https://")
                        || !entry.final_url.starts_with("https://")
                    {
                        Some("only public HTTPS font resources are materialized")
                    } else if font_bytes > MAX_TOTAL_FONT_BYTES {
                        Some("the remote font bound was exceeded")
                    } else if let Some((ext, _)) = font_container(&entry) {
                        (!dui_css::fonts::font_magic_matches(ext, &resource.bytes))
                            .then_some("font bytes are empty or do not match their content type")
                    } else {
                        Some("font response content type is not a supported font container")
                    };
                    if let Some(reason) = reason {
                        out.unavailable.push(format!("{key}: {reason}"));
                    } else {
                        out.font_inputs.push(entry.clone());
                    }
                    records.insert(key, entry);
                    continue 'faces;
                }
                Err(reason) => reasons.push(format!("{key}: {reason}")),
            }
        }
        out.unavailable.extend(reasons);
    }
    out.records = records.into_values().collect();
    if !out.font_inputs.is_empty() {
        out.font_inputs.extend(
            out.records
                .iter()
                .filter(|r| r.kind == sm::RemoteResourceKind::Stylesheet)
                .cloned(),
        );
    }
    out.unavailable.sort();
    out.unavailable.dedup();
    out
}

/// Bounds for runtime resource reads. They are deliberately independent of the stylesheet
/// and font budgets: one is initial document input, the other is application runtime input.
pub const MAX_RUNTIME_RESOURCES: usize = 96;
pub const MAX_RUNTIME_RESOURCE_BYTES: u64 = 8 * 1024 * 1024;
pub const MAX_TOTAL_RUNTIME_RESOURCE_BYTES: u64 = 32 * 1024 * 1024;

fn runtime_kind(value: &str) -> Option<sm::RemoteResourceKind> {
    match value {
        "fetch" => Some(sm::RemoteResourceKind::Fetch),
        "XMLHttpRequest" | "xmlhttprequest" | "xml-http-request" => {
            Some(sm::RemoteResourceKind::XmlHttpRequest)
        }
        "img" | "image" => Some(sm::RemoteResourceKind::Img),
        "svg-image" => Some(sm::RemoteResourceKind::SvgImage),
        "svg-use" => Some(sm::RemoteResourceKind::SvgUse),
        "icon" => Some(sm::RemoteResourceKind::Icon),
        "font" | "fontface" | "font-face" => Some(sm::RemoteResourceKind::Font),
        _ => None,
    }
}

fn is_runtime_kind(kind: sm::RemoteResourceKind) -> bool {
    matches!(
        kind,
        sm::RemoteResourceKind::Fetch
            | sm::RemoteResourceKind::XmlHttpRequest
            | sm::RemoteResourceKind::Img
            | sm::RemoteResourceKind::SvgImage
            | sm::RemoteResourceKind::SvgUse
            | sm::RemoteResourceKind::Icon
            | sm::RemoteResourceKind::Font
    )
}

fn absolute_without_fragment(raw: &str) -> Option<String> {
    let mut url = url::Url::parse(raw).ok()?;
    url.set_fragment(None);
    Some(url.to_string())
}

fn same_remote_resource(left: &sm::RemoteResource, right: &sm::RemoteResource) -> bool {
    left.url == right.url
        && left.kind == right.kind
        && left.sha256 == right.sha256
        && left.final_url == right.final_url
}

fn is_initial_remote_resource(
    resource: &sm::RemoteResource,
    initial_records: &[sm::RemoteResource],
) -> bool {
    initial_records
        .iter()
        .any(|initial| same_remote_resource(initial, resource))
}

/// Provenance for the responses one execution actually consumed. Runtime responses can be
/// fetched speculatively for requests an earlier round parked; an application fallback that
/// the final round never fires must not become model provenance merely because its bytes are
/// in the cache. Stylesheet records and the initial document's declarative font records are
/// initial-document input and stay as before; a runtime font record does not.
pub fn records_read_by_execution(
    records: &[sm::RemoteResource],
    execution_output: &Value,
    initial_records: &[sm::RemoteResource],
) -> Vec<sm::RemoteResource> {
    let mut consumed =
        std::collections::BTreeSet::<(String, sm::RemoteResourceKind, Option<String>)>::new();
    for status in ["answered", "failed"] {
        for entry in execution_output
            .pointer(&format!("/network/{status}"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if entry.get("source").and_then(Value::as_str) != Some("remote-resource") {
                continue;
            }
            let Some(kind) = entry
                .get("type")
                .and_then(Value::as_str)
                .and_then(runtime_kind)
            else {
                continue;
            };
            let Some(url) = entry
                .get("url")
                .and_then(Value::as_str)
                .and_then(absolute_without_fragment)
            else {
                continue;
            };
            let sha256 = entry
                .get("sha256")
                .and_then(Value::as_str)
                .map(str::to_owned);
            consumed.insert((url, kind, sha256));
        }
    }
    let mut out = records
        .iter()
        .filter(|resource| {
            if !is_runtime_kind(resource.kind)
                || is_initial_remote_resource(resource, initial_records)
            {
                return true;
            }
            let Some(url) = absolute_without_fragment(&resource.url) else {
                return false;
            };
            consumed
                .iter()
                .any(|(consumed_url, consumed_kind, consumed_sha)| {
                    *consumed_url == url
                        && *consumed_kind == resource.kind
                        && consumed_sha
                            .as_deref()
                            .is_none_or(|sha256| sha256 == resource.sha256)
                })
        })
        .cloned()
        .collect::<Vec<_>>();
    sort_remote_records(&mut out);
    out
}

pub fn sort_remote_records(records: &mut Vec<sm::RemoteResource>) {
    records.sort_by(|left, right| {
        left.url
            .cmp(&right.url)
            .then_with(|| left.kind.cmp(&right.kind))
            .then_with(|| left.sha256.cmp(&right.sha256))
    });
    records.dedup_by(|left, right| left.url == right.url && left.kind == right.kind);
}

/// The shell replays one fixed request shape, so a request whose author set any header is
/// not the request the shell would make: a credential header carries identity, and any other
/// non-safelisted header would make a browser send a CORS preflight whose outcome is not
/// modeled. Such a request stays pending with its reason.
fn request_has_author_headers(entry: &Value) -> bool {
    // Older workers reported an array. An ambiguous flag or conflicting
    // legacy record must never authorize replay.
    if entry
        .get("hasAuthorHeaders")
        .is_some_and(|flag| flag != false)
    {
        return true;
    }
    match entry.get("headers") {
        None | Some(Value::Null) => false,
        Some(Value::Array(headers)) => !headers.is_empty(),
        Some(_) => true,
    }
}

fn declared_resource_exists(
    resources: Option<&Map<String, Value>>,
    raw: &str,
    absolute: &url::Url,
) -> bool {
    let Some(resources) = resources else {
        return false;
    };
    let mut keys = vec![
        raw.to_owned(),
        absolute.to_string(),
        absolute.path().to_owned(),
    ];
    if let Some(query) = absolute.query() {
        keys.push(format!("{}?{query}", absolute.path()));
    }
    keys.iter().any(|key| resources.contains_key(key))
}

fn eligible_runtime_request(
    entry: &Value,
    base: &url::Url,
    declared: Option<&Map<String, Value>>,
) -> Option<(url::Url, sm::RemoteResourceKind)> {
    let kind = runtime_kind(entry.get("type").and_then(Value::as_str)?)?;
    let raw = entry.get("url").and_then(Value::as_str)?;
    let mut url = base.join(raw).or_else(|_| url::Url::parse(raw)).ok()?;
    url.set_fragment(None);
    if !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    if !matches!(url.scheme(), "http" | "https") || !cross_origin(&url, base) {
        return None;
    }
    if entry.get("method").and_then(Value::as_str).unwrap_or("GET") != "GET"
        || entry.get("hasBody").and_then(Value::as_bool) == Some(true)
    {
        return None;
    }
    let credentials = entry.get("credentials").and_then(Value::as_str);
    let explicit = entry
        .get("explicitCredentials")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if credentials == Some("include") && explicit {
        return None;
    }
    if entry.get("withCredentials").and_then(Value::as_bool) == Some(true)
        || request_has_author_headers(entry)
        || declared_resource_exists(declared, raw, &url)
    {
        return None;
    }
    Some((url, kind))
}

fn record_with_kind(
    template: &sm::RemoteResource,
    kind: sm::RemoteResourceKind,
) -> sm::RemoteResource {
    sm::RemoteResource {
        kind,
        ..template.clone()
    }
}

fn record_from_worker_entry(
    url: &str,
    entry: &Value,
    kind: sm::RemoteResourceKind,
) -> Option<sm::RemoteResource> {
    let sha256 = entry.get("sha256").and_then(Value::as_str)?.to_owned();
    Some(sm::RemoteResource {
        url: url.to_owned(),
        final_url: entry
            .get("finalUrl")
            .and_then(Value::as_str)
            .unwrap_or(url)
            .to_owned(),
        kind,
        content_type: entry
            .get("contentType")
            .and_then(Value::as_str)
            .map(str::to_owned),
        access_control_allow_origin: entry
            .get("accessControlAllowOrigin")
            .and_then(Value::as_str)
            .map(str::to_owned),
        request_origin: entry
            .get("requestOrigin")
            .and_then(Value::as_str)
            .map(str::to_owned),
        sha256: sha256.clone(),
        bytes: entry
            .get("bytes")
            .and_then(Value::as_u64)
            .unwrap_or_default(),
        fetched_at: entry
            .get("fetchedAt")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        asset: format!("remote-{sha256}"),
    })
}

/// Read newly discovered runtime requests after one execution. Only requests that are
/// eligible from Fetch-standard facts reach the shared bounded intake; everything else is
/// left for the executor to report as pending with its reason.
pub fn read_runtime_resources(
    execution_output: &Value,
    base_url: &str,
    worker_state: &Value,
    prior_records: &[sm::RemoteResource],
    initial_records: &[sm::RemoteResource],
) -> RemoteDocumentResources {
    fn unavailable_entry(
        target: &mut Map<String, Value>,
        unavailable: &mut Vec<String>,
        url: &str,
        reason: String,
    ) {
        unavailable.push(format!("{url}: {reason}"));
        target.insert(
            url.to_owned(),
            json!({"status":"unavailable","reason":reason}),
        );
    }
    fn worker_entry(resource: &remote::RemoteResource) -> Value {
        json!({
            "status":"fetched",
            "bodyBase64":STANDARD.encode(&resource.bytes),
            "contentType":resource.content_type,
            "accessControlAllowOrigin":resource.access_control_allow_origin,
            "requestOrigin":resource.request_origin,
            "finalUrl":resource.final_url,
            "sha256":resource.sha256,
            "bytes":resource.bytes.len(),
            "fetchedAt":resource.fetched_at,
        })
    }

    let mut out = RemoteDocumentResources::default();
    let Ok(base) = url::Url::parse(base_url) else {
        return out;
    };
    let declared = worker_state
        .pointer("/environment/resources")
        .and_then(Value::as_object);
    let existing = worker_state
        .pointer("/environment/remoteResources")
        .and_then(Value::as_object);
    let existing_fonts = worker_state
        .pointer("/environment/remoteFontResources")
        .and_then(Value::as_object);
    let mut wanted: BTreeMap<String, BTreeSet<sm::RemoteResourceKind>> = BTreeMap::new();
    for entry in execution_output
        .pointer("/network/pending")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some((url, kind)) = eligible_runtime_request(entry, &base, declared) {
            wanted.entry(url.to_string()).or_default().insert(kind);
        }
    }
    if wanted.is_empty() {
        return out;
    }

    let mut known_pairs = BTreeSet::new();
    let mut known_urls = BTreeSet::new();
    let mut total_bytes = 0u64;
    let mut counted_blobs = BTreeSet::new();
    for resource in prior_records {
        if !is_runtime_kind(resource.kind) || is_initial_remote_resource(resource, initial_records)
        {
            continue;
        }
        known_pairs.insert((resource.url.clone(), resource.kind));
        known_urls.insert(resource.url.clone());
        if counted_blobs.insert(resource.sha256.clone()) {
            total_bytes = total_bytes.saturating_add(resource.bytes);
        }
    }
    let mut runtime_count = known_urls.len();
    let mut records = Vec::new();
    for (url, kinds) in wanted {
        let font_needed = kinds.contains(&sm::RemoteResourceKind::Font);
        let other_kinds = kinds
            .iter()
            .copied()
            .filter(|kind| *kind != sm::RemoteResourceKind::Font)
            .collect::<Vec<_>>();

        if font_needed {
            let mut have_entry = false;
            if let Some(entry) = existing_fonts.and_then(|entries| entries.get(&url)) {
                have_entry = true;
                if entry.get("status").and_then(Value::as_str) == Some("fetched")
                    && known_pairs.insert((url.clone(), sm::RemoteResourceKind::Font))
                    && let Some(template) = prior_records
                        .iter()
                        .find(|resource| {
                            resource.url == url && resource.kind == sm::RemoteResourceKind::Font
                        })
                        .map(|template| record_with_kind(template, sm::RemoteResourceKind::Font))
                        .or_else(|| {
                            record_from_worker_entry(&url, entry, sm::RemoteResourceKind::Font)
                        })
                {
                    records.push(template);
                }
            }
            if !have_entry {
                if runtime_count >= MAX_RUNTIME_RESOURCES
                    || total_bytes >= MAX_TOTAL_RUNTIME_RESOURCE_BYTES
                {
                    unavailable_entry(
                        &mut out.font_worker,
                        &mut out.unavailable,
                        &url,
                        "the runtime remote resource bound was exceeded".to_owned(),
                    );
                } else {
                    match remote::fetch(&url, remote::MAX_FONT_BYTES, remote::RequestMode::Cors) {
                        Ok(resource) => {
                            let bytes = resource.bytes.len() as u64;
                            if total_bytes.saturating_add(bytes) > MAX_TOTAL_RUNTIME_RESOURCE_BYTES
                            {
                                unavailable_entry(
                                    &mut out.font_worker,
                                    &mut out.unavailable,
                                    &url,
                                    "the runtime remote resource byte bound was exceeded"
                                        .to_owned(),
                                );
                            } else {
                                runtime_count += 1;
                                total_bytes = total_bytes.saturating_add(bytes);
                                if known_pairs.insert((url.clone(), sm::RemoteResourceKind::Font)) {
                                    records.push(record(&resource, sm::RemoteResourceKind::Font));
                                }
                                out.font_worker.insert(url.clone(), worker_entry(&resource));
                            }
                        }
                        Err(reason) => unavailable_entry(
                            &mut out.font_worker,
                            &mut out.unavailable,
                            &url,
                            reason,
                        ),
                    }
                }
            }
        }

        if other_kinds.is_empty() {
            continue;
        }
        if let Some(entry) = existing.and_then(|entries| entries.get(&url)) {
            if entry.get("status").and_then(Value::as_str) == Some("fetched") {
                for kind in other_kinds {
                    if known_pairs.insert((url.clone(), kind))
                        && let Some(template) = prior_records
                            .iter()
                            .find(|resource| resource.url == url)
                            .map(|template| record_with_kind(template, kind))
                            .or_else(|| record_from_worker_entry(&url, entry, kind))
                    {
                        records.push(template);
                    }
                }
            }
            continue;
        }
        if runtime_count >= MAX_RUNTIME_RESOURCES || total_bytes >= MAX_TOTAL_RUNTIME_RESOURCE_BYTES
        {
            unavailable_entry(
                &mut out.worker,
                &mut out.unavailable,
                &url,
                "the runtime remote resource bound was exceeded".to_owned(),
            );
            continue;
        }
        match remote::fetch(
            &url,
            MAX_RUNTIME_RESOURCE_BYTES,
            remote::RequestMode::NoCors,
        ) {
            Ok(resource) => {
                let bytes = resource.bytes.len() as u64;
                if total_bytes.saturating_add(bytes) > MAX_TOTAL_RUNTIME_RESOURCE_BYTES {
                    unavailable_entry(
                        &mut out.worker,
                        &mut out.unavailable,
                        &url,
                        "the runtime remote resource byte bound was exceeded".to_owned(),
                    );
                    continue;
                }
                runtime_count += 1;
                total_bytes = total_bytes.saturating_add(bytes);
                for kind in other_kinds {
                    if known_pairs.insert((url.clone(), kind)) {
                        records.push(record(&resource, kind));
                    }
                }
                out.worker.insert(url, worker_entry(&resource));
            }
            Err(reason) => unavailable_entry(&mut out.worker, &mut out.unavailable, &url, reason),
        }
    }
    sort_remote_records(&mut records);
    out.records = records;
    out.unavailable.sort();
    out.unavailable.dedup();
    out
}

/// Copy the recorded remote bodies beside the expanded model, verified against their
/// content address, so a renderer can answer the document's remote requests without the
/// network. Returns how many assets are available there.
pub fn materialize_remote_assets(model: &Value, out_path: Option<&Path>) -> usize {
    let Some(destination) = out_path.and_then(Path::parent).map(|parent| {
        if parent.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            parent.to_path_buf()
        }
    }) else {
        return 0;
    };
    let mut available = 0;
    for resource in model
        .get("executedDocument")
        .and_then(|document| document.get("remoteResources"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let (Some(sha256), Some(asset)) = (
            resource.get("sha256").and_then(Value::as_str),
            resource.get("asset").and_then(Value::as_str),
        ) else {
            continue;
        };
        if asset != format!("remote-{sha256}") {
            continue;
        }
        let path = destination.join(asset);
        if fs::read(&path).is_ok_and(|bytes| format!("{:x}", Sha256::digest(&bytes)) == sha256) {
            available += 1;
            continue;
        }
        let Ok(Some(bytes)) = remote::cached_blob(sha256) else {
            continue;
        };
        let written =
            tempfile::NamedTempFile::new_in(&destination)
                .ok()
                .and_then(|mut temporary| {
                    std::io::Write::write_all(&mut temporary, &bytes).ok()?;
                    temporary.persist(&path).ok()
                });
        if written.is_some() {
            available += 1;
        }
    }
    available
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attribute_references_decode_only_url_safe_entities() {
        assert_eq!(
            decode_attribute("css?family=A&amp;display=swap&copy=1&#38;x&#x26;y"),
            "css?family=A&display=swap&copy=1&x&y"
        );
    }

    #[test]
    fn initial_styles_keep_document_order_and_skip_templates() {
        let base = url::Url::parse("https://app.example.test/route").expect("base");
        let styles = initial_styles(
            r#"<!doctype html><html><head>
<link rel="preconnect" href="https://fonts.example.test">
<link rel="stylesheet" href="https://fonts.example.test/css?family=A&amp;display=swap#frag" media="print">
<style>@import url("https://cdn.example.test/x.css");</style>
<template><link rel="stylesheet" href="https://hidden.example.test/y.css"></template>
<link rel="alternate stylesheet" href="/local.css">
</head><body></body></html>"#,
            &base,
        );
        let described: Vec<String> = styles
            .iter()
            .map(|style| match style {
                InitialStyle::Link(url) => format!("link {url}"),
                InitialStyle::Inline(text) => format!("style {}", text.trim()),
            })
            .collect();
        assert_eq!(
            described,
            vec![
                "link https://fonts.example.test/css?family=A&display=swap".to_owned(),
                r#"style @import url("https://cdn.example.test/x.css");"#.to_owned(),
                "link https://app.example.test/local.css".to_owned(),
            ]
        );
    }

    #[test]
    fn sheet_references_resolve_against_the_sheet_and_pick_supported_font_sources() {
        let sheet = url::Url::parse("https://fonts.example.test/css/main.css").expect("sheet");
        let (imports, faces) = sheet_references(
            &sheet,
            r#"@import "more.css";
@font-face { font-family: A; src: local(A), url(a.eot) format("embedded-opentype"), url(../f/a.woff2) format("woff2"), url(https://cdn.example.test/a.ttf); }
@font-face { font-family: B; src: url(data:font/woff2;base64,AA==) format("woff2"); }"#,
        );
        assert_eq!(
            imports.iter().map(url::Url::as_str).collect::<Vec<_>>(),
            vec!["https://fonts.example.test/css/more.css"]
        );
        assert_eq!(
            faces
                .iter()
                .map(|sources| sources.iter().map(url::Url::as_str).collect::<Vec<_>>())
                .collect::<Vec<_>>(),
            vec![vec![
                "https://fonts.example.test/f/a.woff2",
                "https://cdn.example.test/a.ttf"
            ]]
        );
    }

    fn seed_remote(cache: &Path, url: &str, content_type: &str, body: &[u8]) {
        use sha2::{Digest, Sha256};
        let sha256 = format!("{:x}", Sha256::digest(body));
        // The seeded entries are font responses; a font fetch is CORS-mode, so the entry
        // is the response to a request carrying the document origin, keyed as such.
        remote::store(
            cache,
            &remote::RemoteResource {
                url: url.to_owned(),
                final_url: url.to_owned(),
                status: 200,
                content_type: Some(content_type.to_owned()),
                access_control_allow_origin: Some("*".to_owned()),
                request_origin: Some(remote::DOCUMENT_ORIGIN.to_owned()),
                sha256,
                bytes: body.to_vec(),
                fetched_at: "2026-12-08T00:00:00Z".to_owned(),
                replayed: false,
            },
        )
        .expect("seed remote cache");
    }

    static REMOTE_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    struct RemoteEnv {
        cache: Option<std::ffi::OsString>,
        offline: Option<std::ffi::OsString>,
    }

    impl RemoteEnv {
        fn set(cache: &Path) -> Self {
            let prior = Self {
                cache: std::env::var_os("DUI_REMOTE_CACHE"),
                offline: std::env::var_os("DUI_OFFLINE"),
            };
            // SAFETY: tests mutate these process-wide variables only under REMOTE_ENV_LOCK,
            // and RemoteEnv restores them before the guard is released.
            unsafe {
                std::env::set_var("DUI_REMOTE_CACHE", cache);
                std::env::set_var("DUI_OFFLINE", "1");
            }
            prior
        }
    }

    impl Drop for RemoteEnv {
        fn drop(&mut self) {
            // SAFETY: the lock is still held by the test dropping this guard.
            unsafe {
                match &self.cache {
                    Some(value) => std::env::set_var("DUI_REMOTE_CACHE", value),
                    None => std::env::remove_var("DUI_REMOTE_CACHE"),
                }
                match &self.offline {
                    Some(value) => std::env::set_var("DUI_OFFLINE", value),
                    None => std::env::remove_var("DUI_OFFLINE"),
                }
            }
        }
    }

    fn font_fixture(root: &Path) -> (PathBuf, PathBuf) {
        let artifact = root.join("artifact");
        fs::create_dir_all(artifact.join("assets")).expect("assets");
        fs::write(
            artifact.join("index.html"),
            r#"<!doctype html><html><head><link rel="stylesheet" href="/assets/linked.css"><style>
@font-face{font-family:Inline;src:url("https://cdn.example.test/fonts/inline.ttf") format("truetype")}
@font-face{font-family:DocumentLocal;src:url("https://app.example.test/assets/document.ttf")}
</style></head><body></body></html>"#,
        )
        .expect("html");
        fs::write(
            artifact.join("assets/linked.css"),
            r#"@font-face{font-family:LocalOnly;src:url("/assets/local.ttf")}
@font-face{font-family:Linked;src:url("/assets/local.ttf"),url("https://cdn.example.test/fonts/linked.ttf") format("truetype")}"#,
        )
        .expect("css");
        (artifact.join("index.html"), artifact)
    }

    #[test]
    fn same_origin_and_inline_css_remote_fonts_replay_offline_with_provenance() {
        let _lock = REMOTE_ENV_LOCK.lock().expect("remote env lock");
        let dir = tempfile::tempdir().expect("tempdir");
        let cache = dir.path().join("cache");
        let font = [b"\0\x01\0\0".as_slice(), &[7u8; 64]].concat();
        for name in ["linked", "inline"] {
            seed_remote(
                &cache,
                &format!("https://cdn.example.test/fonts/{name}.ttf"),
                "font/ttf",
                &font,
            );
        }
        let (html, artifact) = font_fixture(dir.path());
        let _env = RemoteEnv::set(&cache);
        let intake = read_document_resources(&html, &artifact, "https://app.example.test/");
        assert!(intake.unavailable.is_empty(), "{:?}", intake.unavailable);
        assert_eq!(intake.records.len(), 2, "{:?}", intake.records);
        assert!(
            intake
                .records
                .iter()
                .all(|record| record.kind == sm::RemoteResourceKind::Font)
        );
        for name in ["linked", "inline"] {
            let url = format!("https://cdn.example.test/fonts/{name}.ttf");
            assert!(
                intake.records.iter().any(|record| record.url == url),
                "missing {url}: {:?}",
                intake.records
            );
            assert!(
                intake.font_inputs.iter().any(|record| record.url == url),
                "unbound {url}: {:?}",
                intake.font_inputs
            );
        }
        assert!(
            intake
                .records
                .iter()
                .all(|record| !record.url.contains("local.ttf")
                    && !record.url.contains("document.ttf")),
            "same-origin font URLs are local evidence, not remote fetches: {:?}",
            intake.records
        );
    }

    #[test]
    fn offline_cache_miss_and_ineligible_fonts_keep_their_reasons() {
        let _lock = REMOTE_ENV_LOCK.lock().expect("remote env lock");
        let dir = tempfile::tempdir().expect("tempdir");
        let cache = dir.path().join("cache");
        let ttf = [b"\0\x01\0\0".as_slice(), &[7u8; 64]].concat();
        seed_remote(
            &cache,
            "http://cdn.example.test/fonts/insecure.ttf",
            "font/ttf",
            &ttf,
        );
        seed_remote(
            &cache,
            "https://cdn.example.test/fonts/mismatched.woff2",
            "font/woff2",
            &ttf,
        );
        let artifact = dir.path().join("artifact");
        fs::create_dir_all(&artifact).expect("artifact");
        let html = artifact.join("index.html");
        fs::write(
            &html,
            r#"<!doctype html><html><head><style>
@font-face{font-family:Missing;src:url("https://cdn.example.test/fonts/missing.ttf")}
@font-face{font-family:Insecure;src:url("http://cdn.example.test/fonts/insecure.ttf")}
@font-face{font-family:Mismatched;src:url("https://cdn.example.test/fonts/mismatched.woff2") format("woff2")}
</style></head><body></body></html>"#,
        )
        .expect("html");
        let _env = RemoteEnv::set(&cache);
        let intake = read_document_resources(&html, &artifact, "https://app.example.test/");
        assert!(intake.font_inputs.is_empty(), "{:?}", intake.font_inputs);
        assert_eq!(intake.records.len(), 2, "{:?}", intake.records);
        for (url, reason) in [
            (
                "https://cdn.example.test/fonts/missing.ttf",
                "offline: the remote resource cache has no copy",
            ),
            (
                "http://cdn.example.test/fonts/insecure.ttf",
                "only public HTTPS font resources are materialized",
            ),
            (
                "https://cdn.example.test/fonts/mismatched.woff2",
                "font bytes are empty or do not match their content type",
            ),
        ] {
            assert!(
                intake
                    .unavailable
                    .iter()
                    .any(|message| message == &format!("{url}: {reason}")),
                "missing {url} reason {reason}: {:?}",
                intake.unavailable
            );
        }
    }

    fn runtime_output(entries: Vec<Value>) -> Value {
        json!({"network": {"pending": entries, "answered": [], "failed": []}})
    }

    fn runtime_request(url: &str) -> Value {
        json!({
            "type": "img",
            "url": url,
            "method": "GET",
            "mode": "no-cors",
            "credentials": "include",
            "explicitCredentials": false,
            "headers": [],
            "hasBody": false,
        })
    }

    fn runtime_state(resources: Value) -> Value {
        json!({"environment": {"resources": resources, "remoteResources": {}}})
    }

    fn runtime_record(url: &str, bytes: u64) -> sm::RemoteResource {
        sm::RemoteResource {
            url: url.into(),
            final_url: url.into(),
            kind: sm::RemoteResourceKind::Img,
            content_type: Some("image/png".into()),
            access_control_allow_origin: None,
            request_origin: None,
            sha256: "0".repeat(64),
            bytes,
            fetched_at: "2026-12-09T00:00:00Z".into(),
            asset: format!("remote-{}", "0".repeat(64)),
        }
    }

    #[test]
    fn runtime_request_fact_refusals_are_exact() {
        let base = url::Url::parse("https://app.example/").expect("base");
        let eligible = |entry: &Value| eligible_runtime_request(entry, &base, None);
        assert!(eligible(&runtime_request("https://cdn.example/image.png")).is_some());

        for (name, entry) in [
            (
                "post",
                json!({"type":"img","url":"https://cdn.example/x","method":"POST"}),
            ),
            (
                "body",
                json!({"type":"img","url":"https://cdn.example/x","method":"GET","hasBody":true}),
            ),
            (
                "private header facts",
                json!({"type":"fetch","url":"https://cdn.example/x","hasAuthorHeaders":true}),
            ),
            (
                "invalid header facts",
                json!({"type":"XMLHttpRequest","url":"https://cdn.example/x","hasAuthorHeaders":"false"}),
            ),
            (
                "conflicting header facts",
                json!({"type":"fetch","url":"https://cdn.example/x","hasAuthorHeaders":false,"headers":[{}]}),
            ),
            (
                "embedded credentials",
                runtime_request("https://user:private@cdn.example/x"),
            ),
            ("same origin", runtime_request("https://app.example/x")),
            (
                "explicit credentials include",
                json!({"type":"fetch","url":"https://cdn.example/x","method":"GET","credentials":"include","explicitCredentials":true}),
            ),
            (
                "xhr withCredentials",
                json!({"type":"XMLHttpRequest","url":"https://cdn.example/x","method":"GET","withCredentials":true}),
            ),
            (
                "crossorigin use-credentials",
                json!({"type":"img","url":"https://cdn.example/x","method":"GET","credentials":"include","explicitCredentials":true,"mode":"cors"}),
            ),
            (
                "authorization header",
                json!({"type":"fetch","url":"https://cdn.example/x","method":"GET","headers":[{"name":"Authorization","value":"Bearer x"}]}),
            ),
            (
                "cookie header",
                json!({"type":"fetch","url":"https://cdn.example/x","method":"GET","headers":[{"name":"cookie","value":"a=b"}]}),
            ),
            (
                "author header the fixed replay request does not carry",
                json!({"type":"fetch","url":"https://cdn.example/x","method":"GET","headers":[{"name":"X-Requested-With","value":"XMLHttpRequest"}]}),
            ),
            (
                "safelisted-looking accept header still changes the request shape",
                json!({"type":"XMLHttpRequest","url":"https://cdn.example/x","method":"GET","headers":[{"name":"Accept","value":"application/json"}]}),
            ),
        ] {
            assert!(eligible(&entry).is_none(), "{name} must be ineligible");
        }
    }

    #[test]
    fn declared_runtime_mock_wins_over_remote_intake() {
        let url = "https://cdn.example/data.json";
        let output = runtime_output(vec![json!({
            "type":"fetch","url":url,"method":"GET","mode":"cors","credentials":"same-origin","headers":[],"hasBody":false
        })]);
        let state = runtime_state(json!({url: {"body":"{}","contentType":"application/json"}}));
        let intake = read_runtime_resources(&output, "https://app.example/", &state, &[], &[]);
        assert!(intake.worker.is_empty(), "a declared mock is never fetched");
        assert!(intake.records.is_empty());
    }

    #[test]
    fn private_and_reserved_runtime_addresses_are_refused_before_network() {
        for url in [
            "http://127.0.0.1/image.png",
            "https://10.0.0.2/image.png",
            "https://[::1]/image.png",
            "https://localhost/image.png",
        ] {
            let output = runtime_output(vec![runtime_request(url)]);
            let state = runtime_state(json!({}));
            let intake = read_runtime_resources(&output, "https://app.example/", &state, &[], &[]);
            let reason = intake.worker[url]["reason"].as_str().unwrap_or_default();
            assert!(
                reason.contains("private or reserved") || reason.contains("local resource hosts"),
                "{url}: {reason}"
            );
        }
    }

    #[test]
    fn runtime_resource_count_and_byte_bounds_are_enforced_before_network() {
        let base = "https://app.example/";
        let state = runtime_state(json!({}));
        let url = "https://cdn.example/new.png";
        let output = runtime_output(vec![runtime_request(url)]);

        let many = (0..MAX_RUNTIME_RESOURCES)
            .map(|index| runtime_record(&format!("https://cdn.example/{index}.png"), 1))
            .collect::<Vec<_>>();
        let intake = read_runtime_resources(&output, base, &state, &many, &[]);
        assert!(
            intake.worker[url]["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("bound was exceeded")),
            "{}",
            intake.worker[url]
        );

        let full = vec![runtime_record(
            "https://cdn.example/existing.png",
            MAX_TOTAL_RUNTIME_RESOURCE_BYTES,
        )];
        let intake = read_runtime_resources(&output, base, &state, &full, &[]);
        assert!(
            intake.worker[url]["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("bound was exceeded")),
            "{}",
            intake.worker[url]
        );
    }

    #[test]
    fn runtime_provenance_lists_only_responses_the_execution_consumed() {
        let primary = "https://cdn.example/primary.json";
        let fallback = "https://cdn.example/fallback.json";
        let mut primary_record = runtime_record(primary, 2);
        primary_record.kind = sm::RemoteResourceKind::Fetch;
        primary_record.sha256 = "1".repeat(64);
        let mut fallback_record = runtime_record(fallback, 2);
        fallback_record.kind = sm::RemoteResourceKind::Fetch;
        fallback_record.sha256 = "2".repeat(64);
        let execution = json!({"network": {
            "pending": [],
            "answered": [{"url": primary, "type": "fetch", "source": "remote-resource", "sha256": "1".repeat(64)}],
            "failed": []
        }});
        let records =
            records_read_by_execution(&[primary_record, fallback_record], &execution, &[]);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].url, primary);
    }

    fn seed_remote_stylesheet(cache: &Path, url: &str, content_type: Option<&str>, body: &[u8]) {
        use sha2::{Digest, Sha256};
        let sha256 = format!("{:x}", Sha256::digest(body));
        remote::store(
            cache,
            &remote::RemoteResource {
                url: url.to_owned(),
                final_url: url.to_owned(),
                status: 200,
                content_type: content_type.map(str::to_owned),
                access_control_allow_origin: Some("*".to_owned()),
                request_origin: None,
                sha256,
                bytes: body.to_vec(),
                fetched_at: "2026-12-08T00:00:00Z".to_owned(),
                replayed: false,
            },
        )
        .expect("seed remote stylesheet");
    }

    #[test]
    fn remote_stylesheets_distinguish_untyped_from_declared_non_css_refusal() {
        let _lock = REMOTE_ENV_LOCK.lock().expect("remote env lock");
        let dir = tempfile::tempdir().expect("tempdir");
        let cache = dir.path().join("cache");
        let artifact = dir.path().join("artifact");
        fs::create_dir_all(&artifact).expect("artifact");
        let cases = [
            ("https://cdn.example.test/absent.css", None, false),
            ("https://cdn.example.test/empty.css", Some(""), false),
            (
                "https://cdn.example.test/unknown.css",
                Some("application/x-unknown-content-type"),
                false,
            ),
            (
                "https://cdn.example.test/plain.css",
                Some("text/plain"),
                true,
            ),
        ];
        for (url, content_type, _) in cases {
            seed_remote_stylesheet(&cache, url, content_type, b".target { font-size: 31px; }");
        }
        let links: String = cases
            .iter()
            .map(|(url, _, _)| format!(r#"<link rel="stylesheet" href="{url}">"#))
            .collect();
        let html = artifact.join("index.html");
        fs::write(
            &html,
            format!("<!doctype html><html><head>{links}</head><body></body></html>"),
        )
        .expect("html");
        let _env = RemoteEnv::set(&cache);
        let intake = read_document_resources(&html, &artifact, "https://app.example.test/");
        assert!(intake.unavailable.is_empty(), "{:?}", intake.unavailable);
        assert_eq!(intake.records.len(), cases.len());
        for (url, content_type, expected_refused) in cases {
            let entry = &intake.worker[url];
            assert_eq!(entry["status"], "fetched", "{url}: {entry}");
            assert_eq!(entry["body"], "", "{url}: {entry}");
            assert_eq!(
                entry["stylesheetRefused"].as_bool(),
                Some(expected_refused),
                "{url}: {entry}"
            );
            assert_eq!(
                entry["contentType"].as_str(),
                content_type,
                "{url}: {entry}"
            );
        }
    }
}
