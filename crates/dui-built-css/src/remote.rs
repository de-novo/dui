//! Bounded intake of the remote stylesheets and font files a browser loads for a page.
//!
//! This is imperative shell code: it owns the network, the clock and the cache directory.
//! Callers pass the resulting bytes on as data; nothing here decides what a page means.
//!
//! Policy (one fixed request shape per mode, the same for every caller):
//! - HTTP(S) `GET` only, with no cookies, no `Referer`, no credentials in the URL, no proxy,
//!   and no content encoding;
//! - a stylesheet or font is asked for under the name of a browser, because the answer depends
//!   on it, and a picture under the name of dui. A server that refuses that name is not asked
//!   again under the other;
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

mod network;
mod stylesheet;
#[cfg(test)]
mod tests;
mod together;

pub use dui_remote_cache::{
    DOCUMENT_ORIGIN, MAX_CACHE_BYTES, MAX_IMAGE_BYTES, RemoteResource, RequestMode, cache_root,
    cached, cached_blob, held, holds_blob, mime_essence, normalize_url, offline, public_ip,
    set_offline, store, store_blob, stylesheet_content_type_refused,
};
pub use stylesheet::{FetchedStylesheet, StylesheetIntake, fetch_stylesheet};
pub use together::{MAX_AT_ONCE, MAX_AT_ONCE_PER_HOST, Wanted, fetch_all};

use dui_core::source_model::PICTURE_USER_AGENT;
use dui_remote_cache::{check_url_policy, sha256_hex};
use network::fetch_network;

/// The user agent of [`AskAs::Browser`]. Font services choose the stylesheet body (and the font
/// formats it names) from the user agent, so this is the desktop browser dui is compared with.
pub const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
/// The name under which a request is sent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AskAs {
    /// [`USER_AGENT`], for stylesheets, fonts and what a script asks for.
    Browser,
    /// [`PICTURE_USER_AGENT`], for pictures.
    Dui,
}

impl AskAs {
    fn user_agent(self) -> &'static str {
        match self {
            AskAs::Browser => USER_AGENT,
            AskAs::Dui => PICTURE_USER_AGENT,
        }
    }
}

/// Upper bound for one stylesheet body.
pub const MAX_STYLESHEET_BYTES: u64 = 1024 * 1024;
/// Upper bound for one font file.
pub const MAX_FONT_BYTES: u64 = 4 * 1024 * 1024;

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

/// Fetch one stylesheet or font under the fixed policy in one fetch mode, replaying the
/// cache first. The error is a reason a caller can show; it never carries body content.
pub fn fetch(raw_url: &str, max_bytes: u64, mode: RequestMode) -> Result<RemoteResource, String> {
    resolve(raw_url, max_bytes, mode, AskAs::Browser, offline())
}

/// The same for a picture, under the name of dui.
pub fn fetch_picture(raw_url: &str, max_bytes: u64) -> Result<RemoteResource, String> {
    let mode = RequestMode::NoCors;
    resolve(raw_url, max_bytes, mode, AskAs::Dui, offline())
}

/// Use the same URL, mode, integrity and byte checks as an offline fetch, even
/// when other work in this process is allowed to fill the cache.
pub fn replay_cached(
    raw_url: &str,
    max_bytes: u64,
    mode: RequestMode,
) -> Result<RemoteResource, String> {
    // Nothing is sent, so the name does not matter.
    resolve(raw_url, max_bytes, mode, AskAs::Browser, true)
}

fn resolve(
    raw_url: &str,
    max_bytes: u64,
    mode: RequestMode,
    name: AskAs,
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
    let resource = fetch_network(&url, max_bytes, mode, name)?;
    if let Some(root) = root.as_deref() {
        // A cache that cannot be written loses reproducibility, not this run's content.
        if let Ok(kept) = store(root, &resource) {
            return Ok(kept);
        }
    }
    Ok(resource)
}
