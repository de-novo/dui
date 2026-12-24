//! Loads and verifies archived font files and keeps their decoded tables across measurement passes.

use super::font_data::{FontData, Plans};
use crate::expand_font_assets::{font_blob_matches, read_font_asset, recorded_font};
use dui_built_css::{woff, woff2::Tables};
use dui_core::source_model as sm;
use std::{collections::BTreeMap, path::Path, sync::Arc};

pub(super) const MAX_FACES: usize = 8;
const MAX_DECODED: usize = 16 * 1024 * 1024;

/// Reuse decoded tables and positive advances within one expansion. Each pass
/// independently verifies the current asset and resolves the current screen's faces.
pub(crate) struct FontSession<'a> {
    pub(crate) path: &'a Path,
    pub(super) execution_cache: Option<std::path::PathBuf>,
    runtime_fonts: BTreeMap<String, Vec<u8>>,
    pub(super) advances: BTreeMap<(String, u16, bool, String, String), f64>,
    decoded: BTreeMap<String, Arc<FontData>>,
}

impl<'a> FontSession<'a> {
    pub(crate) fn new(path: &'a Path) -> Self {
        Self {
            path,
            execution_cache: None,
            runtime_fonts: BTreeMap::new(),
            decoded: BTreeMap::new(),
            advances: BTreeMap::new(),
        }
    }
    pub(crate) fn executing(path: &'a Path) -> Self {
        Self {
            execution_cache: dui_built_css::remote::cache_root(),
            ..Self::new(path)
        }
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
    ) -> Option<(Loaded, bool)> {
        let source = ArchivedSource::of(face, records)?;
        let bytes = self.verified_bytes(&source)?;
        let (data, hit) = self.decode(source.sha256, bytes)?;
        let loaded = Loaded {
            data,
            plans: Plans::new(),
            digest: source.sha256.to_owned(),
        };
        Some((loaded, hit))
    }

    fn verified_bytes(&self, source: &ArchivedSource<'_>) -> Option<Vec<u8>> {
        let ArchivedSource {
            asset,
            bytes,
            sha256,
            external,
        } = *source;
        // Live execution carries exact bytes for fonts constructed through the runtime
        // Font Loading API. Verify those bytes by the same asset policy before use; stale
        // or malformed evidence falls back only to an already verified archive/cache copy.
        let runtime = self
            .runtime_fonts
            .get(sha256)
            .filter(|data| font_blob_matches(asset, bytes, data));
        // Live execution has not materialized its output yet. A standalone
        // archive must be self-contained and cannot consult a user's cache.
        let data = match (runtime, external, self.execution_cache.as_deref()) {
            (Some(data), _, _) => data.clone(),
            (None, true, Some(root)) => recorded_font(root, asset, bytes)?,
            _ => read_font_asset(self.path, asset)?,
        };
        (data.len() as u64 == bytes).then_some(data)
    }

    /// Verification precedes every cache lookup. Drop inactive faces under
    /// pressure so a previous screen cannot consume the current pass budget.
    fn decode(&mut self, sha256: &str, data: Vec<u8>) -> Option<(Arc<FontData>, bool)> {
        if let Some(font) = self.decoded.get(sha256) {
            return Some((Arc::clone(font), true));
        }
        let font = if data.starts_with(b"wOF2") {
            FontData::Woff2(Tables::parse(&data)?)
        } else if data.starts_with(b"wOFF") {
            FontData::Sfnt(woff::decode(&data)?)
        } else {
            FontData::Sfnt(data)
        };
        let fits = |cache: &BTreeMap<String, Arc<FontData>>| {
            cache.len() < MAX_FACES
                && cache.values().map(|item| item.size()).sum::<usize>() + font.size()
                    <= MAX_DECODED
        };
        if !fits(&self.decoded) {
            self.decoded.retain(|_, item| Arc::strong_count(item) > 1);
            if !fits(&self.decoded) {
                return None;
            }
        }
        let font = Arc::new(font);
        self.decoded.insert(sha256.to_owned(), Arc::clone(&font));
        Some((font, false))
    }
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

/// The archived file a face is loaded from, consistent with its recorded response.
struct ArchivedSource<'a> {
    asset: &'a str,
    bytes: u64,
    sha256: &'a str,
    external: bool,
}

impl<'a> ArchivedSource<'a> {
    fn of(face: &'a sm::FontFace, records: &[&sm::RemoteResource]) -> Option<Self> {
        let source = match face.sources.iter().find(|source| is_tried(source))? {
            sm::FontSource::Asset {
                asset,
                bytes,
                sha256,
                ..
            } => Self {
                asset,
                bytes: *bytes,
                sha256,
                external: false,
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
