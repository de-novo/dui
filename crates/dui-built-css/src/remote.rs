//! Bounded intake of the remote stylesheets and font files a browser loads for a page.
//!
//! This is imperative shell code: it owns the network, the clock and the cache directory.
//! Callers pass the resulting bytes on as data; nothing here decides what a page means.
//!
//! Policy (one fixed request shape, the same for every caller):
//! - HTTP(S) `GET` only, with a fixed browser user agent, no cookies, no credentials in the
//!   URL, no proxy, and no content encoding;
//! - every hop (at most three redirects) must name a public host: literal private, loopback,
//!   link-local or reserved addresses and names that resolve to them are refused;
//! - a per-request byte bound chosen by the caller and a global time bound.
//!
//! Every successful response is stored content-addressed in the cache with its provenance
//! (URL, final URL, status, content type, `sha256` and fetch time). A later request for the
//! same URL replays that entry instead of using the network, so a run is reproducible; a
//! changed upstream body shows up as a different hash only after the entry is removed.
//! Failures are never cached. Offline mode (`set_offline`) replays the cache only.
use sha2::{Digest, Sha256};
use std::{
    fs,
    net::ToSocketAddrs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// The user agent every remote request sends. Font services choose the stylesheet body (and
/// the font formats it names) from the user agent, so this is the desktop browser dui is
/// compared with.
pub const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
/// Upper bound for one stylesheet body.
pub const MAX_STYLESHEET_BYTES: u64 = 1024 * 1024;
/// Upper bound for one font file.
pub const MAX_FONT_BYTES: u64 = 4 * 1024 * 1024;
/// Upper bound for the whole cache directory's blobs. A full cache stores nothing more; the
/// fetched bytes are still returned to the caller.
pub const MAX_CACHE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_REDIRECTS: usize = 3;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(12);
const ENTRY_VERSION: u64 = 1;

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
        self.mime_essence().is_some_and(|essence| {
            !(essence.is_empty()
                || essence == "text/css"
                || essence == "application/x-unknown-content-type")
        })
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

/// The cache directory: `$DUI_REMOTE_CACHE`, or `~/.dui/cache/remote-resources/v1`.
pub fn cache_root() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("DUI_REMOTE_CACHE") {
        return (!path.is_empty()).then_some(PathBuf::from(path));
    }
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .or_else(|| std::env::var_os("USERPROFILE").filter(|value| !value.is_empty()))
        .map(|home| PathBuf::from(home).join(".dui/cache/remote-resources/v1"))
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

fn entry_key(url: &str) -> String {
    sha256_hex(format!("remote-resource-v1\n{url}").as_bytes())
}

fn valid_digest(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Read the cached response for `url` (already normalized). A missing, unreadable or
/// hash-mismatched entry is a miss.
pub fn cached(root: &Path, url: &str) -> Option<RemoteResource> {
    let entry = fs::read(
        root.join("entries")
            .join(format!("{}.json", entry_key(url))),
    )
    .ok()?;
    let entry: serde_json::Value = serde_json::from_slice(&entry).ok()?;
    if entry.get("version").and_then(serde_json::Value::as_u64) != Some(ENTRY_VERSION)
        || entry.get("url").and_then(serde_json::Value::as_str) != Some(url)
    {
        return None;
    }
    let sha256 = entry.get("sha256")?.as_str()?.to_owned();
    if !valid_digest(&sha256) {
        return None;
    }
    let bytes = fs::read(root.join("blobs").join(&sha256)).ok()?;
    if sha256_hex(&bytes) != sha256 {
        return None;
    }
    let text = |key: &str| {
        entry
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    Some(RemoteResource {
        url: url.to_owned(),
        final_url: text("finalUrl").unwrap_or_else(|| url.to_owned()),
        status: entry
            .get("status")
            .and_then(serde_json::Value::as_u64)
            .and_then(|status| u16::try_from(status).ok())
            .unwrap_or(200),
        content_type: text("contentType"),
        access_control_allow_origin: text("accessControlAllowOrigin"),
        sha256,
        bytes,
        fetched_at: text("fetchedAt").unwrap_or_default(),
        replayed: true,
    })
}

/// The cached blob with this content address, verified. `Ok(None)` when it is absent.
pub fn cached_blob(sha256: &str) -> Result<Option<Vec<u8>>, String> {
    if !valid_digest(sha256) {
        return Err("invalid sha256".into());
    }
    let Some(root) = cache_root() else {
        return Ok(None);
    };
    match fs::read(root.join("blobs").join(sha256)) {
        Ok(bytes) if sha256_hex(&bytes) == sha256 => Ok(Some(bytes)),
        Ok(_) => Err("cached bytes do not match their content address".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

fn blobs_size(root: &Path) -> u64 {
    fs::read_dir(root.join("blobs"))
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| entry.metadata().ok())
                .filter(|meta| meta.is_file())
                .map(|meta| meta.len())
                .sum()
        })
        .unwrap_or(0)
}

/// Whether two responses for one URL are the same response: same body, final URL, status and
/// the headers dui records. Only the fetch time may differ.
fn same_response(left: &RemoteResource, right: &RemoteResource) -> bool {
    left.url == right.url
        && left.sha256 == right.sha256
        && left.final_url == right.final_url
        && left.status == right.status
        && left.content_type == right.content_type
        && left.access_control_allow_origin == right.access_control_allow_origin
}

/// Store a response and its provenance. The blob is content-addressed; the entry names it.
///
/// The first stored entry for a URL wins while the response stays the same: a later or
/// concurrent fetch of the same response keeps that entry, so every run that saw these bytes
/// reports the same provenance. A different response replaces the entry, and the new hash
/// shows in the evidence. Returns the entry the cache now holds for this response.
pub fn store(root: &Path, resource: &RemoteResource) -> Result<RemoteResource, String> {
    if sha256_hex(&resource.bytes) != resource.sha256 {
        return Err("resource bytes do not match their sha256".into());
    }
    fs::create_dir_all(root.join("blobs"))
        .and_then(|_| fs::create_dir_all(root.join("entries")))
        .map_err(|error| error.to_string())?;
    let blob = root.join("blobs").join(&resource.sha256);
    if !blob.exists() {
        if blobs_size(root).saturating_add(resource.bytes.len() as u64) > MAX_CACHE_BYTES {
            return Err("the remote resource cache is full".into());
        }
        let temporary =
            root.join("blobs")
                .join(format!(".{}-{}.tmp", resource.sha256, std::process::id()));
        fs::write(&temporary, &resource.bytes).map_err(|error| error.to_string())?;
        fs::rename(&temporary, &blob).map_err(|error| error.to_string())?;
    }
    let entry = serde_json::json!({
        "version": ENTRY_VERSION,
        "url": resource.url,
        "finalUrl": resource.final_url,
        "status": resource.status,
        "contentType": resource.content_type,
        "accessControlAllowOrigin": resource.access_control_allow_origin,
        "sha256": resource.sha256,
        "bytes": resource.bytes.len(),
        "fetchedAt": resource.fetched_at,
    });
    let path = root
        .join("entries")
        .join(format!("{}.json", entry_key(&resource.url)));
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(
        &temporary,
        serde_json::to_vec_pretty(&entry).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    // A hard link creates the entry only if none exists yet, atomically.
    if fs::hard_link(&temporary, &path).is_ok() {
        let _ = fs::remove_file(&temporary);
        return Ok(resource.clone());
    }
    if let Some(existing) =
        cached(root, &resource.url).filter(|existing| same_response(existing, resource))
    {
        let _ = fs::remove_file(&temporary);
        return Ok(RemoteResource {
            replayed: resource.replayed,
            ..existing
        });
    }
    fs::rename(&temporary, &path).map_err(|error| error.to_string())?;
    Ok(resource.clone())
}

/// Whether an address is publicly routable. Private, loopback, link-local, documentation,
/// benchmarking, multicast and reserved ranges are not.
pub fn public_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(ip) => {
            let o = ip.octets();
            !(o[0] == 0
                || o[0] == 10
                || o[0] == 127
                || (o[0] == 100 && (64..=127).contains(&o[1]))
                || (o[0] == 169 && o[1] == 254)
                || (o[0] == 172 && (16..=31).contains(&o[1]))
                || (o[0] == 192 && o[1] == 168)
                || (o[0] == 192 && o[1] == 0)
                || (o[0] == 198 && (o[1] == 51 || o[1] == 18 || o[1] == 19))
                || (o[0] == 203 && o[1] == 0 && o[2] == 113)
                || o[0] >= 224)
        }
        std::net::IpAddr::V6(ip) => {
            if let Some(mapped) = ip.to_ipv4_mapped() {
                return public_ip(std::net::IpAddr::V4(mapped));
            }
            let s = ip.segments();
            !(ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00
                || (s[0] & 0xffc0) == 0xfe80
                || (s[0] == 0x2001 && s[1] == 0x0db8))
        }
    }
}

fn check_url_policy(url: &url::Url) -> Result<(), String> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err("only http and https resources are fetched".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("resource URLs must not carry credentials".into());
    }
    match url.host() {
        None => Err("resource URL has no host".into()),
        Some(url::Host::Ipv4(ip)) if !public_ip(ip.into()) => {
            Err("private or reserved resource addresses are not fetched".into())
        }
        Some(url::Host::Ipv6(ip)) if !public_ip(ip.into()) => {
            Err("private or reserved resource addresses are not fetched".into())
        }
        Some(url::Host::Domain(host)) => {
            let host = host.trim_end_matches('.').to_ascii_lowercase();
            if host == "localhost"
                || host.ends_with(".localhost")
                || host.ends_with(".local")
                || host.ends_with(".internal")
                || !host.contains('.')
            {
                return Err("local resource hosts are not fetched".into());
            }
            Ok(())
        }
        Some(url::Host::Ipv4(_) | url::Host::Ipv6(_)) => Ok(()),
    }
}

fn check_public_dns(url: &url::Url) -> Result<(), String> {
    let Some(url::Host::Domain(host)) = url.host() else {
        return Ok(());
    };
    let port = url.port_or_known_default().unwrap_or(443);
    let addresses: Vec<_> = (host, port)
        .to_socket_addrs()
        .map_err(|error| format!("host cannot be resolved: {error}"))?
        .collect();
    if addresses.is_empty() || addresses.iter().any(|address| !public_ip(address.ip())) {
        return Err("host does not resolve only to public addresses".into());
    }
    Ok(())
}

/// RFC 3339 UTC timestamp for a Unix time in seconds.
fn rfc3339(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    // Civil date from days since 1970-01-01 (proleptic Gregorian calendar).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        (rest % 3_600) / 60,
        rest % 60
    )
}

