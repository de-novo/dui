//! Owns the cache directory: content-addressed bodies, and one entry per URL and fetch mode.

use super::{RemoteResource, RequestMode, sha256_hex};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::{Duration, SystemTime},
};

/// Upper bound for the whole cache directory's blobs. A new blob takes the place of those that
/// were not used for the longest time.
pub const MAX_CACHE_BYTES: u64 = 512 * 1024 * 1024;

/// A blob that any process used within this time stays. A run copies the bytes it shows into its
/// own folder, so it needs a blob from its execution until that copy, which takes seconds.
const IN_USE: Duration = Duration::from_secs(60 * 60);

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
    use_blob(root, &sha256);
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
    use_blob(&root, sha256);
    match fs::read(root.join("blobs").join(sha256)) {
        Ok(bytes) if sha256_hex(&bytes) == sha256 => Ok(Some(bytes)),
        Ok(_) => Err("cached bytes do not match their content address".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// Whether the cache has a blob with this content address. It then counts as used.
pub fn holds_blob(sha256: &str) -> bool {
    valid_digest(sha256) && cache_root().is_some_and(|root| use_blob(&root, sha256))
}

/// One process at a time changes the cache, and none marks a blob as used while another decides
/// what to remove. Ends with the returned file. Without it, on a disk that has no locks, a removed
/// blob is a miss.
fn turn(root: &Path, changes: bool) -> Option<fs::File> {
    let file = fs::File::options()
        .create(changes)
        .append(true)
        .open(root.join("lock"))
        .ok()?;
    let locked = if changes {
        file.lock()
    } else {
        file.lock_shared()
    };
    locked.is_ok().then_some(file)
}

/// Says that a blob is in use, before its bytes are read. `false` when there is no such blob.
fn use_blob(root: &Path, sha256: &str) -> bool {
    let _turn = turn(root, false);
    mark_used(&root.join("blobs").join(sha256))
}

fn mark_used(blob: &Path) -> bool {
    match fs::File::options().append(true).open(blob) {
        Ok(file) => {
            // A cache that cannot be written still answers.
            let _ = file.set_modified(SystemTime::now());
            true
        }
        Err(_) => blob.exists(),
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
    let _turn = turn(root, true);
    let blob = root.join("blobs").join(sha256);
    if mark_used(&blob) {
        return Ok(());
    }
    make_room(root, bytes.len() as u64)?;
    let temporary = root
        .join("blobs")
        .join(format!(".{sha256}-{}.tmp", std::process::id()));
    fs::write(&temporary, bytes).map_err(|error| error.to_string())?;
    fs::rename(&temporary, &blob).map_err(|error| error.to_string())
}

/// Removes the blobs that were not used for the longest time until `bytes` more fit. Removes
/// nothing when they cannot fit without the blobs in use. The entry of a removed blob is a miss.
fn make_room(root: &Path, bytes: u64) -> Result<(), String> {
    let blobs = fs::read_dir(root.join("blobs")).map_err(|error| error.to_string())?;
    let mut blobs: Vec<_> = blobs
        .flatten()
        .filter_map(|entry| {
            let meta = entry.metadata().ok().filter(fs::Metadata::is_file)?;
            Some((meta.modified().ok()?, entry.path(), meta.len()))
        })
        .collect();
    let held: u64 = blobs.iter().map(|(_, _, size)| size).sum();
    let mut excess = held.saturating_add(bytes).saturating_sub(MAX_CACHE_BYTES);
    if excess == 0 {
        return Ok(());
    }
    let unused = |used: SystemTime| used.elapsed().is_ok_and(|age| age > IN_USE);
    blobs.retain(|(used, _, _)| unused(*used));
    if blobs.iter().map(|(_, _, size)| size).sum::<u64>() < excess {
        return Err("the remote resource cache is full of files in use".into());
    }
    blobs.sort();
    for (_, path, size) in blobs {
        if excess == 0 {
            break;
        }
        if fs::remove_file(&path).is_ok() {
            excess = excess.saturating_sub(size);
        }
    }
    if excess > 0 {
        return Err("files of the remote resource cache cannot be removed".into());
    }
    Ok(())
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
