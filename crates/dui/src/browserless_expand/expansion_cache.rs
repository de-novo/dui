//! Owns the on-disk cache of executed expansions.

use super::{
    build_evidence,
    exact_json::parse_exact_json_value,
    hashing::{file_sha256, sha256_hex},
    probe_context::ProbeContext,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) struct ExecutedExpansionCacheEntry {
    pub(super) expanded_model: Value,
    pub(super) expand_report: Value,
    pub(super) execution_output: Value,
    pub(super) dependencies: std::collections::BTreeMap<String, String>,
}

#[derive(serde::Serialize)]
struct ExecutedExpansionCacheRef<'a> {
    format: u32,
    key: &'a Value,
    expanded: &'a dui_expand::ExpandedModel,
    execution_output: &'a Value,
    dependencies: &'a std::collections::BTreeMap<String, String>,
}

/// Upper bound on the executed-expansion cache directory. Older entries are evicted first.
const EXECUTED_CACHE_MAX_BYTES: u64 = 1024 * 1024 * 1024;

pub(super) fn executed_cache_path(key_hash: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join(".dui")
            .join("cache")
            .join("executed-expansion")
            .join("v1")
            .join(format!("{key_hash}.json")),
    )
}

/// Identity of the running `dui` build. `DUI_VERSION` names the commit, and the executable's
/// size and modification time separate rebuilds of the same commit (for example a dirty tree),
/// so a cached result is never served to a different build.
fn executable_identity() -> Option<Value> {
    let metadata = std::env::current_exe().ok()?.metadata().ok()?;
    let modified = metadata
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(json!({
        "duiVersion": env!("DUI_VERSION"),
        "bytes": metadata.len(),
        "modifiedNanos": modified.as_nanos().to_string(),
    }))
}

/// Keeps the cache directory at or below `max_bytes`, evicting the least recently used entries.
/// `keep` (the entry just written) is never evicted.
fn prune_executed_cache(dir: &Path, keep: &Path, max_bytes: u64) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let modified = metadata.modified().unwrap_or(std::time::UNIX_EPOCH);
        files.push((modified, path, metadata.len()));
    }
    files.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
    let mut total = 0u64;
    for (_, path, bytes) in files {
        total = total.saturating_add(bytes);
        if total > max_bytes && path != keep {
            let _ = fs::remove_file(&path);
        }
    }
}

pub(super) fn execution_cache_key(
    context: &ProbeContext,
    requested_url: &str,
    detect_hash_routing: bool,
    model_sha256: Option<&str>,
    inputs: Option<&Value>,
    state: Option<&str>,
    expand_options: &dui_expand::ExpandOptions,
) -> Option<(Value, String)> {
    let artifact_root = context.artifact_root.canonicalize().ok()?;
    let html = file_sha256(&context.html)?;
    let bootstrap = context.bootstrap_js.as_deref().and_then(file_sha256);
    let inputs_hash = inputs.map(|inputs| {
        serde_json::to_vec(inputs)
            .ok()
            .map(|bytes| sha256_hex(&bytes))
    });
    let build = executable_identity()?;
    let key = json!({
        "format": 1,
        "snapshotSha256":context.build.snapshot_hash,
        "requestedUrlSha256": sha256_hex(requested_url.as_bytes()),
        "detectHashRouting": detect_hash_routing,
        "build": build,
        "modelSha256": model_sha256,
        "inputsSha256": inputs_hash,
        "state": state,
        "component": expand_options.component,
        "expandOptionsSha256": sha256_hex(format!("{expand_options:?}").as_bytes()),
        "artifactRoot": artifact_root,
        "htmlSha256": html,
        "bootstrapSha256": bootstrap,
        "module": context.module,
        "baseUrl": context.base_url,
        "width": context.width,
        "height": context.height,
        "timeZone": format!("{:?}", context.time_zone),
        "fixedNow": context.fixed_now,
        // Stylesheet bodies are in worker state. Font responses are host-only.
        "remoteInputsSha256": sha256_hex(&serde_json::to_vec(&(&*context.remote_records, &*context.remote_unavailable)).ok()?),
        "archiveNavigation": context.archive_navigation,
        "askedRoute": context.asked_route(),
        "workerStateSha256": serde_json::to_vec(&context.state).ok().map(|bytes| sha256_hex(&bytes)),
        "timeoutMs": context.timeout.as_millis(),
        "memoryCapBytes": context.memory_cap_bytes,
    });
    let bytes = serde_json::to_vec(&key).ok()?;
    Some((key, sha256_hex(&bytes)))
}