fn header(response: &ureq::http::Response<ureq::Body>, name: &str) -> Option<String> {
    response
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

fn fetch_network(url: &str, max_bytes: u64) -> Result<RemoteResource, String> {
    let mut current = url::Url::parse(url).map_err(|error| error.to_string())?;
    let config = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .https_only(false)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(REQUEST_TIMEOUT))
        .user_agent(USER_AGENT)
        .accept_encoding("")
        .proxy(None)
        .build();
    let agent: ureq::Agent = config.into();
    for redirects in 0..=MAX_REDIRECTS {
        check_url_policy(&current)?;
        check_public_dns(&current)?;
        let mut response = agent
            .get(current.as_str())
            .call()
            .map_err(|error| format!("request failed: {error}"))?;
        let status = response.status().as_u16();
        if (300..400).contains(&status) {
            if redirects == MAX_REDIRECTS {
                return Err("redirects exceed the bound".into());
            }
            let location =
                header(&response, "location").ok_or("redirect response has no location")?;
            current = current
                .join(&location)
                .map_err(|error| format!("redirect location is invalid: {error}"))?;
            current.set_fragment(None);
            continue;
        }
        if !(200..300).contains(&status) {
            return Err(format!("HTTP {status}"));
        }
        let content_type = header(&response, "content-type");
        let access_control_allow_origin = header(&response, "access-control-allow-origin");
        let bytes = response
            .body_mut()
            .with_config()
            .limit(max_bytes)
            .read_to_vec()
            .map_err(|error| format!("bounded download failed: {error}"))?;
        if bytes.len() as u64 > max_bytes {
            return Err("response exceeds its byte bound".into());
        }
        let fetched_at = rfc3339(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_secs())
                .unwrap_or_default(),
        );
        return Ok(RemoteResource {
            url: url.to_owned(),
            final_url: current.to_string(),
            status,
            content_type,
            access_control_allow_origin,
            sha256: sha256_hex(&bytes),
            bytes,
            fetched_at,
            replayed: false,
        });
    }
    Err("redirects exceed the bound".into())
}

