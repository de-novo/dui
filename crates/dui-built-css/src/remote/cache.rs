//! Owns the cache directory: content-addressed bodies, and one entry per URL and fetch mode.

use super::{RemoteResource, RequestMode, sha256_hex};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

/// Upper bound for the whole cache directory's blobs. A full cache stores nothing more; the
/// fetched bytes are still returned to the caller.
pub const MAX_CACHE_BYTES: u64 = 512 * 1024 * 1024;

const ENTRY_VERSION: u64 = 1;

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

/// The mode a response was fetched with, derived from its provenance: a CORS-mode request
/// always carries the document origin, a `no-cors` request never carries an origin.
fn resource_mode(resource: &RemoteResource) -> RequestMode {
    if resource.request_origin.is_some() {
        RequestMode::Cors
    } else {
        RequestMode::NoCors
    }
}

fn entry_key(url: &str, mode: RequestMode) -> String {
    sha256_hex(format!("remote-resource-v1\n{}{url}", mode.key_infix()).as_bytes())
}

fn valid_digest(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Read the cached response for `url` (already normalized) in one fetch mode. A missing,
/// unreadable or hash-mismatched entry is a miss; so is an entry stored for the other
/// mode, because the server may have varied its response on the `Origin` header.
pub fn cached(root: &Path, url: &str, mode: RequestMode) -> Option<RemoteResource> {
    let entry = fs::read(
        root.join("entries")
            .join(format!("{}.json", entry_key(url, mode))),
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
        request_origin: text("requestOrigin"),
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

/// Keeps a body that no other origin answered, under its content address and without an address of
/// its own. It counts towards the same bound as the answers of other origins.
pub fn store_blob(sha256: &str, bytes: &[u8]) -> Result<(), String> {
    if sha256_hex(bytes) != sha256 {
        return Err("the bytes do not match their sha256".into());
    }
    let root = cache_root().ok_or("there is no cache directory")?;
    let _turn = STORING.lock().unwrap_or_else(PoisonError::into_inner);
    write_blob(&root, sha256, bytes)
}

// The temporary files are named by the process, so its threads take turns.
static STORING: Mutex<()> = Mutex::new(());

fn write_blob(root: &Path, sha256: &str, bytes: &[u8]) -> Result<(), String> {
    fs::create_dir_all(root.join("blobs")).map_err(|error| error.to_string())?;
    let blob = root.join("blobs").join(sha256);
    if blob.exists() {
        return Ok(());
    }
    if blobs_size(root).saturating_add(bytes.len() as u64) > MAX_CACHE_BYTES {
        return Err("the remote resource cache is full".into());
    }
    let temporary = root
        .join("blobs")
        .join(format!(".{sha256}-{}.tmp", std::process::id()));
    fs::write(&temporary, bytes).map_err(|error| error.to_string())?;
    fs::rename(&temporary, &blob).map_err(|error| error.to_string())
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
    let _turn = STORING.lock().unwrap_or_else(PoisonError::into_inner);
    fs::create_dir_all(root.join("entries")).map_err(|error| error.to_string())?;
    write_blob(root, &resource.sha256, &resource.bytes)?;
    let mode = resource_mode(resource);
    let entry = serde_json::json!({
        "version": ENTRY_VERSION,
        "url": resource.url,
        "finalUrl": resource.final_url,
        "status": resource.status,
        "contentType": resource.content_type,
        "accessControlAllowOrigin": resource.access_control_allow_origin,
        "requestOrigin": resource.request_origin,
        "sha256": resource.sha256,
        "bytes": resource.bytes.len(),
        "fetchedAt": resource.fetched_at,
    });
    let path = root
        .join("entries")
        .join(format!("{}.json", entry_key(&resource.url, mode)));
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
        cached(root, &resource.url, mode).filter(|existing| same_response(existing, resource))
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