pub(super) fn read_executed_cache(path: &Path, key: &Value) -> Option<ExecutedExpansionCacheEntry> {
    let bytes = fs::read(path).ok()?;
    let mut cached = parse_exact_json_value(&bytes)?;
    let object = cached.as_object_mut()?;
    if object.get("format").and_then(Value::as_u64) != Some(1) || object.get("key") != Some(key) {
        return None;
    }
    let dependencies = serde_json::from_value(object.remove("dependencies")?).ok()?;
    let execution_output = object.remove("execution_output")?;
    if !execution_output.is_object() {
        return None;
    }
    let mut expanded = object.remove("expanded")?;
    let expanded_object = expanded.as_object_mut()?;
    let expanded_model = expanded_object.remove("model")?;
    let expand_report = expanded_object.remove("report")?;
    if !expanded_model.is_object() || !expand_report.is_object() {
        return None;
    }
    let entry = ExecutedExpansionCacheEntry {
        expanded_model,
        expand_report,
        execution_output,
        dependencies,
    };
    if !build_evidence::current(&entry.dependencies) || !holds_remote_files(&entry.expanded_model) {
        return None;
    }
    // Mark the entry as recently used so eviction removes colder entries first.
    if let Ok(file) = fs::File::options().write(true).open(path) {
        let _ = file.set_modified(std::time::SystemTime::now());
    }
    Some(entry)
}

/// Whether the files of other origins that this expansion names are still kept. It holds only
/// their digests, so without them its pictures and fonts would be missing without a word.
fn holds_remote_files(expanded_model: &Value) -> bool {
    let files = expanded_model["executedDocument"]["remoteResources"].as_array();
    files.into_iter().flatten().all(|file| {
        let digest = file["sha256"].as_str();
        digest.is_some_and(dui_built_css::remote::holds_blob)
    })
}

pub(super) fn write_executed_cache(
    path: &Path,
    key: &Value,
    expanded: &dui_expand::ExpandedModel,
    execution_output: &Value,
    dependencies: &std::collections::BTreeMap<String, String>,
) {
    let entry = ExecutedExpansionCacheRef {
        format: 1,
        key,
        expanded,
        execution_output,
        dependencies,
    };
    let Ok(bytes) = serde_json::to_vec(&entry) else {
        return;
    };
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
    if fs::write(&temporary, bytes).is_ok() {
        if fs::rename(&temporary, path).is_ok() {
            prune_executed_cache(parent, path, EXECUTED_CACHE_MAX_BYTES);
        } else {
            let _ = fs::remove_file(&temporary);
        }
    } else {
        let _ = fs::remove_file(&temporary);
    }
}

#[cfg(test)]
mod tests {
    use super::{executable_identity, holds_remote_files, prune_executed_cache};
    use serde_json::json;
    use std::{fs, time::Duration};

    #[test]
    fn executed_cache_identity_names_the_running_build() {
        let Some(identity) = executable_identity() else {
            panic!("the test executable has metadata")
        };
        assert_eq!(identity["duiVersion"].as_str(), Some(env!("DUI_VERSION")));
        assert!(identity["bytes"].as_u64().is_some_and(|bytes| bytes > 0));
        assert!(identity["modifiedNanos"].as_str().is_some());
    }

    #[test]
    fn an_expansion_whose_files_of_other_origins_are_gone_is_a_miss() {
        assert!(holds_remote_files(&json!({"executedDocument": {}})));
        let gone = json!({"remoteResources": [{"sha256": "0".repeat(64)}]});
        assert!(!holds_remote_files(&json!({"executedDocument": gone})));
    }

    #[test]
    fn executed_cache_prune_evicts_least_recently_used_entries() {
        let Ok(dir) = tempfile::tempdir() else {
            panic!("temporary directory")
        };
        let base = std::time::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let mut paths = Vec::new();
        for (index, name) in ["old", "middle", "new"].iter().enumerate() {
            let path = dir.path().join(format!("{name}.json"));
            let Ok(file) = fs::File::create(&path) else {
                panic!("cache entry")
            };
            let Ok(()) = file.set_len(10) else {
                panic!("cache entry size")
            };
            let Ok(()) = file.set_modified(base + Duration::from_secs(index as u64)) else {
                panic!("cache entry time")
            };
            paths.push(path);
        }
        let other = dir.path().join("note.txt");
        let Ok(()) = fs::write(&other, vec![0u8; 100]) else {
            panic!("non-cache file")
        };
        // The oldest entry is the one just written: it is kept even though it is the oldest.
        prune_executed_cache(dir.path(), &paths[0], 15);
        assert!(paths[0].exists());
        assert!(!paths[1].exists());
        assert!(paths[2].exists());
        assert!(other.exists());
    }
}