/// Fetch one remote resource under the fixed policy, replaying the cache first. The error is
/// a reason a caller can show; it never carries body content.
pub fn fetch(raw_url: &str, max_bytes: u64) -> Result<RemoteResource, String> {
    let url = normalize_url(raw_url)?;
    let parsed = url::Url::parse(&url).map_err(|error| error.to_string())?;
    check_url_policy(&parsed)?;
    let root = cache_root();
    if let Some(root) = root.as_deref()
        && let Some(hit) = cached(root, &url)
    {
        if hit.bytes.len() as u64 > max_bytes {
            return Err("cached response exceeds its byte bound".into());
        }
        return Ok(hit);
    }
    if offline() {
        return Err("offline: the remote resource cache has no copy".into());
    }
    let resource = fetch_network(&url, max_bytes)?;
    if let Some(root) = root.as_deref() {
        // A cache that cannot be written loses reproducibility, not this run's content.
        if let Ok(kept) = store(root, &resource) {
            return Ok(kept);
        }
    }
    Ok(resource)
}

/// A fetched remote stylesheet whose body is usable as CSS. `importGap` is the reason the
/// sheet still has an unknown cascade participant: the readable rest of the sheet is known,
/// while an `@import` closure that is not exactly represented may add rules.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FetchedStylesheet {
    pub resource: RemoteResource,
    pub css: String,
    pub import_gap: Option<String>,
    /// Provenance of readable sheets fetched while resolving the import closure.
    pub imported_resources: Vec<RemoteResource>,
}

