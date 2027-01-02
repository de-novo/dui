//! Local and remote font files of a `src` descriptor, within the byte limits.

use super::license::font_license;
use super::url::{Url, public_https_url};
use dui_built_css::remote;
use dui_core::source_model as m;
use dui_core::source_model::font_magic_matches;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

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

/// Reads each font file once, within the total byte limit, and reports what it cannot read.
pub(super) struct FontFiles<'a> {
    project: &'a Path,
    pub(super) project_root: PathBuf,
    diagnostics: &'a mut Vec<m::Diagnostic>,
    cache: BTreeMap<String, Option<m::FontSource>>,
    total_bytes: u64,
}

impl<'a> FontFiles<'a> {
    pub(super) fn new(
        project: &'a Path,
        project_root: PathBuf,
        diagnostics: &'a mut Vec<m::Diagnostic>,
    ) -> Self {
        Self {
            project,
            project_root,
            diagnostics,
            cache: BTreeMap::new(),
            total_bytes: 0,
        }
    }

    pub(super) fn report(&mut self, location: &m::Location, message: String) {
        self.diagnostics.push(m::Diagnostic {
            code: "unsupported-font-resource".into(),
            message,
            location: Some(location.clone()),
        });
    }

    /// The places of the project where no font could be read.
    pub(super) fn missing(&self) -> Vec<String> {
        let places = self
            .cache
            .iter()
            .filter(|(place, source)| source.is_none() && !place.contains("://"));
        places.map(|(place, _)| place.clone()).collect()
    }

    fn count(&mut self, bytes: u64) -> Result<(), &'static str> {
        if self.total_bytes + bytes > MAX_TOTAL_FONT_BYTES {
            return Err("project font assets exceed the bounded total size");
        }
        self.total_bytes += bytes;
        Ok(())
    }

    /// The font file a stylesheet of the project names with a relative or root URL.
    pub(super) fn local(
        &mut self,
        css_path: &str,
        url: &str,
        format: Option<String>,
        location: &m::Location,
    ) -> Option<m::FontSource> {
        let path = normalize_local_path(css_path, url)?;
        self.local_file(path, format, location)
    }

    pub(super) fn local_file(
        &mut self,
        path: String,
        format: Option<String>,
        location: &m::Location,
    ) -> Option<m::FontSource> {
        if let Some(cached) = self.cache.get(&path) {
            return cached.clone();
        }
        let source = self.read_local(&path, format);
        if let Err(reason) = source {
            self.report(location, format!("{path}: {reason}"));
        }
        let source = source.ok();
        self.cache.insert(path, source.clone());
        source
    }

    fn read_local(
        &mut self,
        path: &str,
        format: Option<String>,
    ) -> Result<m::FontSource, &'static str> {
        let (_, extension) = path.rsplit_once('.').ok_or("font path has no extension")?;
        if !matches!(extension, "woff2" | "woff" | "ttf" | "otf") {
            return Err("font extension is not woff2, woff, ttf or otf");
        }
        let full = self
            .project
            .join(path)
            .canonicalize()
            .map_err(|_| "font file is unavailable")?;
        if !full.starts_with(&self.project_root) || !full.is_file() {
            return Err("font path escapes the project or is not a file");
        }
        let unreadable = "font file could not be read";
        let file = fs::File::open(full).map_err(|_| unreadable)?;
        let limit = MAX_FONT_BYTES.min(MAX_TOTAL_FONT_BYTES - self.total_bytes);
        let size = file.metadata().map_err(|_| unreadable)?.len();
        if size > MAX_FONT_BYTES {
            return Err("font bytes are empty, oversized or do not match their extension");
        }
        if size > limit {
            return Err("project font assets exceed the bounded total size");
        }
        let mut bytes = Vec::with_capacity(size as usize);
        file.take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| unreadable)?;
        let len = bytes.len() as u64;
        if len == 0 || len > MAX_FONT_BYTES || !font_magic_matches(extension, &bytes) {
            return Err("font bytes are empty, oversized or do not match their extension");
        }
        self.count(len)?;
        let sha256 = format!("{:x}", Sha256::digest(&bytes));
        Ok(m::FontSource::Asset {
            path: path.to_owned(),
            asset: format!("asset-{sha256}.{extension}"),
            sha256,
            bytes: len,
            format,
            tech: Vec::new(),
            license: font_license(&bytes, extension),
        })
    }

    /// The font file at a public URL. A file that cannot be read stays as its address alone.
    pub(super) fn remote(
        &mut self,
        raw_url: &str,
        base: Option<&Url>,
        format: Option<String>,
        location: &m::Location,
    ) -> m::FontSource {
        let url = base
            .and_then(|base| base.join(raw_url).ok())
            .map_or_else(|| raw_url.to_owned(), |url| url.to_string());
        let address = m::FontSource::External {
            url: url.clone(),
            format: format.clone(),
            tech: Vec::new(),
            asset: None,
            sha256: None,
            bytes: None,
            retrieved_url: None,
            license: None,
        };
        if let Some(cached) = self.cache.get(&url) {
            return cached.clone().unwrap_or(address);
        }
        let source = public_https_url(raw_url, base)
            .and_then(|public| self.fetch_remote(&public, url.clone(), format));
        if let Err(reason) = &source {
            self.report(location, format!("{url}: {reason}"));
        }
        let source = source.ok();
        self.cache.insert(url, source.clone());
        source.unwrap_or(address)
    }

    fn fetch_remote(
        &mut self,
        public: &Url,
        url: String,
        format: Option<String>,
    ) -> Result<m::FontSource, String> {
        let resource = fetch_public(public, MAX_FONT_BYTES, remote::RequestMode::Cors)?;
        let len = resource.bytes.len() as u64;
        let extension = font_extension(public.path(), format.as_deref(), &resource.bytes)
            .ok_or("font extension or bytes are not woff2, woff, ttf or otf")?;
        if !font_magic_matches(&extension, &resource.bytes) {
            return Err("font bytes do not match their extension".into());
        }
        self.count(len)?;
        Ok(m::FontSource::External {
            url,
            format,
            tech: Vec::new(),
            asset: Some(format!("asset-{}.{extension}", resource.sha256)),
            sha256: Some(resource.sha256),
            bytes: Some(len),
            retrieved_url: Some(resource.final_url),
            license: font_license(&resource.bytes, &extension),
        })
    }
}
