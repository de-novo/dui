//! The cache of what dui read from other sites, without any means to ask them for more.
//!
//! `dui-built-css::remote` fetches and fills it. A program that only shows a saved run, such as
//! the desktop window, reads it through this crate and links no network client.

#![deny(clippy::wildcard_enum_match_arm)]

mod cache;
mod policy;

pub use cache::{MAX_CACHE_BYTES, cache_root, cached, cached_blob, holds_blob, store, store_blob};
pub use policy::{check_url_policy, public_ip};

use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, Ordering};

/// The fixed synthetic document origin every CORS-mode request carries in its `Origin`
/// header. This is the origin dui's browserless runtime executes documents under
/// (`https://dui.local`, see `dui-render-browserless`); the real page origin is not known
/// to dui, so no other value would be more honest, and only an
/// `Access-Control-Allow-Origin: *` response is origin-independent proof that a browser
/// loads the resource.
pub const DOCUMENT_ORIGIN: &str = "https://dui.local";

/// The most bytes of an image that dui keeps.
pub const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;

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

/// Normalize a URL the way the cache keys it: absolute, HTTP(S), fragment removed.
pub fn normalize_url(raw: &str) -> Result<String, String> {
    let mut url = url::Url::parse(raw).map_err(|error| format!("{raw}: {error}"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(format!("{raw}: only http and https resources are fetched"));
    }
    url.set_fragment(None);
    Ok(url.to_string())
}

/// The digest that names a body in the cache.
pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// The response for `raw_url` that the cache already holds, for a caller that asks the network for
/// nothing.
pub fn held(raw_url: &str, max_bytes: u64, mode: RequestMode) -> Option<RemoteResource> {
    let url = normalize_url(raw_url).ok()?;
    check_url_policy(&url::Url::parse(&url).ok()?).ok()?;
    cached(cache_root()?.as_path(), &url, mode).filter(|hit| hit.bytes.len() as u64 <= max_bytes)
}

/// The bytes of an image of another site that the cache already holds.
pub fn held_image(url: &str) -> Option<Vec<u8>> {
    held(url, MAX_IMAGE_BYTES, RequestMode::NoCors).map(|image| image.bytes)
}