/// The result of reading one remote stylesheet through the shared bounded intake.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StylesheetIntake {
    Readable(FetchedStylesheet),
    Unreadable {
        reason: String,
        resource: Option<RemoteResource>,
    },
}

fn utf8_css(resource: &RemoteResource) -> Result<String, String> {
    let bytes = resource
        .bytes
        .strip_prefix(b"\xEF\xBB\xBF".as_slice())
        .unwrap_or(&resource.bytes);
    String::from_utf8(bytes.to_vec()).map_err(|_| "the stylesheet body is not UTF-8".to_owned())
}

fn stylesheet_has_cascade_rules(path: &str, css: &str) -> bool {
    let Ok(file) = dui_css::StylesheetFile::parse(path, css.to_owned()) else {
        return true;
    };
    let table = dui_css::parse_file(&file).model;
    !(table.rules.is_empty()
        && table.layers.is_empty()
        && table.registered_properties.is_empty()
        && table.keyframes.is_empty()
        && table.match_limits.is_empty())
}

const STATIC_IMPORT_DEPTH: usize = 4;
const STATIC_IMPORT_SHEETS: usize = 32;

/// Why the `@import` closure of a readable remote sheet is not represented exactly. This
/// follows the executed-path rule: a non-CSS import is refused by a browser and contributes
/// no rules; a fetched import with cascade rules is not placed yet and keeps the owner
/// unknown; an unread import keeps it unknown with the read failure.
fn import_gap(
    sheet_url: &url::Url,
    path: &str,
    css: &str,
    depth: usize,
    seen: &mut std::collections::BTreeSet<String>,
    count: &mut usize,
    imported: &mut Vec<RemoteResource>,
) -> Option<String> {
    let Ok(file) = dui_css::StylesheetFile::parse(path.to_owned(), css.to_owned()) else {
        return Some("the sheet could not be parsed for @import rules".to_owned());
    };
    for import in dui_css::fonts::scan_fonts(&file).imports {
        let Some(mut url) = sheet_url
            .join(&import.url)
            .ok()
            .filter(|url| matches!(url.scheme(), "http" | "https"))
        else {
            return Some("an @import in the sheet is not resolved".to_owned());
        };
        url.set_fragment(None);
        let key = url.to_string();
        if !seen.insert(key.clone()) {
            continue;
        }
        if depth >= STATIC_IMPORT_DEPTH || *count >= STATIC_IMPORT_SHEETS {
            return Some(format!(
                "remote @import {url} exceeds the import closure bound"
            ));
        }
        *count += 1;
        let resource = match fetch(&key, MAX_STYLESHEET_BYTES) {
            Ok(resource) => resource,
            Err(reason) => {
                return Some(format!("remote @import {url} was not read: {reason}"));
            }
        };
        if resource.stylesheet_refused() {
            imported.push(resource);
            continue;
        }
        if resource.mime_essence().as_deref() != Some("text/css") {
            let content_type = resource
                .content_type
                .clone()
                .unwrap_or_else(|| "no content type".to_owned());
            imported.push(resource);
            return Some(format!(
                "remote @import {url} content type is not proven ({content_type}); a browser may still apply it as CSS"
            ));
        }
        let body = match utf8_css(&resource) {
            Ok(body) => body,
            Err(reason) => {
                return Some(format!("remote @import {url} was not read: {reason}"));
            }
        };
        let final_url = url::Url::parse(&resource.final_url).unwrap_or_else(|_| url.clone());
        imported.push(resource);
        let import_path = format!("{path}#import-{depth}");
        if stylesheet_has_cascade_rules(&import_path, &body) {
            return Some(format!(
                "remote @import {url} has rules that the static cascade does not place"
            ));
        }
        if let Some(gap) = import_gap(
            &final_url,
            &import_path,
            &body,
            depth + 1,
            seen,
            count,
            imported,
        ) {
            return Some(gap);
        }
    }
    None
}

