//! Loads and verifies archived font files and keeps their decoded tables across measurement passes.

use super::{
    Reason,
    font_data::{FontData, Plans},
    needed_faces::names_a_file,
};
use crate::expand_font_assets::{
    font_blob_matches, project_folder, read_font_asset, read_project_font, recorded_font,
};
use crate::served_fonts::FontServer;
use dui_built_css::{woff, woff2::Tables};
use dui_core::source_model as sm;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

pub(super) const MAX_FACES: usize = 8;
/// A font that the archive should have, or that can be installed. Its text has no known size.
pub(super) const UNKNOWN_FONT: Reason = "unavailable-asset";
/// A font that neither the project nor its running server has. A browser goes on without it.
pub(super) const MISSING_FONT: Reason = "missing-asset";
const MAX_DECODED: usize = 16 * 1024 * 1024;

/// Reuse decoded tables and positive advances within one expansion. Each pass
/// independently verifies the current asset and resolves the current screen's faces.
pub(crate) struct FontSession<'a> {
    pub(crate) path: &'a Path,
    pub(super) execution_cache: Option<PathBuf>,
    /// Where a font is that the project got after the run was made. Looked for once it is needed.
    project: OnceLock<Option<PathBuf>>,
    is_executing: bool,
    /// The running server that the page comes from.
    server: Option<FontServer>,
    runtime_fonts: BTreeMap<String, Vec<u8>>,
    pub(super) advances: BTreeMap<(String, u16, String, String), f64>,
    decoded: BTreeMap<String, Arc<FontData>>,
}

impl<'a> FontSession<'a> {
    pub(crate) fn new(path: &'a Path) -> Self {
        Self {
            path,
            execution_cache: None,
            project: OnceLock::new(),
            is_executing: false,
            server: None,
            runtime_fonts: BTreeMap::new(),
            decoded: BTreeMap::new(),
            advances: BTreeMap::new(),
        }
    }
    pub(crate) fn executing(path: &'a Path) -> Self {
        Self {
            execution_cache: dui_built_css::remote::cache_root(),
            is_executing: true,
            ..Self::new(path)
        }
    }

    /// Asks `server` for a font that a text needs and that no file of the project is.
    pub(crate) fn asking(self, server: Option<FontServer>) -> Self {
        Self { server, ..self }
    }

    /// Replace the exact runtime font byte evidence available to this measurement pass.
    /// The map is keyed by content hash and every use is verified again against the model's
    /// asset name, declared length, font magic and digest.
    pub(crate) fn set_runtime_fonts(&mut self, fonts: BTreeMap<String, Vec<u8>>) {
        self.runtime_fonts = fonts;
    }

    /// The decoded face and whether an earlier pass had already decoded it.
    pub(super) fn load(
        &mut self,
        face: &sm::FontFace,
        records: &[&sm::RemoteResource],
    ) -> Result<(Loaded, bool), Reason> {
        let without = match self.server {
            Some(_) if names_a_file(face) => MISSING_FONT,
            Some(_) | None => UNKNOWN_FONT,
        };
        let (digest, bytes) = self.file_of(face, records).ok_or(without)?;
        let (data, hit) = self.decode(&digest, bytes, without)?;
        let loaded = Loaded {
            data,
            plans: Plans::default(),
            digest,
        };
        Ok((loaded, hit))
    }

    /// The same without a place among the few faces that are kept for measuring.
    pub(super) fn read(
        &mut self,
        face: &sm::FontFace,
        records: &[&sm::RemoteResource],
    ) -> Option<FontData> {
        let (_, bytes) = self.file_of(face, records)?;
        decoded(bytes)
    }

    /// The digest and the bytes of the file that `face` is loaded from.
    fn file_of(
        &self,
        face: &sm::FontFace,
        records: &[&sm::RemoteResource],
    ) -> Option<(String, Vec<u8>)> {
        let mut tried = face.sources.iter().filter(|source| is_tried(source));
        // The page of a running server is drawn by a viewer that goes on to the next entry.
        let mut entries = match self.server {
            Some(_) => tried.collect::<Vec<_>>(),
            None => tried.next().into_iter().collect(),
        }
        .into_iter();
        entries.find_map(|source| self.file_at(source, records))
    }

    fn file_at(
        &self,
        source: &sm::FontSource,
        records: &[&sm::RemoteResource],
    ) -> Option<(String, Vec<u8>)> {
        let served = self.server.as_ref().and_then(|server| server.font(source));
        let served = served.and_then(Result::ok);
        let served = served.map(|font| font.source(None, Vec::new()));
        let source = ArchivedSource::of(served.as_ref().unwrap_or(source), records)?;
        let bytes = self.verified_bytes(&source)?;
        Some((source.sha256.to_owned(), bytes))
    }

