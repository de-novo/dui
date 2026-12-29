//! Images the page shows, checked against their bytes.

use super::paths::{normalize_relative, project_relative, safe_project_path};
use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::Path,
};

/// A local image or media file materialized for an archive. `path` is project-relative source
/// evidence; `asset` is the content-addressed archive name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MediaAsset {
    pub path: String,
    pub asset: String,
    pub sha256: String,
    pub bytes: u64,
}

pub(super) fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Return no bytes for empty or oversized assets. Check the opened file before
/// allocating, then cap the read in case the file grows after the size check.
pub(super) fn read_asset(path: &Path, limit: u64) -> io::Result<Option<Vec<u8>>> {
    let file = fs::File::open(path)?;
    let size = file.metadata()?.len();
    if size > limit {
        return Ok(None);
    }
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(limit + 1).read_to_end(&mut bytes)?;
    Ok((!bytes.is_empty() && bytes.len() as u64 <= limit).then_some(bytes))
}

fn image_extension(path: &str) -> Option<&'static str> {
    Some(
        match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "png" => "png",
            "jpg" | "jpeg" => "jpg",
            "gif" => "gif",
            "webp" => "webp",
            "avif" => "avif",
            "svg" => "svg",
            _ => return None,
        },
    )
}

pub(super) fn asset_for(
    site_root: &Path,
    site_prefix: &str,
    html_site_file: &str,
    src: &str,
    assets: &mut BTreeMap<String, MediaAsset>,
    diagnostics: &mut Vec<m::Diagnostic>,
    location: m::Location,
) -> Option<String> {
    let relative = normalize_relative(html_site_file, src)?;
    let project_path = project_relative(site_prefix, &relative);
    if let Some(asset) = assets.get(&project_path) {
        return Some(asset.asset.clone());
    }
    let Some(full) = safe_project_path(site_root, &relative) else {
        diagnostics.push(m::Diagnostic {
            code: "missing-image".into(),
            message: format!("local image `{src}` could not be resolved inside the project"),
            location: Some(location),
        });
        return None;
    };
    let extension = image_extension(&relative)?;
    let Some(bytes) = read_asset(&full, 8 * 1024 * 1024).ok()? else {
        diagnostics.push(m::Diagnostic {
            code: "unbounded-image".into(),
            message: format!("local image `{src}` is empty or exceeds the bounded extraction size"),
            location: Some(location),
        });
        return None;
    };
    if !image_magic_matches(extension, &bytes) {
        diagnostics.push(m::Diagnostic {
            code: "invalid-image".into(),
            message: format!("local image `{src}` does not match `{extension}` header bytes"),
            location: Some(location),
        });
        return None;
    }
    let sha256 = sha256(&bytes);
    let asset = format!("asset-{sha256}.{extension}");
    assets.insert(
        project_path.clone(),
        MediaAsset {
            path: project_path,
            asset: asset.clone(),
            sha256,
            bytes: bytes.len() as u64,
        },
    );
    Some(asset)
}

fn image_magic_matches(ext: &str, bytes: &[u8]) -> bool {
    match ext {
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "gif" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        "webp" => bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP",
        "avif" => bytes.len() >= 12 && bytes[4..12].starts_with(b"ftypavif"),
        "svg" => {
            let trimmed = bytes
                .iter()
                .position(|b| !b.is_ascii_whitespace())
                .map(|i| &bytes[i..])
                .unwrap_or(&[]);
            trimmed.starts_with(b"<svg") || trimmed.starts_with(b"<?xml")
        }
        _ => false,
    }
}
