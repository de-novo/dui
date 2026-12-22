//! Owns copying a model's local fonts into the archive.

use dui_core::source_model::SourceModel;
use std::{collections::BTreeMap, fs, path::Path};

fn font_magic_matches(extension: &str, bytes: &[u8]) -> bool {
    match extension {
        "woff2" => bytes.starts_with(b"wOF2"),
        "woff" => bytes.starts_with(b"wOFF"),
        "ttf" => bytes.starts_with(&[0, 1, 0, 0]) || bytes.starts_with(b"true"),
        "otf" => bytes.starts_with(b"OTTO"),
        _ => false,
    }
}

/// Copy only the bounded local font assets named by the model. The archive write re-checks
/// path, type, byte length and digest instead of trusting the model JSON in memory.
pub(crate) fn copy_font_assets(
    project: &Path,
    out: &Path,
    model: &SourceModel,
) -> Result<(), String> {
    use dui_core::source_model::FontSource;
    use sha2::{Digest, Sha256};
    let project = project.canonicalize().map_err(|e| e.to_string())?;
    let mut total = 0u64;
    let mut copied = BTreeMap::new();
    for face in model
        .document_style
        .as_ref()
        .into_iter()
        .flat_map(|document| {
            document.font_faces.iter().chain(
                document
                    .page_styles
                    .iter()
                    .flat_map(|pages| &pages.groups)
                    .flat_map(|group| &group.font_faces),
            )
        })
    {
        for source in &face.sources {
            let (asset, sha256, bytes, data, label) = match source {
                FontSource::Asset {
                    path,
                    asset,
                    sha256,
                    bytes,
                    ..
                } => {
                    if path.is_empty()
                        || path.starts_with('/')
                        || path.contains('\\')
                        || path
                            .split('/')
                            .any(|part| part.is_empty() || part == "." || part == "..")
                        || *bytes == 0
                        || *bytes > 4 * 1024 * 1024
                    {
                        return Err(format!("unsafe font asset path in source model: {path}"));
                    }
                    let full = project
                        .join(path)
                        .canonicalize()
                        .map_err(|e| format!("{path}: {e}"))?;
                    if !full.starts_with(&project) || !full.is_file() {
                        return Err(format!("font asset escapes the project: {path}"));
                    }
                    let data = fs::read(&full).map_err(|e| format!("{path}: {e}"))?;
                    (asset, sha256, bytes, data, path.clone())
                }
                FontSource::External {
                    url,
                    asset: Some(asset),
                    sha256: Some(sha256),
                    bytes: Some(bytes),
                    retrieved_url: Some(_),
                    ..
                } => {
                    let data = dui_lang_typescript::cached_font_bytes(sha256)
                        .map_err(|e| format!("{url}: {e}"))?
                        .ok_or_else(|| {
                            format!("materialized font is missing from the bounded cache: {url}")
                        })?;
                    (asset, sha256, bytes, data, url.clone())
                }
                FontSource::External { .. } => continue,
            };
            if copied.insert(asset.clone(), ()).is_some() {
                continue;
            }
            let extension = asset
                .rsplit_once('.')
                .map(|(_, ext)| ext)
                .unwrap_or_default();
            if data.len() as u64 != *bytes
                || format!("{:x}", Sha256::digest(&data)) != *sha256
                || format!("asset-{sha256}.{extension}") != *asset
                || !font_magic_matches(extension, &data)
            {
                return Err(format!(
                    "font asset does not match its source model metadata: {label}"
                ));
            }
            total += bytes;
            if total > 12 * 1024 * 1024 {
                return Err("font assets exceed the bounded archive size".into());
            }
            fs::write(out.join(asset), &data).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
