//! The offline resource cache: private, bounded and byte for byte.
use super::*;
use crate::{
    cache::{
        MAX_RUNTIME_RESOURCE_BYTES, MAX_RUNTIME_RESOURCES, MAX_TOTAL_RUNTIME_RESOURCE_BYTES,
        snapshot,
    },
    files::{digest, hash},
    replay::{Environment, Request, replay},
};
use std::{os::unix::fs::symlink, thread};

pub const CSS: &str = ".private-selector { display: flex; }";
const IMAGE: &str = "https://images.invalid/a.png";

pub struct Stored {
    pub entry: PathBuf,
    pub blob: PathBuf,
    pub metadata: Json,
}

impl Stored {
    fn remove(&self) -> Result {
        fs::remove_file(&self.entry)?;
        Ok(fs::remove_file(&self.blob)?)
    }
}

/// Store a response as the resource loader does.
fn store(cache: &Path, url: &str, data: &[u8], changes: &str) -> Result<Stored> {
    let sha256 = hash(data);
    let metadata = with(
        &obj! {
            "version" => 1.0,
            "url" => url,
            "finalUrl" => url,
            "status" => 200.0,
            "contentType" => "image/png",
            "accessControlAllowOrigin" => Json::Null,
            "sha256" => sha256.as_str(),
            "bytes" => data.len(),
            "fetchedAt" => "2026-12-18T00:00:00Z",
        },
        changes,
    )?;
    let name = hash(format!("remote-resource-v1\n{url}"));
    let entry = cache.join("entries").join(format!("{name}.json"));
    let blob = cache.join("blobs").join(sha256);
    fs::write(&blob, data)?;
    fs::write(&entry, metadata.text())?;
    Ok(Stored {
        entry,
        blob,
        metadata,
    })
}

/// A cache that holds one stylesheet.
pub fn stylesheet(folder: &Folder) -> Result<(PathBuf, Stored)> {
    let cache = folder.path("private-sheets");
    fs::create_dir_all(cache.join("blobs"))?;
    fs::create_dir_all(cache.join("entries"))?;
    let changes = r#"{"contentType":"text/css; charset=utf-8","finalUrl":"$absent","bytes":"$absent",
        "accessControlAllowOrigin":"$absent","fetchedAt":"$absent"}"#;
    let sheet = store(
        &cache,
        "https://styles.invalid/private.css",
        CSS.as_bytes(),
        changes,
    )?;
    Ok((cache, sheet))
}

fn font(size: usize) -> Vec<u8> {
    let mut data = vec![0; size];
    data[..4].copy_from_slice(b"wOF2");
    data
}

fn archived_font(cache: &Path, url: &str, data: &[u8], changes: &str) -> Result<Stored> {
    let font = r#"{"contentType":"font/woff2","accessControlAllowOrigin":"*"}"#;
    let mut patch = super::data(font)?;
    patch.extend(super::data(changes)?);
    store(cache, url, data, &patch.text())
}

#[track_caller]
fn intact(cache: &Path) -> Result {
    assert_eq!(snapshot(cache)?.hash, digest(cache)?);
    Ok(())
}

#[track_caller]
fn rejected(cache: &Path) {
    fails(snapshot(cache), "stylesheet cache");
}

#[test]
fn stylesheet_evidence_is_private_byte_bound_and_isolated_per_replay() -> Result {
    let folder = Folder::new()?;
    let (cache, sheet) = stylesheet(&folder)?;
    let kept = snapshot(&cache)?;
    assert_eq!(kept.hash, digest(&cache)?);
    let model = folder.write("source-model.json", "{}")?;
    let binary = folder.script(
        "probe",
        &format!(
            r#"test "$DUI_OFFLINE" = 1
test "$DUI_REMOTE_CACHE" = "$HOME/stylesheet-cache"
file="$DUI_REMOTE_CACHE/blobs/{}"
test "$(cat "$file")" = '{CSS}'
echo changed > "$file"
echo '{{"execution":{{"status":"executed"}}}}'
"#,
            hash(CSS)
        ),
    )?;
    fs::write(&sheet.blob, "new input")?;
    let job = item()?.job;
    let request = Request {
        binary: &binary,
        model: &model,
        job: &job,
        root: Some(folder.0.path()),
        environment: Environment {
            stylesheet_cache: Some(&kept),
            ..Environment::default()
        },
    };
    let results = thread::scope(|scope| {
        [0; 2]
            .map(|_| scope.spawn(|| replay(&request)))
            .map(|worker| worker.join())
    });
    for result in results {
        let result = result.map_err(|_| "A replay panicked")??;
        assert!(result["status"].is("executed"), "{}", result.text());
    }
    assert_eq!(fs::read_to_string(&sheet.blob)?, "new input");
    rejected(&cache);
    Ok(())
}

