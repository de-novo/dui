//! Bounded intake of the remote stylesheets and font files a browser loads for a page.
//!
//! This is imperative shell code: it owns the network, the clock and the cache directory.
//! Callers pass the resulting bytes on as data; nothing here decides what a page means.
//!
//! Policy (one fixed request shape per mode, the same for every caller):
//! - HTTP(S) `GET` only, with a fixed browser user agent, no cookies, no credentials in the
//!   URL, no proxy, and no content encoding;
//! - every hop (at most three redirects) must name a public host: literal private, loopback,
//!   link-local or reserved addresses and names that resolve to them are refused;
//! - a per-request byte bound chosen by the caller and a global time bound;
//! - the caller's fetch mode decides the `Origin` header, after the Fetch standard: a
//!   `no-cors` request (stylesheets, images) sends none, exactly like a browser, while a
//!   `cors` request (font files, after CSS Fonts 4 font fetching requirements) carries the
//!   fixed synthetic document origin [`DOCUMENT_ORIGIN`]. Because the real page origin is
//!   not known to dui, that fixed origin is the only honest choice, and exactly the
//!   origin-independent `Access-Control-Allow-Origin: *` response proves a browser would
//!   load the resource for whatever page references it. Servers that vary their response
//!   on `Origin` (common for object-store CDNs) answer the two modes differently, so the
//!   cache keys them separately.
//!
//! Every successful response is stored content-addressed in the cache with its provenance
//! (URL, final URL, status, content type, `Access-Control-Allow-Origin`, the request origin
//! when the fetch was CORS-mode, `sha256` and fetch time), keyed by URL and fetch mode. A
//! later request for the same URL in the same mode replays that entry instead of using the
//! network, so a run is reproducible; a changed upstream body shows up as a different hash
//! only after the entry is removed. Failures are never cached. Offline mode (`set_offline`)
//! replays the cache only.

mod cache;
mod network;
mod stylesheet;
#[cfg(test)]
mod tests;
mod together;

pub use cache::{MAX_CACHE_BYTES, cache_root, cached, cached_blob, holds_blob, store, store_blob};
pub use network::public_ip;
pub use stylesheet::{FetchedStylesheet, StylesheetIntake, fetch_stylesheet};
pub use together::{MAX_AT_ONCE, MAX_AT_ONCE_PER_HOST, Wanted, fetch_all};

use network::{check_url_policy, fetch_network};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, Ordering};

/// The user agent every remote request sends. Font services choose the stylesheet body (and
/// the font formats it names) from the user agent, so this is the desktop browser dui is
/// compared with.
pub const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
/// The fixed synthetic document origin every CORS-mode request carries in its `Origin`
/// header. This is the origin dui's browserless runtime executes documents under
/// (`https://dui.local`, see `dui-render-browserless`); the real page origin is not known
/// to dui, so no other value would be more honest, and only an
/// `Access-Control-Allow-Origin: *` response is origin-independent proof that a browser
/// loads the resource.
pub const DOCUMENT_ORIGIN: &str = "https://dui.local";
/// Upper bound for one stylesheet body.
pub const MAX_STYLESHEET_BYTES: u64 = 1024 * 1024;
/// Upper bound for one font file.
pub const MAX_FONT_BYTES: u64 = 4 * 1024 * 1024;

static OFFLINE: AtomicBool = AtomicBool::new(false);

/// Replay-only mode: a URL without a cache entry is unavailable, and no request is sent.
pub fn set_offline(offline: bool) {
    OFFLINE.store(offline, Ordering::SeqCst);
}

/// True under `--offline` or when `DUI_OFFLINE` is set to a value other than `0`.
pub fn offline() -> bool {
    OFFLINE.load(Ordering::SeqCst)
        || std::env::var_os("DUI_OFFLINE").is_some_and(|value| !value.is_empty() && value != "0")
}

/// The fetch mode of one request, after the Fetch standard's request mode. The mode
/// decides whether the request carries an `Origin` header, and the cache keys the two
/// modes separately because servers may vary their response on `Origin`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestMode {
    /// `no-cors`: stylesheets, images and other subresources a browser fetches without
    /// CORS. No `Origin` header is sent.
    NoCors,
    /// `cors`: font files and other CORS-mode fetches (CSS Fonts 4 font fetching
    /// requirements). The request carries [`DOCUMENT_ORIGIN`] in an `Origin` header.
    Cors,
}

impl RequestMode {
    /// The cache-key infix keeping the two modes' entries apart. `no-cors` keeps the
    /// original key shape so entries written before modes existed still replay for the
    /// requests they were fetched with; those entries never satisfy a `cors` request.
    fn key_infix(self) -> &'static str {
        match self {
            RequestMode::NoCors => "",
            RequestMode::Cors => "cors\n",
        }
    }
}

/// One remote response body with its provenance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemoteResource {
    /// The requested URL (absolute, without fragment).
    pub url: String,
    /// The URL that answered after redirects.
    pub final_url: String,
    pub status: u16,
    /// The `Content-Type` header, verbatim, when the server sent one.
    pub content_type: Option<String>,
    /// The `Access-Control-Allow-Origin` header, verbatim, when the server sent one. A
    /// browser loads a cross-origin font only when this allows the page's origin.
    pub access_control_allow_origin: Option<String>,
    /// The origin the request carried in its `Origin` header: [`DOCUMENT_ORIGIN`] for a
    /// CORS-mode fetch, absent for a `no-cors` fetch. Recorded because servers may vary
    /// their response on it.
    pub request_origin: Option<String>,
    pub sha256: String,
    pub bytes: Vec<u8>,
    /// RFC 3339 UTC time of the network fetch that produced the cache entry.
    pub fetched_at: String,
    /// True when the bytes came from the cache rather than from the network in this call.
    pub replayed: bool,
}

