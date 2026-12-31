use serde_json::Value;
use sha2::{Digest, Sha256};
use std::cell::LazyCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAX_FONT_BYTES: u64 = 4 * 1024 * 1024;
const MAX_TOTAL_FONT_BYTES: u64 = 12 * 1024 * 1024;

#[derive(Default)]
pub struct FontMaterializeOutcome {
    pub copied: usize,
    pub bytes: u64,
    pub linked: usize,
}

impl std::ops::AddAssign for FontMaterializeOutcome {
    fn add_assign(&mut self, other: Self) {
        self.copied += other.copied;
        self.bytes += other.bytes;
        self.linked += other.linked;
    }
}

use dui_core::source_model::{font_extension, font_magic_matches};

fn font_asset_name_parts(asset: &str) -> Option<(&str, &'static str)> {
    let rest = asset.strip_prefix("asset-")?;
    let (digest, _) = rest.rsplit_once('.')?;
    if digest.len() != 64
        || !digest
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return None;
    }
    Some((digest, font_extension(asset)?))
}

fn parent_directory(path: &Path) -> Option<PathBuf> {
    path.parent().map(|parent| {
        if parent.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            parent.to_path_buf()
        }
    })
}

/// Verify exact in-memory font bytes against the same content-addressed asset policy as
/// archive and cache reads. Runtime execution evidence uses this before measurement or
/// materialization; malformed evidence is unavailable rather than trusted.
pub(crate) fn font_blob_matches(asset: &str, size: u64, bytes: &[u8]) -> bool {
    let Some((digest, extension)) = font_asset_name_parts(asset) else {
        return false;
    };
    size != 0
        && size <= MAX_FONT_BYTES
        && bytes.len() as u64 == size
        && font_magic_matches(extension, bytes)
        && format!("{:x}", Sha256::digest(bytes)) == digest
}

pub(crate) fn read_font_asset(model_path: &Path, asset: &str) -> Option<Vec<u8>> {
    let (digest, extension) = font_asset_name_parts(asset)?;
    let path = parent_directory(model_path)?.join(asset);
    verified_bytes(&path, digest, extension)
}

/// Read the same bounded, content-addressed bytes for materialization and
/// measurement. Never resolve a path from a URL or from a response filename.
pub(crate) fn recorded_font(cache: &Path, asset: &str, size: u64) -> Option<Vec<u8>> {
    let (digest, extension) = font_asset_name_parts(asset)?;
    if size == 0 || size > MAX_FONT_BYTES {
        return None;
    }
    verified_bytes(&cache.join("blobs").join(digest), digest, extension)
        .filter(|data| data.len() as u64 == size)
}

/// The folder of the project that a run was made of. A model names its files from there.
pub(crate) fn project_folder(model_path: &Path) -> Option<PathBuf> {
    let snapshot = fs::read(parent_directory(model_path)?.join("snapshot.json")).ok()?;
    let snapshot: Value = serde_json::from_slice(&snapshot).ok()?;
    let root = snapshot["projectRoot"].as_str().filter(|r| !r.is_empty())?;
    let tree = crate::archive::snapshot_tree(Path::new(root), &snapshot)?;
    let app = crate::archive::snapshot_app_root(tree, &snapshot)?;
    Some(dui_lang_typescript::source_workspace(&app).unwrap_or(app))
}

/// The file at `path` below the project, which has to be a plain path inside of it.
pub(crate) fn font_in_project(project: &Path, path: &str) -> Result<PathBuf, String> {
    let is_plain = |part: &str| !matches!(part, "" | "." | "..");
    if path.contains('\\') || !path.split('/').all(is_plain) {
        return Err(format!("unsafe font asset path in source model: {path}"));
    }
    let project = project.canonicalize().map_err(|e| e.to_string())?;
    let full = project
        .join(path)
        .canonicalize()
        .map_err(|e| format!("{path}: {e}"))?;
    if !full.starts_with(&project) || !full.is_file() {
        return Err(format!("font asset escapes the project: {path}"));
    }
    Ok(full)
}

/// The bytes of a font that the project has at `path`, when they are still the ones of `asset`.
/// A build can write a font after `dui map` made the run, which then has no copy of it.
pub(crate) fn read_project_font(
    project: &Path,
    path: &str,
    asset: &str,
    size: u64,
) -> Option<Vec<u8>> {
    let (digest, extension) = font_asset_name_parts(asset)?;
    let file = font_in_project(project, path).ok()?;
    verified_bytes(&file, digest, extension).filter(|data| data.len() as u64 == size)
}

/// Copies the fonts of the project that `model` names, and those that only its running server has,
/// to `destination`, where the viewers get them. A file is named by its content, so one that is there or in the run is not read again.
pub(crate) fn copy_project_fonts(model: &Value, model_path: &Path, destination: &Path) {
    let Some(archive) = parent_directory(model_path) else {
        return;
    };
    let project = LazyCell::new(|| project_folder(model_path));
    let cache = dui_built_css::remote::cache_root();
    let faces = model.pointer("/documentStyle/fontFaces");
    let faces = faces.and_then(Value::as_array).into_iter().flatten();
    let sources = faces.flat_map(|face| face["sources"].as_array().into_iter().flatten());
    let mut total = 0u64;
    let mut seen = BTreeSet::new();
    for source in sources.filter(|source| source["kind"] == "asset") {
        let (Some(asset), Some(path), Some(size)) = (
            source["asset"].as_str(),
            source["path"].as_str(),
            source["bytes"].as_u64(),
        ) else {
            continue;
        };
        if font_asset_name_parts(asset).is_none() || !seen.insert(asset) {
            continue;
        }
        total = total.saturating_add(size);
        if total > MAX_TOTAL_FONT_BYTES {
            return;
        }
        if destination.join(asset).is_file() || archive.join(asset).is_file() {
            continue;
        }
        let project = project.as_deref();
        let bytes = project
            .and_then(|root| read_project_font(root, path, asset, size))
            .or_else(|| recorded_font(cache.as_deref()?, asset, size));
        if let Some(bytes) = bytes {
            write_asset(destination, asset, &bytes);
        }
    }
}

