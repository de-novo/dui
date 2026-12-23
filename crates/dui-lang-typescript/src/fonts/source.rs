//! Local and remote font files of a `src` descriptor, within the byte limits.

use super::license::font_license;
use super::url::{Url, public_https_url};
use dui_built_css::remote;
use dui_core::source_model as m;
use dui_core::source_model::font_magic_matches;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const MAX_FONT_BYTES: u64 = 4 * 1024 * 1024;

const MAX_TOTAL_FONT_BYTES: u64 = 12 * 1024 * 1024;

pub(super) fn percent_decode_path(raw: &str) -> Option<String> {
    fn hex(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return None;
            }
            out.push((hex(bytes[index + 1])? << 4) | hex(bytes[index + 2])?);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

pub(super) fn normalize_local_path(css_path: &str, url: &str) -> Option<String> {
    let clean = url.split(['?', '#']).next()?;
    let clean = percent_decode_path(clean)?;
    if clean.is_empty() || clean.contains('\\') || clean.contains('\0') {
        return None;
    }
    let mut parts = Vec::new();
    if clean.starts_with('/') {
        let public_root = css_path
            .split('/')
            .next()
            .filter(|part| matches!(*part, "dist" | "build"));
        if let Some(root) = public_root {
            parts.push(root);
        } else if css_path == "index.html" {
            // A root-absolute HTML link is project-root relative.
        } else {
            return None;
        }
    } else if let Some(parent) = Path::new(css_path).parent() {
        for part in parent.iter() {
            parts.push(part.to_str()?);
        }
    }
    for part in clean.trim_start_matches('/').split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part if part.bytes().all(|b| b.is_ascii_graphic() || b >= 0x80) => parts.push(part),
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

pub(super) fn font_diagnostic(
    diagnostics: &mut Vec<m::Diagnostic>,
    location: &m::Location,
    message: impl Into<String>,
) {
    diagnostics.push(m::Diagnostic {
        code: "unsupported-font-resource".into(),
        message: message.into(),
        location: Some(location.clone()),
    });
}

pub(super) struct CachedResource {
    pub(super) bytes: Vec<u8>,
    pub(super) sha256: String,
    final_url: String,
}

/// Fetch through the shared bounded remote-resource intake: the same request policy, cache,
/// provenance and offline replay as every other remote stylesheet or font dui reads. Font
/// files are CORS-mode fetches after the CSS Fonts font fetching requirements; stylesheets
/// are `no-cors` fetches.
pub(super) fn fetch_public(
    url: &Url,
    max_bytes: u64,
    mode: remote::RequestMode,
) -> Result<CachedResource, String> {
    let resource = remote::fetch(url.as_str(), max_bytes, mode)?;
    if resource.bytes.is_empty() {
        return Err("remote resource is empty".into());
    }
    Ok(CachedResource {
        sha256: resource.sha256,
        bytes: resource.bytes,
        final_url: resource.final_url,
    })
}

fn font_extension(url: &str, format: Option<&str>, bytes: &[u8]) -> Option<String> {
    let clean = url.split(['?', '#']).next().unwrap_or(url);
    let extension = clean
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());
    let detected = m::font_type_of(bytes);
    let declared = extension.or_else(|| format.map(str::to_ascii_lowercase));
    match (declared, detected) {
        (Some(declared), Some(detected)) if declared == detected => Some(declared),
        (None, Some(detected)) => Some(detected.into()),
        (Some(declared), None) if m::FONT_EXTENSIONS.contains(&declared.as_str()) => Some(declared),
        _ => None,
    }
}

pub(super) struct LocalFontBudget<'a> {
    pub(super) diagnostics: &'a mut Vec<m::Diagnostic>,
    pub(super) cache: &'a mut BTreeMap<String, Option<m::FontSource>>,
    pub(super) total_bytes: &'a mut u64,
}

