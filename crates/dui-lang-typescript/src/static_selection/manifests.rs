//! Loads bounded JSON files of the project and records them as source inputs.

use dui_core::source_model as m;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

const MAX_BYTES: u64 = 65_536;
const MAX_VALUES: usize = 4_096;

pub(super) struct Manifest {
    pub(super) path: String,
    pub(super) bytes: Vec<u8>,
    pub(super) value: Value,
    pub(super) sha256: String,
    /// True when the binding is a JSON import. A folded fetch is a source file, not an import.
    pub(super) imported: bool,
    /// Small bounded JSON can remain a literal in the model. Larger or deeper JSON is
    /// referenced by digest and hydrated through source inputs instead of inlined.
    pub(super) inline: bool,
}

/// A fetched value stays a literal up to 64 KiB, whatever its shape.
pub(super) fn fetched_expr(asset: &Manifest) -> m::Expr {
    if asset.bytes.len() <= 64 * 1024 {
        m::Expr::Literal {
            value: asset.value.clone(),
        }
    } else {
        m::Expr::StaticAsset {
            path: asset.path.clone(),
            sha256: asset.sha256.clone(),
        }
    }
}

pub(super) fn manifest_expr(manifest: &Manifest) -> m::Expr {
    if manifest.inline {
        m::Expr::Literal {
            value: manifest.value.clone(),
        }
    } else {
        m::Expr::StaticAsset {
            path: manifest.path.clone(),
            sha256: manifest.sha256.clone(),
        }
    }
}

/// The linked manifest is an ordinary source file. Its hash is the bytes embedded in the
/// expression, so a later extract replaces both together and does not leave an old archive copy.
pub(super) fn record_source_file(model: &mut m::SourceModel, referrer: &str, manifest: &Manifest) {
    record_json_file(model, &manifest.path, &manifest.sha256);
    if manifest.imported
        && let Some(owner) = model.files.iter_mut().find(|file| file.path == referrer)
        && !owner.imports.iter().any(|path| path == &manifest.path)
    {
        owner.imports.push(manifest.path.clone());
        owner.imports.sort();
    }
}

pub(super) fn record_json_file(model: &mut m::SourceModel, path: &str, sha256: &str) {
    if let Some(existing) = model.files.iter_mut().find(|file| file.path == path) {
        existing.language = m::Language::Json;
        existing.sha256 = sha256.into();
    } else {
        model.files.push(m::SourceFile {
            path: path.into(),
            language: m::Language::Json,
            sha256: sha256.into(),
            imports: Vec::new(),
        });
    }
}

pub(super) fn remember(
    manifests: &mut Vec<Manifest>,
    ids: &mut BTreeMap<String, usize>,
    manifest: Manifest,
) -> Option<usize> {
    if let Some(id) = ids.get(&manifest.path) {
        return Some(*id);
    }
    let id = manifests.len();
    ids.insert(manifest.path.clone(), id);
    manifests.push(manifest);
    Some(id)
}

pub(super) fn load_spec(project: &Path, from: &str, spec: &str) -> Option<Manifest> {
    if !(spec.starts_with("./") || spec.starts_with("../")) || spec.contains(['?', '#', '%']) {
        return None;
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in spec.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    if parts.iter().any(|part| part.is_empty()) {
        return None;
    }
    load_local_manifest(project, &parts.join("/"))
}

pub(super) fn load_url(project: &Path, url: &str) -> Option<Manifest> {
    // A fragment never reaches the server. A query can select an entirely different resource.
    let path = url.split_once('#').map_or(url, |(path, _)| path);
    if path.starts_with("//")
        || path.contains(['?', '%'])
        || path.trim() != path
        || path.chars().any(|c| c.is_ascii_control())
        || path.split('/').next()?.contains(':')
    {
        return None;
    }
    let absolute = path.starts_with('/');
    let relative = path
        .strip_prefix('/')
        .unwrap_or(path)
        .trim_start_matches("./");
    load_local_manifest(project, relative).or_else(|| {
        absolute.then(|| load_local_manifest(project, &format!("public/{relative}")))?
    })
}

fn load_local_manifest(project: &Path, relative: &str) -> Option<Manifest> {
    if relative.is_empty()
        || relative.contains('\\')
        || relative
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    let full = project.join(relative);
    let canonical_project = project.canonicalize().ok()?;
    let canonical = full.canonicalize().ok()?;
    if !canonical.starts_with(&canonical_project) || !canonical.is_file() {
        return None;
    }
    let bytes = fs::read(&canonical).ok()?;
    const MAX_ASSET_BYTES: u64 = 16 * 1024 * 1024;
    if bytes.is_empty() || bytes.len() as u64 > MAX_ASSET_BYTES {
        return None;
    }
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    let inline = bytes.len() as u64 <= MAX_BYTES && bounded(&value, 0, &mut 0);
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    Some(Manifest {
        path: relative.to_owned(),
        sha256,
        bytes,
        value,
        imported: false,
        inline,
    })
}

fn bounded(value: &Value, depth: usize, count: &mut usize) -> bool {
    *count += 1;
    if depth > 6 || *count > MAX_VALUES {
        return false;
    }
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) => true,
        Value::String(text) => text.len() <= 400,
        Value::Array(items) => items.iter().all(|item| bounded(item, depth + 1, count)),
        Value::Object(fields) => {
            fields.len() <= 32
                && fields.keys().all(|key| !key.is_empty() && key.len() <= 80)
                && fields.values().all(|item| bounded(item, depth + 1, count))
        }
    }
}
