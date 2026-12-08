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
    /// finalUrl, sha256}` for a stylesheet, or `{status: "unavailable", reason}`.
    pub worker: Map<String, Value>,
    /// Provenance of every response read, sorted by URL.
    pub records: Vec<sm::RemoteResource>,
    /// `url: reason` for every resource that could not be read.
    pub unavailable: Vec<String>,
}

impl RemoteDocumentResources {
    pub fn is_empty(&self) -> bool {
        self.worker.is_empty() && self.records.is_empty() && self.unavailable.is_empty()
    }
}

/// Decode the character references an attribute value may carry. Only the references a URL
/// can contain are decoded; anything else stays literal, so a mismatch leaves the resource
/// unread rather than misread.
fn decode_attribute(raw: &str) -> String {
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
                .filter(|(_, format)| {
                    // A browser tries the first source whose format it supports.
                    format.as_deref().is_none_or(|format| {
                        matches!(
                            format.to_ascii_lowercase().as_str(),
                            "woff2" | "woff" | "truetype" | "opentype" | "ttf" | "otf"
                        )
                    })
                })
                .filter_map(|(url, _)| url)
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

fn record(resource: &remote::RemoteResource, kind: sm::RemoteResourceKind) -> sm::RemoteResource {
    sm::RemoteResource {
        url: resource.url.clone(),
        final_url: resource.final_url.clone(),
        kind,
        content_type: resource.content_type.clone(),
        access_control_allow_origin: resource.access_control_allow_origin.clone(),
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
    let mut enqueue_imports = |sheet_url: &url::Url, css: &str, queue: &mut VecDeque<_>| {
        for import in sheet_references(sheet_url, css).0 {
            if cross_origin(&import, &base) {
                queue.push_back((import, 1));
            }
        }
    };
    for style in initial_styles(&source, &base) {
        match style {
            InitialStyle::Link(url) if cross_origin(&url, &base) => queue.push_back((url, 0)),
            InitialStyle::Link(url) => {
                if let Some(file) = served_file(artifact_root, &url)
                    && let Ok(css) = fs::read_to_string(file)
                {
                    enqueue_imports(&url, &css, &mut queue);
                }
            }
            InitialStyle::Inline(css) if !css.is_empty() => {
                enqueue_imports(&base, &css, &mut queue);
            }
            InitialStyle::Inline(_) => {}
        }
    }
    let mut seen = BTreeSet::new();
    let mut fonts = Vec::<Vec<url::Url>>::new();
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
        let resource = match remote::fetch(&key, remote::MAX_STYLESHEET_BYTES) {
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
            match remote::fetch(&key, remote::MAX_FONT_BYTES) {
                Ok(resource) => {
                    font_count += 1;
                    font_bytes = font_bytes.saturating_add(resource.bytes.len() as u64);
                    records.insert(key, record(&resource, sm::RemoteResourceKind::Font));
                    continue 'faces;
                }
                Err(reason) => reasons.push(format!("{key}: {reason}")),
            }
        }
        out.unavailable.extend(reasons);
    }
    out.records = records.into_values().collect();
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
        let written = tempfile::NamedTempFile::new_in(&destination)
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
            imports
                .iter()
                .map(url::Url::as_str)
                .collect::<Vec<_>>(),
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
}
