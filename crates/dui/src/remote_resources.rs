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
mod document;
mod document_cache;
mod held;
mod intake;
mod runtime;
#[cfg(test)]
mod tests;

use dui_built_css::remote;
use dui_core::source_model as sm;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) use document::read_cached_document;
pub use document::read_document_resources;
pub(crate) use document_cache::CacheReads;
pub use held::{OutsideFile, held_outside_files, outside_files_read};
pub use intake::exceeds_bounds;
pub use runtime::{read_runtime_resources, records_read_by_execution};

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

impl RemoteDocumentResources {
    fn sorted(mut self) -> Self {
        self.unavailable.sort();
        self.unavailable.dedup();
        self
    }
}

fn unavailable_entry(reason: &str) -> Value {
    json!({"status": "unavailable", "reason": reason})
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

fn cross_origin(url: &url::Url, base: &url::Url) -> bool {
    matches!(url.scheme(), "http" | "https") && url.origin() != base.origin()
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

pub fn sort_remote_records(records: &mut Vec<sm::RemoteResource>) {
    records.sort_by(|left, right| {
        left.url
            .cmp(&right.url)
            .then_with(|| left.kind.cmp(&right.kind))
            .then_with(|| left.sha256.cmp(&right.sha256))
    });
    records.dedup_by(|left, right| left.url == right.url && left.kind == right.kind);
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