fn verified_bytes(path: &Path, digest: &str, extension: &str) -> Option<Vec<u8>> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_FONT_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(MAX_FONT_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_FONT_BYTES
        && font_magic_matches(extension, &bytes)
        && format!("{:x}", Sha256::digest(&bytes)) == digest)
        .then_some(bytes)
}

fn write_asset(destination: &Path, asset: &str, bytes: &[u8]) -> Option<()> {
    let path = destination.join(asset);
    if fs::read(&path).is_ok_and(|existing| existing == bytes) {
        return Some(());
    }
    tempfile::NamedTempFile::new_in(destination)
        .ok()
        .and_then(|mut temporary| {
            temporary.write_all(bytes).ok()?;
            temporary.persist(&path).ok()
        })
        .map(|_| ())
}

/// Copy archived font bytes referenced by expanded document font faces beside the
/// expanded model. The expander remains pure; this composition-root shell validates
/// the content-addressed evidence before writing bounded files.
/// Materialize model font assets, additionally accepting exact runtime font byte evidence
/// keyed by hash. Runtime bytes are validated by the same digest, length, magic and total
/// bounds as archive/cache bytes and never replace an already archived different input.
pub fn materialize_font_assets_with_runtime(
    model: &Value,
    model_path: &Path,
    out_path: Option<&Path>,
    runtime_fonts: &BTreeMap<String, Vec<u8>>,
) -> FontMaterializeOutcome {
    let mut outcome = FontMaterializeOutcome::default();
    let Some(archive) = parent_directory(model_path) else {
        return outcome;
    };
    let Some(destination) = out_path.and_then(parent_directory) else {
        return outcome;
    };
    let mut names = BTreeSet::new();
    let mut declared_sizes = BTreeMap::new();
    let mut executed = BTreeSet::new();
    for face in model
        .get("documentStyle")
        .and_then(|document| document.get("fontFaces"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        for source in face
            .get("sources")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(asset) = source.get("asset").and_then(Value::as_str) {
                names.insert(asset.to_owned());
                if let Some(size) = source.get("bytes").and_then(Value::as_u64) {
                    declared_sizes.insert(asset.to_owned(), size);
                }
                if source["kind"] == "external"
                    && face["screenEvidence"]["status"] == "applies"
                    && let Some((hash, _)) = font_asset_name_parts(asset)
                    && source["sha256"] == hash
                    && model
                        .pointer("/executedDocument/remoteResources")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .any(|r| {
                            r["kind"] == "font"
                                && r["sha256"] == hash
                                && r["url"] == source["url"]
                                && r["finalUrl"] == source["retrievedUrl"]
                                && r["accessControlAllowOrigin"] == "*"
                                && r["bytes"] == source["bytes"]
                        })
                    && let Some(size) = source["bytes"].as_u64()
                {
                    executed.insert((asset.to_owned(), size));
                }
            }
        }
    }
    let mut total = 0u64;
    let mut written = BTreeSet::new();
    for asset in names {
        let archived = read_font_asset(model_path, &asset);
        let from_archive = archived.is_some();
        let Some(bytes) = archived
            .or_else(|| {
                let (digest, _) = font_asset_name_parts(&asset)?;
                let size = declared_sizes.get(&asset).copied()?;
                let bytes = runtime_fonts.get(digest)?;
                font_blob_matches(&asset, size, bytes).then(|| bytes.clone())
            })
            .or_else(|| {
                let (_, size) = executed.iter().find(|(name, _)| name == &asset)?;
                recorded_font(&dui_built_css::remote::cache_root()?, &asset, *size)
            })
        else {
            continue;
        };
        total = total.saturating_add(bytes.len() as u64);
        if total > MAX_TOTAL_FONT_BYTES {
            break;
        }
        outcome.linked += 1;
        if (!from_archive || destination != archive)
            && write_asset(&destination, &asset, &bytes).is_some()
        {
            written.insert(asset);
        }
    }
    outcome.copied = written.len();
    outcome.bytes = total;
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn copies_valid_archived_font_faces_and_rejects_digest_mismatch() {
        for valid in [true, false] {
            let dir = tempfile::tempdir().expect("tempdir");
            let archive = dir.path().join("archive");
            fs::create_dir_all(&archive).expect("archive");
            let font = b"wOF2fixture-font";
            let digest = if valid {
                format!("{:x}", Sha256::digest(font))
            } else {
                "0".repeat(64)
            };
            let asset = format!("asset-{digest}.woff2");
            fs::write(archive.join(&asset), font).expect("font");
            let model_path = archive.join("source-model.json");
            let out = dir.path().join("out").join("expanded.json");
            fs::create_dir_all(out.parent().expect("out parent")).expect("out parent");
            let model = json!({
                "documentStyle":{"fontFaces":[{"sources":[{"kind":"asset","asset":asset}]}]}
            });
            let outcome = materialize_font_assets_with_runtime(
                &model,
                &model_path,
                Some(&out),
                &BTreeMap::new(),
            );
            if valid {
                assert_eq!(outcome.linked, 1);
                assert_eq!(outcome.copied, 1);
                assert_eq!(
                    fs::read(out.parent().expect("out parent").join(&asset)).expect("copied"),
                    font
                );
            } else {
                assert_eq!(outcome.linked, 0);
                assert_eq!(outcome.copied, 0);
                assert!(!out.parent().expect("out parent").join(&asset).exists());
            }
        }
    }
}