#[test]
fn fonts_bind_the_campaign_and_each_staged_copy_keeps_the_reviewed_bytes() -> Result {
    let folder = Folder::new()?;
    let (cache, sheet) = stylesheet(&folder)?;
    let before = snapshot(&cache)?;
    let data = font(48);
    let stored = archived_font(&cache, "https://static.invalid/type.woff2", &data, "{}")?;
    let kept = snapshot(&cache)?;
    assert_ne!(before.hash, kept.hash);
    assert_eq!(kept.hash, digest(&cache)?);
    fs::write(&stored.blob, "changed")?;
    assert_eq!(digest(&kept.stage(folder.0.path())?)?, kept.hash);
    rejected(&cache);
    fs::write(&stored.blob, &data)?;
    fs::remove_file(&sheet.entry)?;
    rejected(&cache);
    fs::remove_file(&sheet.blob)?;
    // A cache the loader filled without any remote stylesheet is still a whole cache.
    intact(&cache)
}

#[test]
fn font_records_require_matching_signatures_url_origin_policy_and_size() -> Result {
    let folder = Folder::new()?;
    let (cache, _) = stylesheet(&folder)?;
    let data = font(48);
    let url = "https://static.invalid/font.woff2";
    for (address, changes) in [
        (url, r#"{"contentType":"font/woff"}"#),
        (url, r#"{"bytes":1}"#),
        (url, r#"{"accessControlAllowOrigin":null}"#),
        (url, r#"{"finalUrl":"https://other.invalid/font.woff2"}"#),
        ("http://static.invalid/f", "{}"),
        ("https://editor@static.invalid/f", "{}"),
        ("https://static.invalid/f#part", "{}"),
    ] {
        let stored = archived_font(&cache, address, &data, changes)?;
        rejected(&cache);
        fs::remove_file(stored.entry)?;
    }
    archived_font(&cache, url, &data, "{}")?;
    archived_font(
        &cache,
        &format!("{url}?alias"),
        &data,
        r#"{"contentType":"text/css"}"#,
    )?;
    rejected(&cache);
    Ok(())
}

#[test]
fn each_font_url_consumes_its_budget_even_when_urls_share_a_blob() -> Result {
    let folder = Folder::new()?;
    let (cache, _) = stylesheet(&folder)?;
    let data = font(4 * 1024 * 1024);
    for n in 0..6 {
        archived_font(&cache, &format!("https://static.invalid/f{n}"), &data, "{}")?;
    }
    intact(&cache)?;
    archived_font(&cache, "https://static.invalid/overflow", &data, "{}")?;
    rejected(&cache);
    Ok(())
}

#[test]
fn malformed_unrelated_linked_or_oversized_stylesheets_are_rejected() -> Result {
    let folder = Folder::new()?;
    let (cache, sheet) = stylesheet(&folder)?;
    for changes in [
        r#"{"version":0}"#,
        r#"{"status":404}"#,
        r#"{"contentType":"application/javascript"}"#,
        r#"{"url":"https://other.invalid/"}"#,
        r#"{"sha256":"../unrelated"}"#,
    ] {
        fs::write(&sheet.entry, with(&sheet.metadata, changes)?.text())?;
        rejected(&cache);
    }
    fs::write(&sheet.entry, sheet.metadata.text())?;
    intact(&cache)?;
    let unrelated = cache.join("blobs/unrelated");
    fs::write(&unrelated, "unused")?;
    rejected(&cache);
    fs::remove_file(unrelated)?;
    fs::write(&sheet.blob, vec![0; 1024 * 1024 + 1])?;
    rejected(&cache);
    fs::remove_file(&sheet.blob)?;
    rejected(&cache);
    symlink(&sheet.entry, &sheet.blob)?;
    rejected(&cache);
    Ok(())
}

#[test]
fn runtime_images_vectors_and_untyped_responses_stage_offline() -> Result {
    let folder = Folder::new()?;
    let (cache, _) = stylesheet(&folder)?;
    let before = snapshot(&cache)?;
    store(&cache, IMAGE, b"png-bytes", "{}")?;
    store(
        &cache,
        "https://images.invalid/icon.svg",
        b"<svg xmlns='http://www.w3.org/2000/svg'/>",
        r#"{"contentType":"image/svg+xml"}"#,
    )?;
    store(
        &cache,
        "https://images.invalid/raw",
        b"raw",
        r#"{"contentType":null,"finalUrl":"https://cdn.invalid/raw","status":203}"#,
    )?;
    let kept = snapshot(&cache)?;
    assert_ne!(kept.hash, before.hash);
    assert_eq!(kept.hash, digest(&cache)?);
    assert_eq!(digest(&kept.stage(folder.0.path())?)?, kept.hash);
    Ok(())
}

#[test]
fn runtime_entries_keep_hash_size_and_budget_integrity() -> Result {
    let folder = Folder::new()?;
    let (cache, _) = stylesheet(&folder)?;
    let other = format!(r#"{{"sha256":"{}"}}"#, hash("other"));
    for changes in [
        r#"{"bytes":1}"#,
        r#"{"status":404}"#,
        r#"{"status":304}"#,
        r#"{"contentType":7}"#,
        &other,
    ] {
        let stored = store(&cache, IMAGE, b"png-bytes", changes)?;
        rejected(&cache);
        stored.remove()?;
    }
    // A stylesheet or font keeps its stricter rules: only a 200 response applies.
    let changes = r#"{"contentType":"text/css","status":203}"#;
    let sheet = store(&cache, &format!("{IMAGE}.css"), b"png-bytes", changes)?;
    rejected(&cache);
    sheet.remove()?;
    intact(&cache)?;
    let big = store(
        &cache,
        IMAGE,
        &vec![0; MAX_RUNTIME_RESOURCE_BYTES + 1],
        "{}",
    )?;
    rejected(&cache);
    big.remove()?;
    // Each URL consumes the total budget, even when URLs share one blob.
    let share = vec![0; MAX_RUNTIME_RESOURCE_BYTES];
    for n in 0..MAX_TOTAL_RUNTIME_RESOURCE_BYTES / MAX_RUNTIME_RESOURCE_BYTES {
        store(&cache, &format!("{IMAGE}?{n}"), &share, "{}")?;
    }
    intact(&cache)?;
    store(&cache, &format!("{IMAGE}?over"), &share, "{}")?;
    rejected(&cache);
    Ok(())
}

#[test]
fn the_runtime_entry_count_follows_the_loader_budget() -> Result {
    let folder = Folder::new()?;
    let (cache, _) = stylesheet(&folder)?;
    for n in 0..MAX_RUNTIME_RESOURCES {
        let url = format!("https://images.invalid/{n}");
        store(&cache, &url, format!("i{n}").as_bytes(), "{}")?;
    }
    intact(&cache)?;
    store(&cache, "https://images.invalid/extra", b"extra", "{}")?;
    rejected(&cache);
    Ok(())
}

#[test]
fn runtime_budgets_match_the_cli_resource_loader() -> Result {
    let source = include_str!("../../../../../crates/dui/src/remote_resources/intake.rs");
    for (name, expected) in [
        ("MAX_RUNTIME_RESOURCES", MAX_RUNTIME_RESOURCES),
        ("MAX_RUNTIME_RESOURCE_BYTES", MAX_RUNTIME_RESOURCE_BYTES),
        (
            "MAX_TOTAL_RUNTIME_RESOURCE_BYTES",
            MAX_TOTAL_RUNTIME_RESOURCE_BYTES,
        ),
    ] {
        let prefix = format!("pub(super) const {name}: ");
        let value = source
            .lines()
            .find_map(|line| line.strip_prefix(&prefix)?.split_once('='))
            .and_then(|(_, value)| value.trim().strip_suffix(';'))
            .ok_or(name)?;
        let mut product = 1;
        for factor in value.split('*') {
            product *= factor.trim().parse::<usize>()?;
        }
        assert_eq!(product, expected, "{name}");
    }
    Ok(())
}

#[test]
fn a_linked_cache_or_folder_is_rejected() -> Result {
    let folder = Folder::new()?;
    let (cache, _) = stylesheet(&folder)?;
    intact(&cache)?;
    let link = folder.path("linked");
    symlink(&cache, &link)?;
    rejected(&link);
    let moved = folder.path("entries");
    fs::rename(cache.join("entries"), &moved)?;
    symlink(&moved, cache.join("entries"))?;
    rejected(&cache);
    Ok(())
}
