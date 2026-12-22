//! Loads and verifies archived font files and keeps their decoded tables across measurement passes.

use super::font_data::{FontData, Plans};
use crate::expand_font_assets::{font_blob_matches, read_font_asset, recorded_font};
use dui_built_css::woff2::Tables;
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

    pub(super) fn load(
        &mut self,
        face: &sm::FontFace,
        records: &[&sm::RemoteResource],
    ) -> Option<(Loaded, bool)> {
        let (asset, bytes, sha256, external) = match face.sources.as_slice() {
            [
                sm::FontSource::Asset {
                    asset,
                    bytes,
                    sha256,
                    ..
                },
            ] => (asset, bytes, sha256, false),
            [
                sm::FontSource::External {
                    url,
                    format,
                    asset: Some(asset),
                    bytes: Some(bytes),
                    sha256: Some(sha256),
                    retrieved_url: Some(final_url),
                    ..
                },
            ] => {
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
                (asset, bytes, sha256, true)
            }
            _ => return None,
        };
        if asset.strip_prefix("asset-")?.split_once('.')?.0 != sha256 {
            return None;
        }
        // Live execution carries exact bytes for fonts constructed through the runtime
        // Font Loading API. Verify those bytes by the same asset policy before use; stale
        // or malformed evidence falls back only to an already verified archive/cache copy.
        let runtime = self
            .runtime_fonts
            .get(sha256)
            .filter(|data| font_blob_matches(asset, *bytes, data));
        // Live execution has not materialized its output yet. A standalone
        // archive must be self-contained and cannot consult a user's cache.
        let data = match (runtime, external, self.execution_cache.as_deref()) {
            (Some(data), _, _) => data.clone(),
            (None, true, Some(root)) => recorded_font(root, asset, *bytes)?,
            _ => read_font_asset(self.path, asset)?,
        };
        if data.len() as u64 != *bytes {
            return None;
        }
        // Verification precedes every cache lookup. Drop inactive faces under
        // pressure so a previous screen cannot consume the current pass budget.
        let (data, hit) = if let Some(font) = self.decoded.get(sha256) {
            (Arc::clone(font), true)
        } else {
            let font = if data.starts_with(b"wOF2") {
                FontData::Woff2(Tables::parse(&data)?)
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
            self.decoded.insert(sha256.clone(), Arc::clone(&font));
            (font, false)
        };
        Some((
            Loaded {
                data,
                plans: Plans::new(),
                digest: sha256.clone(),
            },
            hit,
        ))
    }
}

pub(super) struct Loaded {
    pub(super) data: Arc<FontData>,
    pub(super) plans: Plans,
    pub(super) digest: String,
}