/// Read one remote stylesheet through the same fixed request shape, cache, provenance and
/// offline replay as the executed path. A successful non-`text/css` response is not CSS
/// input; it remains unreadable for static cascade purposes with that precise reason.
pub fn fetch_stylesheet(raw_url: &str) -> StylesheetIntake {
    let resource = match fetch(raw_url, MAX_STYLESHEET_BYTES) {
        Ok(resource) => resource,
        Err(reason) => {
            return StylesheetIntake::Unreadable {
                reason,
                resource: None,
            };
        }
    };
    if resource.mime_essence().as_deref() != Some("text/css") {
        let content_type = resource
            .content_type
            .clone()
            .unwrap_or_else(|| "no content type".to_owned());
        let reason = if resource.stylesheet_refused() {
            format!("remote stylesheet content type is not text/css: {content_type}")
        } else {
            format!(
                "remote stylesheet content type is not proven ({content_type}); a browser may still apply it as CSS"
            )
        };
        return StylesheetIntake::Unreadable {
            reason,
            resource: Some(resource),
        };
    }
    let css = match utf8_css(&resource) {
        Ok(css) => css,
        Err(reason) => {
            return StylesheetIntake::Unreadable {
                reason,
                resource: Some(resource),
            };
        }
    };
    let sheet_url =
        url::Url::parse(&resource.final_url).or_else(|_| url::Url::parse(&resource.url));
    let mut seen = std::collections::BTreeSet::from([resource.url.clone()]);
    let mut count = 1usize;
    let mut imported_resources = Vec::new();
    let import_gap = match sheet_url {
        Ok(sheet_url) => import_gap(
            &sheet_url,
            &resource.url,
            &css,
            0,
            &mut seen,
            &mut count,
            &mut imported_resources,
        ),
        Err(_) => Some("the stylesheet final URL is invalid".to_owned()),
    };
    StylesheetIntake::Readable(FetchedStylesheet {
        resource,
        css,
        import_gap,
        imported_resources,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resource(url: &str, body: &[u8]) -> RemoteResource {
        RemoteResource {
            url: url.to_owned(),
            final_url: format!("{url}?final"),
            status: 200,
            content_type: Some("text/css; charset=utf-8".into()),
            access_control_allow_origin: Some("*".into()),
            sha256: sha256_hex(body),
            bytes: body.to_vec(),
            fetched_at: "2026-12-08T00:00:00Z".into(),
            replayed: false,
        }
    }

    #[test]
    fn stored_entries_replay_with_provenance_and_reject_tampered_blobs() {
        let dir = tempfile::tempdir().expect("tempdir");
        let url = "https://fonts.example.test/sheet.css";
        let original = resource(url, b"@font-face{font-family:A;src:url(a.woff2)}");
        store(dir.path(), &original).expect("store");
        let hit = cached(dir.path(), url).expect("replayed");
        assert!(hit.replayed);
        assert_eq!(hit.bytes, original.bytes);
        assert_eq!(hit.final_url, original.final_url);
        assert_eq!(hit.content_type, original.content_type);
        assert_eq!(
            hit.access_control_allow_origin,
            original.access_control_allow_origin
        );
        assert_eq!(hit.fetched_at, original.fetched_at);
        assert_eq!(hit.mime_essence().as_deref(), Some("text/css"));
        fs::write(dir.path().join("blobs").join(&original.sha256), b"changed").expect("tamper");
        assert!(
            cached(dir.path(), url).is_none(),
            "a tampered blob is a miss"
        );
    }

    #[test]
    fn the_first_entry_for_an_unchanged_response_keeps_its_provenance() {
        let dir = tempfile::tempdir().expect("tempdir");
        let url = "https://fonts.example.test/font.woff2";
        let first = resource(url, b"wOF2 same body");
        let mut again = resource(url, b"wOF2 same body");
        again.fetched_at = "2026-12-08T00:00:01Z".into();
        assert_eq!(
            store(dir.path(), &first).expect("store").fetched_at,
            first.fetched_at
        );
        let kept = store(dir.path(), &again).expect("store again");
        assert_eq!(kept.fetched_at, first.fetched_at);
        assert!(!kept.replayed);
        let hit = cached(dir.path(), url).expect("replayed");
        assert_eq!(hit.fetched_at, first.fetched_at);
        let mut changed = resource(url, b"wOF2 new body");
        changed.fetched_at = "2026-12-08T00:00:02Z".into();
        assert_eq!(
            store(dir.path(), &changed).expect("store changed").sha256,
            changed.sha256
        );
        let hit = cached(dir.path(), url).expect("replayed");
        assert_eq!(hit.sha256, changed.sha256);
        assert_eq!(hit.fetched_at, changed.fetched_at);
    }

    #[test]
    fn policy_refuses_private_hosts_credentials_and_other_schemes() {
        for raw in [
            "http://127.0.0.1/a.css",
            "https://localhost/a.css",
            "https://10.0.0.2/a.css",
            "https://[::1]/a.css",
            "https://user:pw@fonts.example.test/a.css",
            "https://intranet/a.css",
        ] {
            let url = url::Url::parse(raw).expect("url");
            assert!(check_url_policy(&url).is_err(), "{raw} must be refused");
        }
        assert!(normalize_url("ftp://fonts.example.test/a.css").is_err());
        assert_eq!(
            normalize_url("https://fonts.example.test/a.css#x").expect("normalized"),
            "https://fonts.example.test/a.css"
        );
        assert!(
            check_url_policy(&url::Url::parse("https://fonts.example.test/a.css").expect("url"))
                .is_ok()
        );
    }

    #[test]
    fn only_a_declared_non_css_content_type_is_a_proven_stylesheet_refusal() {
        let typed = |content_type: Option<&str>| RemoteResource {
            content_type: content_type.map(str::to_owned),
            ..resource("https://styles.example.test/a.css", b".a{}")
        };
        assert!(!typed(Some("text/css; charset=utf-8")).stylesheet_refused());
        assert!(!typed(Some("Text/CSS")).stylesheet_refused());
        assert!(typed(Some("text/plain")).stylesheet_refused());
        assert!(typed(Some("text/html; charset=utf-8")).stylesheet_refused());
        // A browser still applies these, so their rules stay unknown rather than absent.
        assert!(!typed(None).stylesheet_refused());
        assert!(!typed(Some("")).stylesheet_refused());
        assert!(!typed(Some("application/x-unknown-content-type")).stylesheet_refused());
    }

    #[test]
    fn rfc3339_formats_unix_seconds() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(1_735_689_600), "2025-01-01T00:00:00Z");
        assert_eq!(rfc3339(1_796_256_000 + 3_723), "2026-12-03T01:02:03Z");
    }
}