    fn verified_bytes(&self, source: &ArchivedSource<'_>) -> Option<Vec<u8>> {
        let ArchivedSource {
            asset,
            bytes,
            sha256,
            external,
            path,
        } = *source;
        // Live execution carries exact bytes for fonts constructed through the runtime
        // Font Loading API. Verify those bytes by the same asset policy before use; stale
        // or malformed evidence falls back only to an already verified archive/cache copy.
        let runtime = self
            .runtime_fonts
            .get(sha256)
            .filter(|data| font_blob_matches(asset, bytes, data));
        // Live execution has not materialized its output yet. A standalone
        // archive must be self-contained and cannot consult a user's cache or project.
        let data = match (runtime, external, self.execution_cache.as_deref()) {
            (Some(data), _, _) => data.clone(),
            (None, true, Some(root)) => recorded_font(root, asset, bytes)?,
            _ => read_font_asset(self.path, asset)
                .or_else(|| read_project_font(self.project()?, path?, asset, bytes))
                .or_else(|| recorded_font(self.execution_cache.as_deref()?, asset, bytes))?,
        };
        (data.len() as u64 == bytes).then_some(data)
    }

    fn project(&self) -> Option<&Path> {
        let find = || project_folder(self.path).filter(|_| self.is_executing);
        self.project.get_or_init(find).as_deref()
    }

    /// Verification precedes every cache lookup. Drop inactive faces under
    /// pressure so a previous screen cannot consume the current pass budget.
    fn decode(
        &mut self,
        sha256: &str,
        data: Vec<u8>,
        broken: Reason,
    ) -> Result<(Arc<FontData>, bool), Reason> {
        if let Some(font) = self.decoded.get(sha256) {
            return Ok((Arc::clone(font), true));
        }
        let font = decoded(data).ok_or(broken)?;
        let fits = |cache: &BTreeMap<String, Arc<FontData>>| {
            cache.len() < MAX_FACES
                && cache.values().map(|item| item.size()).sum::<usize>() + font.size()
                    <= MAX_DECODED
        };
        if !fits(&self.decoded) {
            self.decoded.retain(|_, item| Arc::strong_count(item) > 1);
            if !fits(&self.decoded) {
                return Err(UNKNOWN_FONT);
            }
        }
        let font = Arc::new(font);
        self.decoded.insert(sha256.to_owned(), Arc::clone(&font));
        Ok((font, false))
    }
}

fn decoded(data: Vec<u8>) -> Option<FontData> {
    Some(FontData(if data.starts_with(b"wOF2") {
        Tables::parse(&data)?.into_shaping_data()
    } else if data.starts_with(b"wOFF") {
        woff::decode(&data)?
    } else {
        data
    }))
}

/// Whether a browser tries this entry of `src`. It loads the first one of those
/// (CSS Fonts 4 §4.3), so a later entry never stands in for one the archive lacks.
fn is_tried(source: &sm::FontSource) -> bool {
    let (format, tech) = match source {
        sm::FontSource::Local { .. } => return true,
        sm::FontSource::Asset { format, tech, .. }
        | sm::FontSource::Unavailable { format, tech, .. }
        | sm::FontSource::External { format, tech, .. } => (format, tech),
    };
    format.as_deref().is_none_or(sm::font_format_supported)
        && tech.iter().all(|tech| sm::font_tech_supported(tech))
}

/// The archived file of an entry, consistent with its recorded response.
struct ArchivedSource<'a> {
    asset: &'a str,
    bytes: u64,
    sha256: &'a str,
    external: bool,
    /// Where the project has it.
    path: Option<&'a str>,
}

impl<'a> ArchivedSource<'a> {
    fn of(source: &'a sm::FontSource, records: &[&sm::RemoteResource]) -> Option<Self> {
        let source = match source {
            sm::FontSource::Asset {
                path,
                asset,
                bytes,
                sha256,
                ..
            } => Self {
                asset,
                bytes: *bytes,
                sha256,
                external: false,
                path: Some(path),
            },
            sm::FontSource::External {
                url,
                format,
                asset: Some(asset),
                bytes: Some(bytes),
                sha256: Some(sha256),
                retrieved_url: Some(final_url),
                ..
            } => {
                let mut matches = records
                    .iter()
                    .filter(|r| r.kind == sm::RemoteResourceKind::Font && &r.url == url);
                let record = matches.next()?;
                let (ext, hint) = crate::remote_resources::font_container(record)?;
                if matches.next().is_some()
                    || !url.starts_with("https://")
                    || !final_url.starts_with("https://")
                    || &record.final_url != final_url
                    || &record.sha256 != sha256
                    || record.bytes != *bytes
                    || record.access_control_allow_origin.as_deref() != Some("*")
                    || *asset != format!("asset-{sha256}.{ext}")
                    || format
                        .as_ref()
                        .is_some_and(|f| !f.eq_ignore_ascii_case(hint))
                {
                    return None;
                }
                Self {
                    asset,
                    bytes: *bytes,
                    sha256,
                    external: true,
                    path: None,
                }
            }
            _ => return None,
        };
        (source.asset.strip_prefix("asset-")?.split_once('.')?.0 == source.sha256).then_some(source)
    }
}

pub(super) struct Loaded {
    pub(super) data: Arc<FontData>,
    pub(super) plans: Plans,
    pub(super) digest: String,
}