impl RemoteResource {
    /// The MIME type essence (`type/subtype`, lowercase) of the recorded content type.
    pub fn mime_essence(&self) -> Option<String> {
        self.content_type.as_deref().map(mime_essence)
    }

    /// True only when a browser certainly refuses this cross-origin response as a
    /// stylesheet: the server sent a `Content-Type` whose essence is not `text/css`.
    /// Chrome's stylesheet MIME check still applies a response with no or an empty
    /// `Content-Type`, and one labelled `application/x-unknown-content-type`, so those
    /// are not a proven refusal; their rules stay unknown.
    pub fn stylesheet_refused(&self) -> bool {
        stylesheet_content_type_refused(self.content_type.as_deref())
    }
}

/// Convert intake provenance into the source-model remote-resource shape. The stylesheet
/// bytes stay content-addressed; `asset` names the copy a shell may publish beside a model.
pub fn model_resource(
    resource: &RemoteResource,
    kind: dui_core::source_model::RemoteResourceKind,
) -> dui_core::source_model::RemoteResource {
    dui_core::source_model::RemoteResource {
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

/// `type/subtype` of a `Content-Type` value, lowercase, without parameters.
pub fn mime_essence(content_type: &str) -> String {
    content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
}

/// True only when a browser certainly refuses a cross-origin response with this
/// `Content-Type` header as a stylesheet: the server sent a `Content-Type` whose
/// essence is not `text/css`. Chrome's stylesheet MIME check still applies a response
/// with no or an empty `Content-Type`, and one labelled
/// `application/x-unknown-content-type`, so those are not a proven refusal; their
/// rules stay unknown.
pub fn stylesheet_content_type_refused(content_type: Option<&str>) -> bool {
    content_type.map(mime_essence).is_some_and(|essence| {
        !(essence.is_empty()
            || essence == "text/css"
            || essence == "application/x-unknown-content-type")
    })
}

/// Human-readable `Content-Type` label for stylesheet diagnostics and unknown reasons.
pub fn describe_content_type(content_type: Option<&str>) -> &str {
    match content_type.map(str::trim) {
        None => "no content type",
        Some("") => "empty content type",
        Some(value) => value,
    }
}

/// The font asset extension and CSS format hint a response content type proves.
pub fn font_container(content_type: Option<&str>) -> Option<(&'static str, &'static str)> {
    match content_type.map(mime_essence).as_deref() {
        Some("font/ttf") => Some(("ttf", "truetype")),
        Some("font/otf") => Some(("otf", "opentype")),
        Some("font/woff") => Some(("woff", "woff")),
        Some("font/woff2") => Some(("woff2", "woff2")),
        _ => None,
    }
}

/// Normalize a URL the way the cache keys it: absolute, HTTP(S), fragment removed.
pub fn normalize_url(raw: &str) -> Result<String, String> {
    let mut url = url::Url::parse(raw).map_err(|error| format!("{raw}: {error}"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(format!("{raw}: only http and https resources are fetched"));
    }
    url.set_fragment(None);
    Ok(url.to_string())
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// The response for `raw_url` that the cache already holds, for a caller that asks the network for
/// nothing.
pub fn held(raw_url: &str, max_bytes: u64, mode: RequestMode) -> Option<RemoteResource> {
    let url = normalize_url(raw_url).ok()?;
    check_url_policy(&url::Url::parse(&url).ok()?).ok()?;
    cached(cache_root()?.as_path(), &url, mode).filter(|hit| hit.bytes.len() as u64 <= max_bytes)
}

/// Fetch one remote resource under the fixed policy in one fetch mode, replaying the
/// cache first. The error is a reason a caller can show; it never carries body content.
pub fn fetch(raw_url: &str, max_bytes: u64, mode: RequestMode) -> Result<RemoteResource, String> {
    resolve(raw_url, max_bytes, mode, offline())
}

/// Use the same URL, mode, integrity and byte checks as an offline fetch, even
/// when other work in this process is allowed to fill the cache.
pub fn replay_cached(
    raw_url: &str,
    max_bytes: u64,
    mode: RequestMode,
) -> Result<RemoteResource, String> {
    resolve(raw_url, max_bytes, mode, true)
}

fn resolve(
    raw_url: &str,
    max_bytes: u64,
    mode: RequestMode,
    cache_only: bool,
) -> Result<RemoteResource, String> {
    let url = normalize_url(raw_url)?;
    let parsed = url::Url::parse(&url).map_err(|error| error.to_string())?;
    check_url_policy(&parsed)?;
    let root = cache_root();
    if let Some(root) = root.as_deref()
        && let Some(hit) = cached(root, &url, mode)
    {
        if hit.bytes.len() as u64 > max_bytes {
            return Err("cached response exceeds its byte bound".into());
        }
        return Ok(hit);
    }
    if cache_only {
        return Err("offline: the remote resource cache has no copy".into());
    }
    let resource = fetch_network(&url, max_bytes, mode)?;
    if let Some(root) = root.as_deref() {
        // A cache that cannot be written loses reproducibility, not this run's content.
        if let Ok(kept) = store(root, &resource) {
            return Ok(kept);
        }
    }
    Ok(resource)
}