pub(super) fn local_font_source(
    project: &Path,
    project_root: &Path,
    css_path: &str,
    url: &str,
    format: Option<String>,
    location: &m::Location,
    budget: LocalFontBudget<'_>,
) -> Option<m::FontSource> {
    let LocalFontBudget {
        diagnostics,
        cache,
        total_bytes,
    } = budget;
    let path = normalize_local_path(css_path, url)?;
    if let Some(cached) = cache.get(&path) {
        return cached.clone();
    }
    let mut invalid = |reason: &str, diagnostics: &mut Vec<m::Diagnostic>| {
        font_diagnostic(diagnostics, location, format!("{path}: {reason}"));
        cache.insert(path.clone(), None);
        None
    };
    let Some(extension) = path.rsplit_once('.').map(|(_, ext)| ext.to_owned()) else {
        return invalid("font path has no extension", diagnostics);
    };
    if !matches!(extension.as_str(), "woff2" | "woff" | "ttf" | "otf") {
        return invalid("font extension is not woff2, woff, ttf or otf", diagnostics);
    }
    let full = project.join(&path);
    let Ok(full) = full.canonicalize() else {
        return invalid("font file is unavailable", diagnostics);
    };
    if !full.starts_with(project_root) || !full.is_file() {
        return invalid(
            "font path escapes the project or is not a file",
            diagnostics,
        );
    }
    let Ok(bytes) = fs::read(&full) else {
        return invalid("font file could not be read", diagnostics);
    };
    let len = bytes.len() as u64;
    if len == 0 || len > MAX_FONT_BYTES || !font_magic_matches(&extension, &bytes) {
        return invalid(
            "font bytes are empty, oversized or do not match their extension",
            diagnostics,
        );
    }
    if *total_bytes + len > MAX_TOTAL_FONT_BYTES {
        return invalid(
            "project font assets exceed the bounded total size",
            diagnostics,
        );
    }
    *total_bytes += len;
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    let license = font_license(&bytes, &extension);
    let source = m::FontSource::Asset {
        path: path.clone(),
        asset: format!("asset-{sha256}.{extension}"),
        sha256,
        bytes: len,
        format,
        tech: Vec::new(),
        license,
    };
    cache.insert(path, Some(source.clone()));
    Some(source)
}

pub(super) fn remote_font_source(
    raw_url: &str,
    base: Option<&Url>,
    format: Option<String>,
    location: &m::Location,
    diagnostics: &mut Vec<m::Diagnostic>,
    cache: &mut BTreeMap<String, Option<m::FontSource>>,
    total_bytes: &mut u64,
) -> m::FontSource {
    let url_for_evidence = if let Some(base) = base {
        base.join(raw_url)
            .map(|u| u.to_string())
            .unwrap_or_else(|_| raw_url.to_owned())
    } else {
        raw_url.to_owned()
    };
    let evidence = |asset: Option<String>,
                    sha256: Option<String>,
                    bytes: Option<u64>,
                    retrieved_url: Option<String>,
                    license: Option<String>| {
        m::FontSource::External {
            url: url_for_evidence.clone(),
            format: format.clone(),
            tech: Vec::new(),
            asset,
            sha256,
            bytes,
            retrieved_url,
            license,
        }
    };
    if let Some(cached) = cache.get(&url_for_evidence) {
        return cached
            .clone()
            .unwrap_or_else(|| evidence(None, None, None, None, None));
    }
    let mut fail = |reason: String, diagnostics: &mut Vec<m::Diagnostic>| {
        font_diagnostic(
            diagnostics,
            location,
            format!("{url_for_evidence}: {reason}"),
        );
        cache.insert(url_for_evidence.clone(), None);
        evidence(None, None, None, None, None)
    };
    let url = match public_https_url(raw_url, base) {
        Ok(url) => url,
        Err(reason) => return fail(reason, diagnostics),
    };
    let resource = match fetch_public(&url, MAX_FONT_BYTES, remote::RequestMode::Cors) {
        Ok(resource) => resource,
        Err(reason) => return fail(reason, diagnostics),
    };
    let len = resource.bytes.len() as u64;
    let Some(extension) = font_extension(url.path(), format.as_deref(), &resource.bytes) else {
        return fail(
            "font extension or bytes are not woff2, woff, ttf or otf".into(),
            diagnostics,
        );
    };
    if !font_magic_matches(&extension, &resource.bytes) {
        return fail(
            "font bytes do not match their extension".into(),
            diagnostics,
        );
    }
    if *total_bytes + len > MAX_TOTAL_FONT_BYTES {
        return fail(
            "project font assets exceed the bounded total size".into(),
            diagnostics,
        );
    }
    *total_bytes += len;
    let license = font_license(&resource.bytes, &extension);
    let source = evidence(
        Some(format!("asset-{}.{extension}", resource.sha256)),
        Some(resource.sha256),
        Some(len),
        Some(resource.final_url),
        license,
    );
    cache.insert(url_for_evidence.clone(), Some(source.clone()));
    source
}
