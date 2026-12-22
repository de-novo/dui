//! Measure runs only when the selected screen proves a unique face for each character.
//! This refines advances, never font loading history, visibility or scroll authority.
use crate::expand_font_assets::{font_blob_matches, read_font_asset, recorded_font};
use dui_built_css::woff2::Tables;
use dui_core::source_model as sm;
use dui_layout::{
    DeterministicTextMeasurer, FontMetrics, TextFont, TextMeasure, TextMeasurer, TextStyle,
    inline_leading_metrics, measure_with_advances_and_normal_metrics,
};
use rustybuzz::ttf_parser::{Face, PlatformId, RawFaceTables, Tag};
use std::{collections::BTreeMap, path::Path, sync::Arc};

const MAX_FACES: usize = 8;
const MAX_DECODED: usize = 16 * 1024 * 1024;
const MAX_RUN_BYTES: usize = 512;
const MAX_SHAPES: usize = 4096;

type Plans = BTreeMap<(u16, rustybuzz::Script, String), rustybuzz::ShapePlan>;

/// Resolved shaping inputs of one text style: the union feature map and the
/// variation axis requests of the source model, canonically ordered. `key` is the
/// exact identity of both lists for the per-pass shape caches.
struct Shaping {
    features: Vec<sm::FontFeatureSetting>,
    axes: Vec<sm::FontVariationAxis>,
    key: String,
}

impl Shaping {
    fn new(font: &TextFont) -> Self {
        let mut features = font.features.clone();
        features.sort_by(|left, right| left.tag.cmp(&right.tag));
        features.dedup_by(|left, right| left.tag == right.tag);
        let mut axes = font.variation_axes.clone();
        axes.sort_by(|left, right| left.tag.cmp(&right.tag));
        axes.dedup_by(|left, right| left.tag == right.tag);
        let mut key = String::new();
        for setting in &features {
            key.push_str(&setting.tag);
            key.push('=');
            key.push_str(&setting.value.to_string());
            key.push(';');
        }
        key.push('|');
        for axis in &axes {
            key.push_str(&axis.tag);
            key.push('=');
            key.push_str(&axis.value.to_bits().to_string());
            key.push(';');
        }
        Self {
            features,
            axes,
            key,
        }
    }

    fn rustybuzz_features(&self) -> Vec<rustybuzz::Feature> {
        self.features
            .iter()
            .filter_map(|setting| {
                let bytes: &[u8; 4] = setting.tag.as_bytes().try_into().ok()?;
                Some(rustybuzz::Feature::new(
                    Tag::from_bytes(bytes),
                    setting.value,
                    ..,
                ))
            })
            .collect()
    }
}

enum FontData {
    Sfnt(Vec<u8>),
    Woff2(Tables),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct VerticalMetrics {
    ascent: f64,
    descent: f64,
    line_gap: f64,
}

impl VerticalMetrics {
    fn scaled_ascent(self, size: f64) -> f64 {
        self.ascent * size
    }

    fn scaled_descent(self, size: f64) -> f64 {
        self.descent * size
    }

    fn rounded_ascent(self, size: f64) -> f64 {
        self.scaled_ascent(size).round()
    }

    fn rounded_descent(self, size: f64) -> f64 {
        self.scaled_descent(size).round()
    }

    fn normal_line_height(self, size: f64) -> f64 {
        self.rounded_ascent(size) + self.rounded_descent(size) + (self.line_gap * size).round()
    }
}

fn family_name_record_is_exactly_adjusted(
    platform_id: PlatformId,
    encoding_id: u16,
    raw: &[u8],
) -> (bool, bool) {
    if raw.is_empty() {
        return (false, false);
    }
    let exact = |text: &str| matches!(text, "Times" | "Helvetica" | "Courier");
    let mac_roman = platform_id == PlatformId::Macintosh && encoding_id == 0;
    let unicode_encoded = matches!(platform_id, PlatformId::Unicode | PlatformId::Iso)
        || (platform_id == PlatformId::Windows && matches!(encoding_id, 0 | 1 | 10));
    if mac_roman {
        // Mac Roman assigns a character to every byte. Only ASCII bytes can
        // spell one of the exact legacy names; any other byte is still a
        // non-empty localized family name and therefore remains decisive.
        return match std::str::from_utf8(raw) {
            Ok(text) => (true, exact(text)),
            Err(_) => (true, false),
        };
    }
    if unicode_encoded {
        if !raw.len().is_multiple_of(2) {
            return (true, false);
        }
        let (pairs, _) = raw.as_chunks::<2>();
        let units = pairs
            .iter()
            .map(|pair| u16::from_be_bytes(*pair))
            .collect::<Vec<_>>();
        return match String::from_utf16(&units) {
            Ok(text) => (!text.is_empty(), exact(&text)),
            Err(_) => (true, false),
        };
    }
    (false, false)
}

fn first_family_name_is_platform_adjusted(face: &Face<'_>, system_backend: bool) -> bool {
    let ids: &[u16] = if system_backend { &[1, 16, 21] } else { &[1] };
    for id in ids {
        for name in face.names() {
            if name.name_id != *id {
                continue;
            }
            let (non_empty, exact) = family_name_record_is_exactly_adjusted(
                name.platform_id,
                name.encoding_id,
                name.name,
            );
            if non_empty {
                return exact;
            }
        }
    }
    false
}

impl FontData {
    fn size(&self) -> usize {
        match self {
            Self::Sfnt(bytes) => bytes.len(),
            Self::Woff2(t) => t.decoded_len(),
        }
    }

    fn face(&self) -> Option<Face<'_>> {
        match self {
            Self::Sfnt(data) => Face::parse(data, 0).ok(),
            Self::Woff2(t) => Face::from_raw_tables(RawFaceTables {
                head: t.get(b"head")?,
                hhea: t.get(b"hhea")?,
                maxp: t.get(b"maxp")?,
                hmtx: t.get(b"hmtx"),
                cmap: t.get(b"cmap"),
                os2: t.get(b"OS/2"),
                kern: t.get(b"kern"),
                gdef: t.get(b"GDEF"),
                gpos: t.get(b"GPOS"),
                gsub: t.get(b"GSUB"),
                fvar: t.get(b"fvar"),
                avar: t.get(b"avar"),
                hvar: t.get(b"HVAR"),
                mvar: t.get(b"MVAR"),
                name: t.get(b"name"),
                ..Default::default()
            })
            .ok(),
        }
    }

    fn raw_table(&self, wanted: &[u8; 4]) -> Option<&[u8]> {
        match self {
            Self::Sfnt(data) => {
                let be16 = |offset: usize| -> Option<u16> {
                    Some(u16::from_be_bytes([
                        *data.get(offset)?,
                        *data.get(offset + 1)?,
                    ]))
                };
                let be32 = |offset: usize| -> Option<u32> {
                    Some(u32::from_be_bytes([
                        *data.get(offset)?,
                        *data.get(offset + 1)?,
                        *data.get(offset + 2)?,
                        *data.get(offset + 3)?,
                    ]))
                };
                let base = if data.first_chunk::<4>() == Some(b"ttcf") {
                    usize::try_from(be32(12)?).ok()?
                } else {
                    0
                };
                let count = usize::from(be16(base + 4)?);
                for index in 0..count {
                    let record = base + 12 + index.checked_mul(16)?;
                    if data.get(record..record + 4)? == wanted {
                        let start = usize::try_from(be32(record + 8)?).ok()?;
                        let len = usize::try_from(be32(record + 12)?).ok()?;
                        return data.get(start..start.checked_add(len)?);
                    }
                }
                None
            }
            Self::Woff2(tables) => tables.get(wanted),
        }
    }

    fn uses_non_system_metrics_backend(&self) -> bool {
        let colr = self.raw_table(b"COLR").is_some_and(|colr| {
            let version = colr
                .first_chunk::<2>()
                .map(|bytes| u16::from_be_bytes(*bytes));
            colr.len() >= 14 && matches!(version, Some(0 | 1))
        });
        let cbdt_cblc = self.raw_table(b"CBDT").is_some() && self.raw_table(b"CBLC").is_some();
        let avar2 = self.raw_table(b"avar").is_some_and(|avar| {
            avar.first_chunk::<2>()
                .is_some_and(|major| u16::from_be_bytes(*major) >= 2)
        });
        colr || cbdt_cblc || avar2 || self.raw_table(b"CFF2").is_some()
    }

    fn face_for_shaping(
        &self,
        weight: u16,
        variable: bool,
        axes: &[sm::FontVariationAxis],
    ) -> Option<Face<'_>> {
        let mut face = self.face()?;
        let tag = Tag::from_bytes(b"wght");
        let wght_requested = axes.iter().any(|axis| axis.tag == "wght");
        if !wght_requested {
            // Legacy weight instantiation before the axis map existed: the strict
            // range proof stays exactly as it was. A wght entry in the resolved
            // axis map replaces it with the spec clamping rule below because the
            // map value is the shaping request browsers instantiate.
            if let Some(axis) = face
                .variation_axes()
                .into_iter()
                .find(|axis| axis.tag == tag)
            {
                let value = f32::from(weight);
                if !(axis.min_value..=axis.max_value).contains(&value)
                    || (value != axis.def_value && face.tables().hvar.is_none())
                {
                    return None;
                }
                face.set_variation(tag, value)?;
            } else if variable {
                return None;
            }
        }
        for axis_request in axes {
            let bytes: &[u8; 4] = axis_request.tag.as_bytes().try_into().ok()?;
            let tag = Tag::from_bytes(bytes);
            let Some(fvar_axis) = face
                .variation_axes()
                .into_iter()
                .find(|axis| axis.tag == tag)
            else {
                // Browsers ignore variation axes the font does not provide, so the
                // measurement without that axis is exactly what they shape. A weight
                // request on a face selected as variable is the one exception: it
                // keeps the legacy unproven rejection because the face cannot carry
                // the weight the selection proof requires.
                if axis_request.tag == "wght" && variable {
                    return None;
                }
                continue;
            };
            if !axis_request.value.is_finite() {
                return None;
            }
            // CSS Fonts 4 §7.4: variation values are clamped to the axis range the
            // font declares, after which instantiation is exact font machinery.
            let value = (axis_request.value as f32).clamp(fvar_axis.min_value, fvar_axis.max_value);
            if value != fvar_axis.def_value && face.tables().hvar.is_none() {
                // Without HVAR the harness cannot prove how instantiation changes
                // advances (gvar phantom-point variation is outside its proof), so
                // a non-default instance is unproven rather than estimated.
                return None;
            }
            face.set_variation(tag, value)?;
        }
        Some(face)
    }

    fn vertical_metrics(
        &self,
        weight: u16,
        variable: bool,
        axes: &[sm::FontVariationAxis],
    ) -> Result<VerticalMetrics, &'static str> {
        let face = self
            .face_for_shaping(weight, variable, axes)
            .ok_or("unsupported-vertical-metrics")?;
        let units = f64::from(face.units_per_em());
        if units <= 0.0 {
            return Err("unsupported-vertical-metrics");
        }
        let non_system_backend = self.uses_non_system_metrics_backend();
        // One platform adjusts the ascent of font data whose own family-name
        // record is one of three exact legacy names. Name-keyed metric values
        // are outside the font-table rule implemented here, so such a face has
        // no proven normal line height rather than a deliberately wrong one.
        let has_adjusted_family_name =
            first_family_name_is_platform_adjusted(&face, !non_system_backend);
        if has_adjusted_family_name {
            return Err("platform-metric-adjustment");
        }
        let non_default_variation_mvar = face.has_non_default_variation_coordinates()
            && face.tables().mvar.is_some_and(|mvar| {
                [b"hasc", b"hdsc", b"hlgp"].into_iter().any(|tag| {
                    mvar.metric_offset(Tag::from_bytes(tag), face.variation_coordinates())
                        .is_some_and(|delta| delta != 0.0)
                })
            });
        if !non_system_backend && non_default_variation_mvar {
            return Err("variable-vertical-metrics");
        }

        let hhea = face.tables().hhea;
        let (mut ascent, mut descent, mut line_gap) = if non_system_backend {
            // Color, CFF2, and avar2 web faces use the platform-independent
            // metric source order; conventional faces on macOS use the
            // horizontal header directly.
            let os2 = face.tables().os2;
            let hhea_values = (
                f64::from(hhea.ascender),
                f64::from(hhea.descender),
                f64::from(hhea.line_gap),
            );
            let typo_values = os2.map(|os2| {
                (
                    f64::from(os2.typographic_ascender()),
                    f64::from(os2.typographic_descender()),
                    f64::from(os2.typographic_line_gap()),
                )
            });
            let use_typo_metrics = os2.is_some_and(|os2| os2.use_typographic_metrics());
            let mut values = if use_typo_metrics {
                typo_values.unwrap_or(hhea_values)
            } else {
                hhea_values
            };
            if !use_typo_metrics && values.0 == 0.0 && values.1 == 0.0 {
                values = match typo_values {
                    Some(typo) if typo.0 != 0.0 || typo.1 != 0.0 => typo,
                    _ => os2.map_or(values, |os2| {
                        (
                            f64::from(os2.windows_ascender()),
                            f64::from(os2.windows_descender()),
                            0.0,
                        )
                    }),
                };
            }
            values
        } else {
            (
                f64::from(hhea.ascender),
                f64::from(hhea.descender),
                f64::from(hhea.line_gap),
            )
        };
        if non_system_backend
            && !face.variation_coordinates().is_empty()
            && let Some(mvar) = face.tables().mvar
        {
            for (tag, value) in [
                (b"hasc", &mut ascent),
                (b"hdsc", &mut descent),
                (b"hlgp", &mut line_gap),
            ] {
                if let Some(delta) =
                    mvar.metric_offset(Tag::from_bytes(tag), face.variation_coordinates())
                {
                    *value += f64::from(delta);
                }
            }
        }
        if non_system_backend {
            ascent = ascent.abs();
            descent = -descent.abs();
        }
        Ok(VerticalMetrics {
            ascent: ascent / units,
            descent: -descent / units,
            line_gap: line_gap / units,
        })
    }

    fn advance(
        &self,
        text: &str,
        weight: u16,
        variable: bool,
        shaping: &Shaping,
        plans: &mut Plans,
    ) -> Option<f64> {
        let face = self.face_for_shaping(weight, variable, &shaping.axes)?;
        face.tables().hmtx?;
        let units = f64::from(face.units_per_em());
        let mut buf = rustybuzz::UnicodeBuffer::new();
        buf.push_str(text);
        buf.guess_segment_properties();
        let face = rustybuzz::Face::from_face(face);
        let features = shaping.rustybuzz_features();
        // Supported runs are left-to-right without language overrides. Feature
        // overrides come from the resolved union feature map; absent features keep
        // the shaper defaults exactly like the browser's HarfBuzz shaping.
        // Reuse the OpenType lookup plan across words and wrapping prefixes.
        let key = (weight, buf.script(), shaping.key.clone());
        let shaped = if plans.len() < 16 || plans.contains_key(&key) {
            let plan = plans.entry(key).or_insert_with(|| {
                rustybuzz::ShapePlan::new(
                    &face,
                    buf.direction(),
                    Some(buf.script()),
                    None,
                    &features,
                )
            });
            rustybuzz::shape_with_plan(&face, plan, buf)
        } else {
            rustybuzz::shape(&face, &features, buf)
        };
        if shaped.is_empty() || shaped.glyph_infos().iter().any(|info| info.glyph_id == 0) {
            return None;
        }
        let total = shaped
            .glyph_positions()
            .iter()
            .map(|p| f64::from(p.x_advance))
            .sum::<f64>();
        (total > 0.0).then_some(total / units)
    }
}

fn unicode_range(raw: &str) -> Option<(u32, u32)> {
    let value = raw
        .trim()
        .strip_prefix("U+")
        .or_else(|| raw.trim().strip_prefix("u+"))?;
    let hex = |v: &str| {
        if !(1..=6).contains(&v.len()) || !v.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(v, 16).ok()
    };
    let (start, end) = if let Some((low, high)) = value.split_once('-') {
        (hex(low)?, hex(high)?)
    } else if value.ends_with('?') {
        if value.trim_end_matches('?').contains('?') {
            return None;
        }
        (
            hex(&value.replace('?', "0"))?,
            hex(&value.replace('?', "f"))?,
        )
    } else {
        let point = hex(value)?;
        (point, point)
    };
    (start <= end && end <= 0x10ffff).then_some((start, end))
}

fn weights(raw: &str) -> Option<(u16, u16)> {
    let mut parts = raw.split_ascii_whitespace();
    let weight = |v: &str| match v {
        "normal" => Some(400),
        "bold" => Some(700),
        _ => v.parse::<u16>().ok().filter(|n| (1..=1000).contains(n)),
    };
    let low = weight(parts.next()?)?;
    let high = match parts.next() {
        Some(v) => weight(v)?,
        None => low,
    };
    (low <= high && parts.next().is_none()).then_some((low, high))
}

struct Candidate<'a> {
    index: usize,
    face: &'a sm::FontFace,
    ranges: Option<Vec<(u32, u32)>>,
    weight: Option<(u16, u16)>,
}

/// Reuse decoded tables and positive advances within one expansion. Each pass
/// independently verifies the current asset and resolves the current screen's faces.
pub(crate) struct FontSession<'a> {
    pub(crate) path: &'a Path,
    execution_cache: Option<std::path::PathBuf>,
    runtime_fonts: BTreeMap<String, Vec<u8>>,
    advances: BTreeMap<(String, u16, bool, String, String), f64>,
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

    fn load(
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

type Reason = &'static str;

#[derive(Clone, Copy)]
struct RunWidth {
    em: f64,
    secondary: bool,
}

#[derive(Clone, Copy)]
struct ScaledVerticalMetrics {
    ascent: f64,
    descent: f64,
    line_height: f64,
}

struct PreparedLineMetrics {
    base: ScaledVerticalMetrics,
    faces: BTreeMap<usize, ScaledVerticalMetrics>,
    choices: BTreeMap<char, usize>,
}

impl PreparedLineMetrics {
    fn for_line(&self, line: &str) -> Option<ScaledVerticalMetrics> {
        let leaded = |metrics: ScaledVerticalMetrics| {
            inline_leading_metrics(metrics.ascent, metrics.descent, metrics.line_height)
        };
        let (mut ascent, mut descent) = leaded(self.base);
        for ch in line.chars() {
            let index = self.choices.get(&ch)?;
            let face = self.faces.get(index)?;
            let (face_ascent, face_descent) = leaded(*face);
            ascent = ascent.max(face_ascent);
            descent = descent.max(face_descent);
        }
        Some(ScaledVerticalMetrics {
            ascent,
            descent,
            line_height: ascent + descent,
        })
    }
}

#[derive(Clone, Copy)]
enum FirstAvailableVertical {
    Metrics {
        choice: Choice,
        metrics: VerticalMetrics,
    },
    Deterministic,
    Unknown(Reason),
}

#[derive(Clone, Copy)]
enum NormalLineHeight {
    Archived(f64),
    Deterministic,
    Unknown(Reason),
}

/// Selection failures after the archive has named a face make its vertical
/// metrics unproven. Plain absence, unicode-range exclusion and missing glyph
/// coverage instead mean the browser would use unarchived font machinery, whose
/// deterministic fallback is the documented evidence in this harness.
fn archived_vertical_error(reason: Reason) -> bool {
    matches!(
        reason,
        "unsupported-weight"
            | "invalid-unicode-range"
            | "ambiguous-face"
            | "unverified-face"
            | "unsupported-style"
            | "face-limit"
            | "unavailable-asset"
            | "invalid-face"
            | "unverified-cmap"
            | "selection-limit"
            | "unsupported-vertical-metrics"
            | "platform-metric-adjustment"
            | "variable-vertical-metrics"
    )
}

#[derive(Clone, Copy)]
struct Choice {
    index: usize,
    variable: bool,
    secondary: bool,
}

struct Loaded {
    data: Arc<FontData>,
    plans: Plans,
    digest: String,
}

pub(crate) struct ArchiveText<'a, 's> {
    session: &'a mut FontSession<'s>,
    records: Vec<&'a sm::RemoteResource>,
    families: BTreeMap<String, Vec<Candidate<'a>>>,
    fonts: BTreeMap<usize, Option<Loaded>>,
    reused_assets: usize,
    choices: BTreeMap<(String, u16, char), Result<Choice, Reason>>,
    cache: BTreeMap<(usize, u16, String, String), Option<f64>>,
    runs: BTreeMap<(String, u16, String, String), Result<RunWidth, Reason>>,
    fallback: DeterministicTextMeasurer,
    shaped: usize,
    estimated: usize,
    secondary: usize,
    reused: usize,
    verified: usize,
    reasons: BTreeMap<Reason, usize>,
}

impl<'a, 's> ArchiveText<'a, 's> {
    pub(crate) fn new(model: &'a sm::SourceModel, session: &'a mut FontSession<'s>) -> Self {
        let mut families = BTreeMap::<String, Vec<Candidate>>::new();
        for (index, face) in model
            .document_style
            .iter()
            .flat_map(|doc| &doc.font_faces)
            .enumerate()
        {
            if face
                .screen_evidence
                .as_ref()
                .is_some_and(|s| s.status == sm::FontFaceScreenApplicability::DoesNotApply)
            {
                continue;
            }
            families
                .entry(face.family.to_ascii_lowercase())
                .or_default()
                .push(Candidate {
                    index,
                    face,
                    ranges: face
                        .unicode_range
                        .as_deref()
                        .unwrap_or("U+0-10FFFF")
                        .split(',')
                        .map(unicode_range)
                        .collect(),
                    weight: weights(face.weight.as_deref().unwrap_or("normal")),
                });
        }
        // Font provenance is recorded where its consumer produced it: the static document
        // style for build-stage intake, the executed document for runtime fetches. One cache
        // entry recorded identically in both places collapses; repeated or conflicting
        // records for one URL stay ambiguous and fail closed in the loader.
        let mut records = Vec::<&sm::RemoteResource>::new();
        for record in model
            .executed_document
            .iter()
            .flat_map(|doc| &doc.remote_resources)
        {
            records.push(record);
        }
        let executed = records.len();
        for record in model
            .document_style
            .iter()
            .flat_map(|doc| &doc.remote_resources)
        {
            if !records[..executed].contains(&record) {
                records.push(record);
            }
        }
        Self {
            session,
            records,
            families,
            fonts: BTreeMap::new(),
            reused_assets: 0,
            choices: BTreeMap::new(),
            cache: BTreeMap::new(),
            runs: BTreeMap::new(),
            fallback: Default::default(),
            shaped: 0,
            estimated: 0,
            secondary: 0,
            reused: 0,
            verified: 0,
            reasons: BTreeMap::new(),
        }
    }

    /// Recheck the whole run with archived advances, without the estimated
    /// fallback. A line fragment alone cannot establish the wrap decision.
    pub(crate) fn proves_wrapped_text(
        &mut self,
        text: &str,
        node: &dui_layout::BoxNode,
        slack: bool,
    ) -> bool {
        let Some(first) = node.text_lines.first() else {
            return false;
        };
        if first.style.line_height.is_none()
            || !node.text_lines.iter().all(|line| line.style == first.style)
        {
            return false;
        }
        let Ok(measured) = self.local(text, &first.style, Some(node.width)) else {
            return false;
        };
        if (measured.height - node.height).abs() <= 1e-3 {
            return true;
        }
        // Taffy stores widths as f32. Only undo a downward conversion when
        // the original archived advance is also the entire stored line.
        slack
            && node.text_lines.len() == 1
            && first.text == text
            && first.height == node.height
            && self.local(text, &first.style, None).is_ok_and(|natural| {
                // Fragment accumulation may differ by one f64 step.
                (natural.width == first.width
                    || natural.width.next_up() == first.width
                    || first.width.next_up() == natural.width)
                    && f64::from(first.width as f32) == node.width
                    && natural.height == node.height
                    && natural.width > node.width
                    && f64::from(natural.width as f32) == node.width
            })
    }

    pub(crate) fn estimated_advances_only(&self) -> bool {
        self.shaped == 0
    }

    pub(crate) fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "archivedRuns":self.shaped, "estimatedRuns":self.estimated,
            "secondaryRuns":self.secondary, "estimatedByReason":self.reasons,
            "uniqueShapes":self.cache.len(), "reusedShapes":self.reused,
            "shapingAttempts":self.cache.len()-self.reused, "verifiedAssets":self.verified,"reusedAssets":self.reused_assets,
        })
    }

    fn select(
        &mut self,
        family: &str,
        weight: u16,
        ch: char,
        require_glyph: bool,
    ) -> Result<Choice, Reason> {
        let families = dui_css::value::font_family_parts(family).ok_or("unsupported-family")?;
        let mut reason = "unavailable-family";
        for (position, name) in families.iter().enumerate() {
            if matches!(
                name.to_ascii_lowercase().as_str(),
                "sans-serif"
                    | "serif"
                    | "monospace"
                    | "system-ui"
                    | "cursive"
                    | "fantasy"
                    | "math"
                    | "emoji"
                    | "fangsong"
                    | "ui-sans-serif"
                    | "ui-serif"
                    | "ui-monospace"
                    | "ui-rounded"
            ) {
                return Err(reason);
            }
            let name = if name.starts_with(['"', '\'']) {
                &name[1..name.len() - 1]
            } else {
                name.as_str()
            };
            // An absent family may be installed outside this archive. Its absence
            // cannot prove a missing glyph or authorize a later family.
            let candidates = self
                .families
                .get(&name.to_ascii_lowercase())
                .ok_or(reason)?;
            let mut selected = None;
            let mut matching_style = false;
            let mut proven_style = false;
            for candidate in candidates {
                let face = candidate.face;
                let (low, high) = candidate.weight.ok_or("unsupported-weight")?;
                if !(low..=high).contains(&weight) || face.style.as_deref() == Some("italic") {
                    continue;
                }
                matching_style = true;
                let applies = face
                    .screen_evidence
                    .as_ref()
                    .is_some_and(|e| e.status == sm::FontFaceScreenApplicability::Applies);
                let supported = matches!(face.stretch.as_deref(), None | Some("normal" | "100%"))
                    && matches!(face.style.as_deref(), None | Some("normal"));
                proven_style |= applies && supported;
                let ranges = candidate.ranges.as_ref().ok_or("invalid-unicode-range")?;
                if !ranges.iter().any(|&(a, b)| (a..=b).contains(&(ch as u32))) {
                    continue;
                }
                if selected.is_some() {
                    return Err("ambiguous-face");
                }
                if !applies {
                    return Err("unverified-face");
                }
                if !supported {
                    return Err("unsupported-style");
                }
                selected = Some((candidate, low != high));
            }
            if !matching_style {
                return Err("unsupported-style");
            }
            let Some((candidate, variable)) = selected else {
                if !proven_style {
                    return Err("unverified-face");
                }
                reason = "unicode-excluded";
                continue;
            };
            let index = candidate.index;
            if self.fonts.len() >= MAX_FACES && !self.fonts.contains_key(&index) {
                return Err("face-limit");
            }
            let loaded = self
                .fonts
                .entry(index)
                .or_insert_with(|| {
                    let (loaded, hit) = self.session.load(candidate.face, &self.records)?;
                    self.verified += 1;
                    self.reused_assets += usize::from(hit);
                    Some(loaded)
                })
                .as_ref()
                .ok_or("unavailable-asset")?;
            let face = loaded.data.face().ok_or("invalid-face")?;
            let cmap = face.tables().cmap.ok_or("unverified-cmap")?;
            use rustybuzz::ttf_parser::cmap::Format;
            if !cmap.subtables.into_iter().any(|t| {
                t.is_unicode()
                    && !matches!(
                        t.format,
                        Format::MixedCoverage | Format::UnicodeVariationSequences(_)
                    )
            }) {
                return Err("unverified-cmap");
            }
            if require_glyph && face.glyph_index(ch).is_none_or(|id| id.0 == 0) {
                reason = "missing-glyph";
                continue;
            }
            return Ok(Choice {
                index,
                variable,
                secondary: position > 0,
            });
        }
        Err(reason)
    }

    fn advance(
        &mut self,
        choice: Choice,
        weight: u16,
        run: &str,
        shaping: &Shaping,
    ) -> Result<f64, Reason> {
        let key = (choice.index, weight, run.to_owned(), shaping.key.clone());
        if let Some(result) = self.cache.get(&key) {
            return result.ok_or("unsupported-shaping");
        }
        if self.cache.len() >= MAX_SHAPES {
            return Err("shape-limit");
        }
        let font = self
            .fonts
            .get_mut(&choice.index)
            .and_then(Option::as_mut)
            .ok_or("unavailable-asset")?;
        let shared = (
            font.digest.clone(),
            weight,
            choice.variable,
            run.to_owned(),
            shaping.key.clone(),
        );
        let result = if let Some(em) = self.session.advances.get(&shared) {
            self.reused += 1;
            Some(*em)
        } else {
            let em = font
                .data
                .advance(run, weight, choice.variable, shaping, &mut font.plans);
            if let Some(value) = em
                && self.session.advances.len() < MAX_SHAPES
            {
                self.session.advances.insert(shared, value);
            }
            em
        };
        self.cache.insert(key, result);
        result.ok_or("unsupported-shaping")
    }

    fn choice_for(&mut self, family: &str, weight: u16, ch: char) -> Result<Choice, Reason> {
        let key = (family.to_owned(), weight, ch);
        if let Some(cached) = self.choices.get(&key) {
            return *cached;
        }
        if self.choices.len() >= MAX_SHAPES {
            return Err("selection-limit");
        }
        let result = self.select(family, weight, ch, true);
        self.choices.insert(key, result);
        result
    }

    fn metrics_weight(&self, style: &TextStyle) -> Result<u16, Reason> {
        let font = &style.font;
        if self.families.is_empty() {
            return Err("unavailable-family");
        }
        if font.family.len() > MAX_RUN_BYTES
            || font.family.contains('\\')
            || font.italic
            || font.letter_spacing != 0.0
            || font.glyphs.is_some()
            || !font.size.is_finite()
            || font.weight.fract() != 0.0
            || !(1.0..=1000.0).contains(&font.weight)
        {
            return Err("unsupported-run");
        }
        Ok(font.weight as u16)
    }

    fn vertical_for_choice(
        &mut self,
        choice: Choice,
        weight: u16,
        axes: &[sm::FontVariationAxis],
    ) -> Result<VerticalMetrics, Reason> {
        let font = self
            .fonts
            .get(&choice.index)
            .and_then(Option::as_ref)
            .ok_or("unavailable-asset")?;
        font.data.vertical_metrics(weight, choice.variable, axes)
    }

    fn first_available_vertical(
        &mut self,
        family: &str,
        weight: u16,
        axes: &[sm::FontVariationAxis],
    ) -> FirstAvailableVertical {
        // CSS Fonts 4 defines the first available font by the U+0020
        // unicode-range match; whether that font actually has a space glyph
        // does not disqualify it.
        match self.select(family, weight, ' ', false) {
            Ok(choice) => match self.vertical_for_choice(choice, weight, axes) {
                Ok(metrics) => FirstAvailableVertical::Metrics { choice, metrics },
                Err(reason) => FirstAvailableVertical::Unknown(reason),
            },
            Err(reason) if archived_vertical_error(reason) => {
                FirstAvailableVertical::Unknown(reason)
            }
            Err(_) => FirstAvailableVertical::Deterministic,
        }
    }

    fn scaled_vertical(metrics: VerticalMetrics, size: f64) -> ScaledVerticalMetrics {
        ScaledVerticalMetrics {
            ascent: metrics.rounded_ascent(size),
            descent: metrics.rounded_descent(size),
            line_height: metrics.normal_line_height(size),
        }
    }

    fn prepare_line_metrics(
        &mut self,
        family: &str,
        weight: u16,
        text: &str,
        size: f64,
        axes: &[sm::FontVariationAxis],
    ) -> Result<PreparedLineMetrics, Reason> {
        let size = size.max(0.0);
        let deterministic_height = (size * 1.2).max(size);
        let mut faces = BTreeMap::new();
        let base = match self.first_available_vertical(family, weight, axes) {
            FirstAvailableVertical::Metrics { choice, metrics } => {
                let scaled = Self::scaled_vertical(metrics, size);
                faces.insert(choice.index, scaled);
                scaled
            }
            FirstAvailableVertical::Deterministic => ScaledVerticalMetrics {
                ascent: deterministic_height * 0.8,
                descent: deterministic_height * 0.2,
                line_height: deterministic_height,
            },
            FirstAvailableVertical::Unknown(reason) => return Err(reason),
        };
        let mut choices = BTreeMap::new();
        for ch in text.chars() {
            if choices.contains_key(&ch) {
                continue;
            }
            let choice = self.choice_for(family, weight, ch)?;
            choices.insert(ch, choice.index);
            if let std::collections::btree_map::Entry::Vacant(entry) = faces.entry(choice.index) {
                let metrics = self.vertical_for_choice(choice, weight, axes)?;
                entry.insert(Self::scaled_vertical(metrics, size));
            }
        }
        Ok(PreparedLineMetrics {
            base,
            faces,
            choices,
        })
    }

    fn normal_line_height_state(&mut self, style: &TextStyle) -> NormalLineHeight {
        let Ok(weight) = self.metrics_weight(style) else {
            return NormalLineHeight::Deterministic;
        };
        let size = style.font.size.max(0.0);
        match self.first_available_vertical(&style.font.family, weight, &style.font.variation_axes)
        {
            FirstAvailableVertical::Metrics { metrics, .. } => {
                NormalLineHeight::Archived(metrics.normal_line_height(size))
            }
            FirstAvailableVertical::Deterministic => NormalLineHeight::Deterministic,
            FirstAvailableVertical::Unknown(reason) => NormalLineHeight::Unknown(reason),
        }
    }

    // Widths are in em, independent of size and line height. Cache only within
    // this pass because the same family list can resolve differently next round.
    fn run_width(
        &mut self,
        family: &str,
        weight: u16,
        run: &str,
        shaping: &Shaping,
    ) -> Result<RunWidth, Reason> {
        let key = (
            family.to_owned(),
            weight,
            run.to_owned(),
            shaping.key.clone(),
        );
        if let Some(cached) = self.runs.get(&key) {
            return *cached;
        }
        let result = self.shape_spans(family, weight, run, shaping);
        if self.runs.len() < MAX_SHAPES {
            self.runs.insert(key, result);
        }
        result
    }

    fn shape_spans(
        &mut self,
        family: &str,
        weight: u16,
        run: &str,
        shaping: &Shaping,
    ) -> Result<RunWidth, Reason> {
        // Shape contiguous characters together to retain kerning and ligatures.
        let mut current: Option<Choice> = None;
        let mut start = 0;
        let mut total = 0.0;
        let mut secondary = false;
        for (offset, ch) in run.char_indices() {
            let choice = self.choice_for(family, weight, ch)?;
            secondary |= choice.secondary;
            if let Some(previous) = current
                && previous.index != choice.index
            {
                total += self.advance(previous, weight, &run[start..offset], shaping)?;
                start = offset;
            }
            current = Some(choice);
        }
        if let Some(last) = current {
            total += self.advance(last, weight, &run[start..], shaping)?;
        }
        Ok(RunWidth {
            em: total,
            secondary,
        })
    }

    fn local(
        &mut self,
        text: &str,
        style: &TextStyle,
        limit: Option<f64>,
    ) -> Result<TextMeasure, Reason> {
        let weight = self.metrics_weight(style)?;
        let font = &style.font;
        if text.is_empty()
            || text.len() > MAX_RUN_BYTES
            || !text.chars().all(|c| {
                matches!(c,' '..='~'|'가'..='힣')
                    || (c == '\u{a0}' && style.white_space == "pre" && limit.is_none())
            })
        {
            return Err("unsupported-run");
        }
        let shaping = Shaping::new(font);
        let line_metrics = style
            .line_height
            .is_none()
            .then(|| {
                self.prepare_line_metrics(&font.family, weight, text, font.size, &shaping.axes)
            })
            .transpose()?;
        let mut secondary = false;
        let mut failure = "unsupported-shaping";
        let result = measure_with_advances_and_normal_metrics(
            text,
            style,
            limit,
            |run| {
                // The wrapper can collapse a whitespace-only input to an empty
                // line. Verify the space for attribution but keep its width zero.
                let width = self
                    .run_width(
                        &font.family,
                        weight,
                        if run.is_empty() { " " } else { run },
                        &shaping,
                    )
                    .map_err(|reason| failure = reason)
                    .ok()?;
                secondary |= width.secondary;
                Some(if run.is_empty() {
                    0.0
                } else {
                    width.em * font.size
                })
            },
            |line| {
                line_metrics
                    .as_ref()
                    .and_then(|metrics| metrics.for_line(line))
                    .map(|metrics| (metrics.line_height, metrics.ascent))
            },
        )
        .ok_or(failure)?;
        self.secondary += usize::from(secondary);
        Ok(result)
    }
}

impl TextMeasurer for ArchiveText<'_, '_> {
    fn uniform_ascii_advance(&self, word: &str, style: &TextStyle) -> Option<f64> {
        // Match the whole-run fallback in local(). Shaping just the first
        // MAX_RUN_BYTES would mix two different fonts within one word.
        if self.families.is_empty() || word.len() > MAX_RUN_BYTES {
            return self.fallback.uniform_ascii_advance(word, style);
        }
        None
    }

    /// Another glyph is known by its other width.
    fn has_glyph_for(&mut self, feature: &str, ch: char, style: &TextStyle) -> bool {
        let Ok(weight) = self.metrics_weight(style) else {
            return false;
        };
        let mut asked = style.font.clone();
        asked.features.push(sm::FontFeatureSetting {
            tag: feature.into(),
            value: 1,
        });
        let text = ch.to_string();
        let mut width = |font: &TextFont| {
            self.run_width(&font.family, weight, &text, &Shaping::new(font))
                .map(|width| width.em)
        };
        match (width(&style.font), width(&asked)) {
            (Ok(plain), Ok(asked)) => plain != asked,
            _ => false,
        }
    }

    fn shaped_font_metrics(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        let weight = self.metrics_weight(style).ok()?;
        if text.len() > MAX_RUN_BYTES
            || !text.chars().all(|c| {
                matches!(c,' '..='~'|'가'..='힣') || (c == '\u{a0}' && style.white_space == "pre")
            })
        {
            return None;
        }
        let prepared = self
            .prepare_line_metrics(
                &style.font.family,
                weight,
                text,
                style.font.size,
                &style.font.variation_axes,
            )
            .ok()?;
        let metrics = prepared.for_line(text)?;
        Some((metrics.ascent, metrics.descent))
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        // When no proven archived face is the first available font, the run
        // belongs to the fallback measurer just like its measurement does.
        let Ok(weight) = self.metrics_weight(style) else {
            return self.fallback.first_available_font_metrics(style);
        };
        match self.first_available_vertical(&style.font.family, weight, &style.font.variation_axes)
        {
            FirstAvailableVertical::Metrics { metrics, .. } => {
                let size = style.font.size.max(0.0);
                Some((metrics.scaled_ascent(size), metrics.scaled_descent(size)))
            }
            FirstAvailableVertical::Unknown(_) => None,
            FirstAvailableVertical::Deterministic => {
                self.fallback.first_available_font_metrics(style)
            }
        }
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        let mut metrics = self.fallback.font_metrics(style);
        match self.normal_line_height_state(style) {
            NormalLineHeight::Archived(line_height) => {
                metrics.normal_line_height = Some(line_height);
            }
            NormalLineHeight::Deterministic => {}
            NormalLineHeight::Unknown(_) => {
                metrics.normal_line_height = None;
            }
        }
        metrics
    }

    fn normal_line_height_unknown_reason(&mut self, style: &TextStyle) -> Option<String> {
        let NormalLineHeight::Unknown(reason) = self.normal_line_height_state(style) else {
            return None;
        };
        Some(format!(
            "archived font normal line height is unknown: {reason}"
        ))
    }

    fn first_available_font_metrics_unknown_reason(&mut self, style: &TextStyle) -> Option<String> {
        let Ok(weight) = self.metrics_weight(style) else {
            return self
                .fallback
                .first_available_font_metrics_unknown_reason(style);
        };
        match self.first_available_vertical(&style.font.family, weight, &style.font.variation_axes)
        {
            FirstAvailableVertical::Unknown(reason) => Some(format!(
                "archived font vertical metrics are unknown: {reason}"
            )),
            FirstAvailableVertical::Deterministic => self
                .fallback
                .first_available_font_metrics_unknown_reason(style),
            FirstAvailableVertical::Metrics { .. } => None,
        }
    }

    fn measure(&mut self, text: &str, style: &TextStyle, limit: Option<f64>) -> TextMeasure {
        match self.local(text, style, limit) {
            Ok(result) => {
                self.shaped += 1;
                result
            }
            Err(reason) => {
                self.estimated += 1;
                *self.reasons.entry(reason).or_default() += 1;
                self.fallback.measure(text, style, limit)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sha2::{Digest, Sha256};

    fn ascii_cmap() -> Vec<u8> {
        let mut cmap = vec![0, 0, 0, 1, 0, 3, 0, 1, 0, 0, 0, 12, 0, 0, 1, 6, 0, 0];
        cmap.extend((0..256).map(|v| u8::from((32..127).contains(&v))));
        cmap
    }

    // Two glyphs, 1000 units per em, printable ASCII mapped to a 300-unit glyph.
    fn font() -> Vec<u8> {
        sfnt(ascii_cmap(), 300)
    }

    fn sfnt(cmap: Vec<u8>, advance: u16) -> Vec<u8> {
        sfnt_with_metrics(cmap, advance, 905, -212, 33)
    }

    fn name_table(family: &str) -> Vec<u8> {
        let encoded = family
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect::<Vec<_>>();
        let mut table = vec![0, 0, 0, 1, 0, 18];
        table.extend([0, 3, 0, 1, 4, 9, 0, 1]);
        table.extend((encoded.len() as u16).to_be_bytes());
        table.extend([0, 0]);
        table.extend(encoded);
        table
    }

    fn sfnt_with_metrics(
        cmap: Vec<u8>,
        advance: u16,
        ascender: i16,
        descender: i16,
        line_gap: i16,
    ) -> Vec<u8> {
        sfnt_with_metrics_and_family(cmap, advance, ascender, descender, line_gap, "Example")
    }

    fn sfnt_with_metrics_and_family(
        cmap: Vec<u8>,
        advance: u16,
        ascender: i16,
        descender: i16,
        line_gap: i16,
        family: &str,
    ) -> Vec<u8> {
        sfnt_with_tables(cmap, advance, ascender, descender, line_gap, family, &[])
    }

    #[allow(clippy::too_many_arguments)]
    fn sfnt_with_tables(
        cmap: Vec<u8>,
        advance: u16,
        ascender: i16,
        descender: i16,
        line_gap: i16,
        family: &str,
        extra_tables: &[(&'static [u8; 4], Vec<u8>)],
    ) -> Vec<u8> {
        let [high, low] = advance.to_be_bytes();
        let mut head = vec![0; 54];
        head[18..20].copy_from_slice(&1000u16.to_be_bytes());
        let mut hhea = vec![0; 36];
        hhea[4..6].copy_from_slice(&ascender.to_be_bytes());
        hhea[6..8].copy_from_slice(&descender.to_be_bytes());
        hhea[8..10].copy_from_slice(&line_gap.to_be_bytes());
        hhea[35] = 2;
        let mut tables = vec![
            (b"cmap", cmap),
            (b"head", head),
            (b"hhea", hhea),
            (b"hmtx", vec![0, 0, 0, 0, high, low, 0, 0]),
            (b"maxp", vec![0, 0, 80, 0, 0, 2]),
            (b"name", name_table(family)),
        ];
        tables.extend(
            extra_tables
                .iter()
                .map(|(tag, table)| (*tag, table.clone())),
        );
        let mut data = vec![0; 12 + 16 * tables.len()];
        data[1] = 1;
        data[5] = tables.len() as u8;
        for (i, (tag, table)) in tables.into_iter().enumerate() {
            let start = 12 + 16 * i;
            let offset = data.len() as u32;
            data[start..start + 4].copy_from_slice(tag);
            data[start + 8..start + 12].copy_from_slice(&offset.to_be_bytes());
            data[start + 12..start + 16].copy_from_slice(&(table.len() as u32).to_be_bytes());
            data.extend(table);
        }
        data
    }

    fn os2_table(use_typo_metrics: bool, typo: [i16; 3], win: [u16; 2]) -> Vec<u8> {
        let mut table = vec![0; 96];
        table[0..2].copy_from_slice(&4u16.to_be_bytes());
        table[62..64].copy_from_slice(&(u16::from(use_typo_metrics) << 7).to_be_bytes());
        for (offset, value) in [(68, typo[0]), (70, typo[1]), (72, typo[2])] {
            table[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
        }
        table[74..76].copy_from_slice(&win[0].to_be_bytes());
        table[76..78].copy_from_slice(&win[1].to_be_bytes());
        table
    }

    fn fixture_with_data(path: &Path, data: Vec<u8>) -> (serde_json::Value, TextStyle) {
        let sha = format!("{:x}", Sha256::digest(&data));
        let name = format!("asset-{sha}.ttf");
        std::fs::write(path.join(&name), &data).expect("write fixture");
        let model = json!({"schemaVersion":1,"extractor":{"name":"test","version":"0"},"files":[],
        "documentStyle":{"fontFaces":[{
            "id":"face","family":"Example","unicodeRange":"U+??",
            "screenEvidence":{"status":"applies"},
            "sources":[{"kind":"asset","path":"dist/font.ttf","asset":name,"sha256":sha,"bytes":data.len()}],
            "origin":"syntax","location":{"file":"dist/app.css","line":1,"column":1,"start":0,"end":1}
        }]}});
        let style = TextStyle {
            font: dui_layout::TextFont {
                family: "'Example', sans-serif".into(),
                size: 10.,
                weight: 400.,
                italic: false,
                letter_spacing: 0.,
                word_spacing: 0.0,
                features: Vec::new(),
                variation_axes: Vec::new(),
                variant_numeric: None,
                glyphs: None,
            },
            line_height: Some(12.),
            white_space: "normal".into(),
            overflow_wrap: "normal".into(),
        };
        (model, style)
    }

    fn fixture(path: &Path) -> (serde_json::Value, TextStyle) {
        fixture_with_data(path, font())
    }

    /// The synthetic fixture fonts of issue #1583 are generated by
    /// scripts/generate-font-shaping-fixtures.py and their Chrome widths are
    /// committed in reference-chrome.json. Every case measures one run with the
    /// resolved union feature and axis maps the expansion composition emits;
    /// the archive measurement must agree with the browser within 0.5px.
    #[test]
    fn chrome_reference_font_shaping_widths_match() {
        let dir = tempfile::tempdir().expect("dir");
        let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/font-shaping");
        let cases: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(fixture_dir.join("cases.json")).expect("cases"),
        )
        .expect("parse cases");
        let reference: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(fixture_dir.join("reference-chrome.json")).expect("reference"),
        )
        .expect("parse reference");
        let size = cases["fontSize"].as_f64().expect("fontSize");
        let mut faces = Vec::new();
        for (key, font) in cases["fonts"].as_object().expect("fonts") {
            let family = font["family"].as_str().expect("family");
            let data = std::fs::read(fixture_dir.join(font["file"].as_str().expect("file")))
                .expect("font file");
            let sha = format!("{:x}", Sha256::digest(&data));
            let name = format!("asset-{sha}.ttf");
            std::fs::write(dir.path().join(&name), &data).expect("write asset");
            let mut entry = json!({
                "id": format!("face-{key}"),
                "family": family,
                "unicodeRange": "U+??",
                "screenEvidence": {"status": "applies"},
                "sources": [{
                    "kind": "asset", "path": format!("dist/{key}.ttf"),
                    "asset": name, "sha256": sha, "bytes": data.len()
                }],
                "origin": "syntax",
                "location": {"file": "dist/app.css", "line": 1, "column": 1, "start": 0, "end": 1}
            });
            if *key == "variable" {
                entry["weight"] = json!("100 900");
            }
            faces.push(entry);
        }
        let model = json!({"schemaVersion":1,"extractor":{"name":"test","version":"0"},"files":[],
            "documentStyle":{"fontFaces":faces}});
        let model: sm::SourceModel = serde_json::from_value(model).expect("model");
        let path = dir.path().join("model.json");
        let mut session = FontSession::new(&path);
        let mut m = ArchiveText::new(&model, &mut session);
        let mut compared = 0usize;
        for case in cases["cases"].as_array().expect("cases") {
            let id = case["id"].as_str().expect("id");
            let font_key = case["font"].as_str().expect("font");
            let family = cases["fonts"][font_key]["family"].as_str().expect("family");
            let resolved = &case["resolved"];
            let features = resolved["features"]
                .as_object()
                .expect("features")
                .iter()
                .map(|(tag, value)| sm::FontFeatureSetting {
                    tag: tag.clone(),
                    value: value.as_u64().expect("feature value") as u32,
                })
                .collect();
            let explicit_axes = case.get("fontVariationSettings").is_some();
            let variation_axes = resolved["axes"]
                .as_object()
                .expect("axes")
                .iter()
                .map(|(tag, value)| sm::FontVariationAxis {
                    tag: tag.clone(),
                    value: value.as_f64().expect("axis value"),
                    origin: if explicit_axes {
                        sm::FontVariationAxisOrigin::Explicit
                    } else {
                        sm::FontVariationAxisOrigin::FontMatching
                    },
                })
                .collect();
            let weight = case
                .get("styleWeight")
                .and_then(|weight| weight.as_f64())
                .unwrap_or(400.0);
            let style = TextStyle {
                font: dui_layout::TextFont {
                    family: format!("'{family}', sans-serif"),
                    size,
                    weight,
                    italic: false,
                    letter_spacing: 0.,
                    word_spacing: 0.0,
                    features,
                    variation_axes,
                    variant_numeric: None,
                    glyphs: None,
                },
                line_height: Some(size * 1.2),
                white_space: "normal".into(),
                overflow_wrap: "normal".into(),
            };
            let text = case["text"].as_str().expect("text");
            let before_estimated = m.estimated;
            let measured = m.measure(text, &style, None);
            assert_eq!(
                m.estimated, before_estimated,
                "{id}: the run must shape with the archived face, not fall back ({:?})",
                m.reasons
            );
            let expected = reference["widths"][id]["width"]
                .as_f64()
                .unwrap_or_else(|| panic!("reference width for {id}"));
            assert!(
                (measured.width - expected).abs() <= 0.5,
                "{id}: measured {} vs Chrome reference {expected}",
                measured.width
            );
            compared += 1;
        }
        assert!(compared >= 15, "every fixture case must run: {compared}");
    }

    #[test]
    fn archived_single_line_requires_exact_layout_rounding_and_slack() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        let (model, mut style) = fixture(dir.path());
        style.font.size = 10.6;
        style.line_height = Some(12.);
        let model = serde_json::from_value(model).expect("model");
        let mut session = FontSession::new(&path);
        let mut m = ArchiveText::new(&model, &mut session);
        let text = "aa bb";
        let natural = m.local(text, &style, None).expect("archived run");
        let rounded = natural.width as f32;
        assert!(f64::from(rounded) < natural.width);
        let mut node:dui_layout::BoxNode=serde_json::from_value(json!({
            "id":"run","kind":"text","x":0,"y":0,"width":rounded,"height":natural.height,
            "textLines":[{"line":0,"x":0,"y":0,"baseline":natural.ascent,"width":natural.width,"height":natural.height,"style":style,"text":text}]
        })).expect("line");
        node.width = f64::from(rounded);
        assert!(m.proves_wrapped_text(text, &node, true));
        assert!(!m.proves_wrapped_text(text, &node, false));
        node.width = f64::from(rounded.next_down());
        assert!(!m.proves_wrapped_text(text, &node, true));
        node.width = f64::from(rounded);
        node.text_lines[0].text = "aa".into();
        assert!(!m.proves_wrapped_text(text, &node, true));
        node.text_lines[0].text = text.into();
        node.text_lines[0].style.font.family = "Missing".into();
        assert!(!m.proves_wrapped_text(text, &node, true));
    }

    #[test]
    fn proven_first_face_wraps_by_advances_and_reuses_em_widths() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        let (model, mut style) = fixture(dir.path());
        let model = serde_json::from_value(model).expect("model");
        let mut session = FontSession::new(&path);
        let mut m = ArchiveText::new(&model, &mut session);
        assert_eq!(
            m.uniform_ascii_advance(&"a".repeat(MAX_RUN_BYTES), &style),
            None
        );
        let long = "a".repeat(MAX_RUN_BYTES + 1);
        assert_eq!(m.uniform_ascii_advance(&long, &style), Some(5.2));
        assert_eq!(m.measure("   ", &style, None).width, 0.);
        let mut preserved = style.clone();
        preserved.white_space = "pre".to_owned();
        assert_eq!(m.measure(" ", &preserved, None).width, 3.);
        let a = m.measure("aa  bb", &style, Some(16.));
        assert_eq!((a.width, a.height), (15., 12.));
        assert_eq!(m.measure("aa bb", &style, Some(14.)).height, 24.);
        assert_eq!(m.measure("aaaaaaaa", &style, Some(10.)).width, 24.);
        let count = m.cache.len();
        style.font.size = 20.;
        assert_eq!(m.measure("aaaaaaaa", &style, None).width, 48.);
        assert_eq!(m.cache.len(), count);
        assert_eq!(m.estimated, 0);
        for run in ["한글", "aé", &"x".repeat(MAX_RUN_BYTES + 1)] {
            assert_eq!(
                m.measure(run, &style, None),
                m.fallback.measure(run, &style, None)
            );
        }
        style.font.family = "Missing, Example".to_owned();
        assert!(m.local("a", &style, None).is_err());
    }

    #[test]
    fn archived_face_metrics_drive_normal_line_height_with_browser_rounding() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        let (model, mut style) = fixture(dir.path());
        let model = serde_json::from_value(model).expect("model");
        let mut session = FontSession::new(&path);
        let mut m = ArchiveText::new(&model, &mut session);
        style.line_height = None;
        style.font.size = 16.0;

        assert_eq!(m.font_metrics(&style).normal_line_height, Some(18.0));
        let (ascent, descent) = m.first_available_font_metrics(&style).expect("first font");
        assert!((ascent - 14.48).abs() < 0.001, "{ascent}");
        assert!((descent - 3.392).abs() < 0.001, "{descent}");
        assert_eq!(m.shaped_font_metrics("aa", &style), Some((14.0, 4.0)));
        let measured = m.measure("aa", &style, None);
        assert_eq!(measured.height, 18.0);
        assert_eq!(measured.ascent, 14.0);

        style.font.size = 13.333;
        assert_eq!(m.font_metrics(&style).normal_line_height, Some(15.0));
    }

    #[test]
    fn normal_line_height_rounds_each_metric_independently() {
        // 640/1000, 240/1000 and 140/1000 at 10px scale to 6.4, 2.4 and 1.4.
        // Rounding each component before the sum gives 9; rounding the sum
        // would give 10. Blink rounds ascent, descent and line gap independently
        // (SimpleFontData::PlatformInit), so the proven value is 9.
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        let data = sfnt_with_metrics(ascii_cmap(), 300, 640, -240, 140);
        let (model, mut style) = fixture_with_data(dir.path(), data);
        let model = serde_json::from_value(model).expect("model");
        let mut session = FontSession::new(&path);
        let mut m = ArchiveText::new(&model, &mut session);
        style.line_height = None;

        assert_eq!(m.font_metrics(&style).normal_line_height, Some(9.0));
    }

    #[test]
    fn negative_line_gap_is_part_of_the_font_metrics() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        let data = sfnt_with_metrics(ascii_cmap(), 300, 800, -200, -100);
        let (model, mut style) = fixture_with_data(dir.path(), data);
        let model = serde_json::from_value(model).expect("model");
        let mut session = FontSession::new(&path);
        let mut m = ArchiveText::new(&model, &mut session);
        style.line_height = None;

        assert_eq!(m.font_metrics(&style).normal_line_height, Some(9.0));
        assert_eq!(m.shaped_font_metrics("aa", &style), Some((7.0, 2.0)));
        assert_eq!(m.measure("aa", &style, None).height, 9.0);
    }

    #[test]
    fn color_face_metrics_follow_the_non_system_metric_source_order() {
        for (family_has_color, expected) in [(false, 18.0), (true, 13.0)] {
            let dir = tempfile::tempdir().expect("dir");
            let path = dir.path().join("model.json");
            let mut extra = vec![(b"OS/2", os2_table(true, [700, -100, 0], [900, 300]))];
            if family_has_color {
                extra.push((b"COLR", vec![0; 14]));
            }
            let data = sfnt_with_tables(ascii_cmap(), 300, 905, -212, 33, "Example", &extra);
            let (model, mut style) = fixture_with_data(dir.path(), data);
            let model = serde_json::from_value(model).expect("model");
            let mut session = FontSession::new(&path);
            let mut m = ArchiveText::new(&model, &mut session);
            style.line_height = None;
            style.font.size = 16.0;

            assert_eq!(
                m.font_metrics(&style).normal_line_height,
                Some(expected),
                "color={family_has_color}"
            );
        }
    }

    #[test]
    fn use_typo_metrics_does_not_fall_back_when_typo_metrics_are_zero() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        let extra = vec![
            (b"OS/2", os2_table(true, [0, 0, 0], [900, 300])),
            (b"COLR", vec![0; 14]),
        ];
        let data = sfnt_with_tables(ascii_cmap(), 300, 905, -212, 33, "Example", &extra);
        let (model, mut style) = fixture_with_data(dir.path(), data);
        let model = serde_json::from_value(model).expect("model");
        let mut session = FontSession::new(&path);
        let mut m = ArchiveText::new(&model, &mut session);
        style.line_height = None;
        style.font.size = 16.0;

        assert_eq!(m.font_metrics(&style).normal_line_height, Some(0.0));
    }

    #[test]
    fn first_available_metrics_do_not_require_a_space_glyph() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        let mut cmap = ascii_cmap();
        cmap[18 + 32] = 0;
        let (model, mut style) = fixture_with_data(dir.path(), sfnt(cmap, 300));
        let model = serde_json::from_value(model).expect("model");
        let mut session = FontSession::new(&path);
        let mut m = ArchiveText::new(&model, &mut session);
        style.line_height = None;
        style.font.size = 16.0;

        assert!(m.first_available_font_metrics(&style).is_some());
        assert_eq!(m.measure("aa", &style, None).height, 18.0);
    }

    #[test]
    fn platform_adjusted_family_names_keep_normal_line_height_unknown() {
        for family in ["Times", "Helvetica", "Courier", "helvetica"] {
            let dir = tempfile::tempdir().expect("dir");
            let path = dir.path().join("model.json");
            let data = sfnt_with_metrics_and_family(ascii_cmap(), 300, 800, -200, 0, family);
            let (model, mut style) = fixture_with_data(dir.path(), data);
            let model = serde_json::from_value(model).expect("model");
            let mut session = FontSession::new(&path);
            let mut m = ArchiveText::new(&model, &mut session);
            style.line_height = None;

            assert_eq!(
                m.font_metrics(&style).normal_line_height.is_none(),
                matches!(family, "Times" | "Helvetica" | "Courier"),
                "{family}"
            );
            if family == "Helvetica" {
                assert_eq!(
                    m.normal_line_height_unknown_reason(&style).as_deref(),
                    Some("archived font normal line height is unknown: platform-metric-adjustment")
                );
            }
        }
    }

    #[test]
    fn unproven_archived_face_normal_line_height_stays_unknown() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        let (mut raw, mut style) = fixture(dir.path());
        raw["documentStyle"]["fontFaces"][0]["screenEvidence"] = json!({"status":"unknown"});
        let model = serde_json::from_value(raw).expect("model");
        let mut session = FontSession::new(&path);
        let mut m = ArchiveText::new(&model, &mut session);
        style.line_height = None;

        assert_eq!(m.font_metrics(&style).normal_line_height, None);
        let reason = m
            .normal_line_height_unknown_reason(&style)
            .expect("unknown reason");
        assert!(reason.contains("unverified-face"), "{reason}");
    }

    #[test]
    fn unarchived_family_keeps_deterministic_normal_line_height() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        let raw = json!({"schemaVersion":1,"extractor":{"name":"test","version":"0"},"files":[],
            "documentStyle":{"fontFaces":[]}});
        let model = serde_json::from_value(raw).expect("model");
        let mut session = FontSession::new(&path);
        let mut m = ArchiveText::new(&model, &mut session);
        let mut style = fixture(dir.path()).1;
        style.line_height = None;

        assert_eq!(m.font_metrics(&style).normal_line_height, Some(12.0));
        assert_eq!(m.normal_line_height_unknown_reason(&style), None);
        assert_eq!(m.first_available_font_metrics(&style), None);
        assert_eq!(m.shaped_font_metrics("aa", &style), None);
    }

    #[test]
    fn external_face_requires_the_current_response_before_reusing_its_advances() {
        let dir = tempfile::tempdir().expect("dir");
        let root = dir.path();
        let path = root.join("model.json");
        let (mut raw, style) = fixture(root);
        let bytes = font();
        let hash = format!("{:x}", Sha256::digest(&bytes));
        let asset = format!("asset-{hash}.ttf");
        let url = "https://assets.example.test/font";
        let retrieved = "https://static.example.test/file.ttf";
        let record = json!({"kind":"font","url":url,"finalUrl":retrieved,
            "sha256":hash,"bytes":bytes.len(),"contentType":"font/ttf",
            "accessControlAllowOrigin":"*","asset":format!("remote-{hash}"),"fetchedAt":"2026-01-01T00:00:00Z"});
        raw["documentStyle"]["fontFaces"][0]["sources"] = json!([{
            "kind":"external","url":url,"retrievedUrl":retrieved,"format":"truetype",
            "asset":asset,"sha256":hash,"bytes":bytes.len()
        }]);
        raw["executedDocument"] = json!({"url":"https://app.example.test/","servedRoot":"file:///app/","remoteResources":[record]});
        let measure = |value, session: &mut FontSession<'_>| {
            let model = serde_json::from_value(value).expect("model");
            ArchiveText::new(&model, session).local("aa", &style, None)
        };
        let mut archive = FontSession::new(&path);
        let archived = measure(raw.clone(), &mut archive).expect("archived");
        std::fs::create_dir(root.join("blobs")).expect("cache");
        let blob = root.join("blobs").join(&hash);
        std::fs::rename(root.join(&asset), &blob).expect("move to cache");
        assert_eq!(measure(raw.clone(), &mut archive), Err("unavailable-asset"));
        let mut live = FontSession::new(&path);
        live.execution_cache = Some(root.to_path_buf());
        assert_eq!(measure(raw.clone(), &mut live), Ok(archived));
        for change in [
            json!({"url":retrieved}),
            json!({"finalUrl":url}),
            json!({"sha256":"0".repeat(64)}),
            json!({"bytes":bytes.len()+1}),
            json!({"accessControlAllowOrigin":null}),
            json!({"contentType":"font/otf"}),
            json!({"kind":"stylesheet"}),
        ] {
            let mut changed = raw.clone();
            changed["executedDocument"]["remoteResources"][0]
                .as_object_mut()
                .expect("record")
                .extend(change.as_object().expect("change").clone());
            assert_eq!(measure(changed, &mut live), Err("unavailable-asset"));
        }
        for records in [json!([]), json!([record, record])] {
            let mut changed = raw.clone();
            changed["executedDocument"]["remoteResources"] = records;
            assert_eq!(measure(changed, &mut live), Err("unavailable-asset"));
        }
        let mut damaged = bytes;
        damaged[10] ^= 1;
        std::fs::write(&blob, damaged).expect("tamper");
        assert_eq!(measure(raw.clone(), &mut live), Err("unavailable-asset"));
        std::fs::remove_file(blob).expect("remove");
        assert_eq!(measure(raw, &mut live), Err("unavailable-asset"));
    }

    #[test]
    fn static_document_provenance_binds_external_faces_and_conflicts_fail_closed() {
        let dir = tempfile::tempdir().expect("dir");
        let root = dir.path();
        let path = root.join("model.json");
        let (mut raw, style) = fixture(root);
        let bytes = font();
        let hash = format!("{:x}", Sha256::digest(&bytes));
        let asset = format!("asset-{hash}.ttf");
        let url = "https://assets.example.test/font";
        let retrieved = "https://static.example.test/file.ttf";
        let record = json!({"kind":"font","url":url,"finalUrl":retrieved,
            "sha256":hash,"bytes":bytes.len(),"contentType":"font/ttf",
            "accessControlAllowOrigin":"*","asset":format!("remote-{hash}"),"fetchedAt":"2026-01-01T00:00:00Z"});
        raw["documentStyle"]["fontFaces"][0]["sources"] = json!([{
            "kind":"external","url":url,"retrievedUrl":retrieved,"format":"truetype",
            "asset":asset,"sha256":hash,"bytes":bytes.len()
        }]);
        raw["documentStyle"]["remoteResources"] = json!([record]);
        let measure = |value, session: &mut FontSession<'_>| {
            let model = serde_json::from_value(value).expect("model");
            ArchiveText::new(&model, session).local("aa", &style, None)
        };
        let mut archive = FontSession::new(&path);
        // A static archive carries its font bytes beside the model; the document style's own
        // provenance verifies them without any execution.
        assert!(measure(raw.clone(), &mut archive).is_ok());
        // The same cache entry recorded identically in both places is one fact, not a conflict.
        let mut both = raw.clone();
        both["executedDocument"] = json!({"url":"https://app.example.test/","servedRoot":"file:///app/","remoteResources":[record]});
        assert!(measure(both, &mut archive).is_ok());
        // A different record for the same URL is genuinely ambiguous and stays unavailable.
        let mut conflicting = raw.clone();
        let mut other = record.clone();
        other["sha256"] = json!("0".repeat(64));
        other["asset"] = json!(format!("remote-{}", "0".repeat(64)));
        conflicting["executedDocument"] = json!({"url":"https://app.example.test/","servedRoot":"file:///app/","remoteResources":[other]});
        assert_eq!(measure(conflicting, &mut archive), Err("unavailable-asset"));
    }

    #[test]
    fn rejects_unproven_ambiguous_or_mismatched_assets() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        let (original, style) = fixture(dir.path());
        let missing = |model: serde_json::Value| {
            let model = serde_json::from_value(model).expect("model");
            assert!(
                ArchiveText::new(&model, &mut FontSession::new(&path))
                    .local("aa", &style, None)
                    .is_err()
            );
        };
        for change in [
            json!({"screenEvidence":null}),
            json!({"screenEvidence":{"status":"unknown"}}),
            json!({"weight":"bold"}),
            json!({"weight":"100 900"}),
            json!({"style":"italic"}),
            json!({"unicodeRange":"U+AC00-D7A3"}),
            json!({"unicodeRange":"U+F?0?"}),
        ] {
            let mut model = original.clone();
            model["documentStyle"]["fontFaces"][0]
                .as_object_mut()
                .expect("face")
                .extend(change.as_object().expect("change").clone());
            missing(model);
        }
        let mut model = original.clone();
        let faces = model["documentStyle"]["fontFaces"]
            .as_array_mut()
            .expect("faces");
        let mut other = faces[0].clone();
        other["id"] = json!("second");
        faces.push(other);
        missing(model);
        let mut model = original.clone();
        model["documentStyle"]["fontFaces"][0]["sources"][0]["bytes"] = json!(1);
        missing(model);
        let asset = dir.path().join(
            original["documentStyle"]["fontFaces"][0]["sources"][0]["asset"]
                .as_str()
                .expect("asset"),
        );
        std::fs::write(&asset, [0, 1, 0, 0]).expect("tamper");
        missing(original.clone());
        std::fs::remove_file(asset).expect("remove");
        missing(original);
    }
    fn mixed(path: &Path) -> (serde_json::Value, TextStyle) {
        let (mut model, mut style) = fixture(path);
        // Format 12 mapping the single syllable 가 to the second glyph.
        let mut cmap = vec![0, 0, 0, 1, 0, 3, 0, 10, 0, 0, 0, 12, 0, 12, 0, 0];
        for field in [28u32, 0, 1, 0xac00, 0xac00, 1] {
            cmap.extend(field.to_be_bytes());
        }
        let data = sfnt_with_metrics(cmap, 800, 700, -500, 100);
        let digest = format!("{:x}", Sha256::digest(&data));
        let asset = format!("asset-{digest}.ttf");
        std::fs::write(path.join(&asset), &data).expect("write subset");
        let faces = model["documentStyle"]["fontFaces"]
            .as_array_mut()
            .expect("faces");
        let mut second = faces[0].clone();
        second["id"] = json!("other");
        second["family"] = json!("Second, Family");
        second["unicodeRange"] = json!("U+AC00-D7A3");
        second["sources"] = json!([{"kind":"asset","path":"other.ttf","asset":asset,"sha256":digest,"bytes":data.len()}]);
        faces.push(second);
        style.font.family = "Example, 'Second, Family', sans-serif".into();
        (model, style)
    }

    #[test]
    fn splits_only_at_proven_face_changes_and_wraps_with_combined_width() {
        let dir = tempfile::tempdir().expect("dir");
        let (mut raw, style) = mixed(dir.path());
        for range in ["U+??", "U+0000-FFFF"] {
            // Exercise both unicode-range exclusion and actual missing cmap glyph.
            raw["documentStyle"]["fontFaces"][0]["unicodeRange"] = json!(range);
            let model = serde_json::from_value(raw.clone()).expect("model");
            let model_path = dir.path().join("model.json");
            let mut fonts = FontSession::new(&model_path);
            let mut pass = ArchiveText::new(&model, &mut fonts);
            for (text, expected) in [("a가.", 14.), ("가가", 16.), ("a 가!", 17.)] {
                let measured = pass.local(text, &style, None).expect("mixed run");
                assert!((measured.width - expected).abs() < 0.001);
            }
            assert_eq!(pass.measure("a 가", &style, Some(13.)).height, 24.);
            assert_eq!(pass.measure("a 가", &style, Some(15.)).height, 12.);
            assert_eq!(pass.report()["secondaryRuns"], 5);
            assert_eq!(pass.estimated, 0);
            let unknown = "a나";
            assert_eq!(
                pass.measure(unknown, &style, None),
                pass.fallback.measure(unknown, &style, None)
            );
            assert_eq!(pass.report()["estimatedByReason"]["missing-glyph"], 1);
            assert!(!pass.report().to_string().contains(unknown));
        }
    }

    #[test]
    fn normal_line_height_combines_the_strut_and_fallback_face_maxima() {
        let dir = tempfile::tempdir().expect("dir");
        let (raw, style) = mixed(dir.path());
        let model = serde_json::from_value(raw).expect("model");
        let model_path = dir.path().join("model.json");
        let mut fonts = FontSession::new(&model_path);
        let mut pass = ArchiveText::new(&model, &mut fonts);
        let mut normal = style.clone();
        normal.line_height = None;

        assert_eq!(pass.measure("a", &normal, None).height, 11.0);
        assert_eq!(pass.measure("가", &normal, None).height, 15.0);
        assert_eq!(pass.shaped_font_metrics("가", &normal), Some((9.0, 6.0)));
        assert_eq!(pass.font_metrics(&normal).normal_line_height, Some(11.0));
    }

    #[test]
    fn rechecks_each_screen_and_verified_bytes_before_reusing_advances() {
        let dir = tempfile::tempdir().expect("dir");
        let (raw, style) = mixed(dir.path());
        let model_path = dir.path().join("model.json");
        let mut fonts = FontSession::new(&model_path);
        let mut run = |model: serde_json::Value, style: &TextStyle| {
            let model = serde_json::from_value(model).expect("model");
            let mut m = ArchiveText::new(&model, &mut fonts);
            let measured = m.local("a가", style, None);
            (measured, m.report())
        };
        let (cold, report) = run(raw.clone(), &style);
        assert!(cold.is_ok());
        assert_eq!(report["shapingAttempts"], 2);
        let mut reordered = raw.clone();
        reordered["documentStyle"]["fontFaces"]
            .as_array_mut()
            .expect("faces")
            .reverse();
        let (warm, report) = run(reordered, &style);
        assert_eq!(warm, cold);
        assert_eq!(report["reusedShapes"], 2);
        assert_eq!(report["shapingAttempts"], 0);
        assert_eq!(report["verifiedAssets"], 2);
        assert_eq!(report["reusedAssets"], 2);
        for i in 0..2 {
            let mut changed = raw.clone();
            changed["documentStyle"]["fontFaces"][i]["screenEvidence"]["status"] = json!("unknown");
            assert_eq!(run(changed, &style).0, Err("unverified-face"));
            let mut changed = raw.clone();
            let faces = changed["documentStyle"]["fontFaces"]
                .as_array_mut()
                .expect("faces");
            let mut duplicate = faces[i].clone();
            duplicate["id"] = json!("ambiguous");
            faces.push(duplicate);
            assert_eq!(run(changed, &style).0, Err("ambiguous-face"));
        }
        let mut heavier = style.clone();
        heavier.font.weight = 700.;
        assert!(run(raw.clone(), &heavier).0.is_err());
        let path = dir.path().join(
            raw["documentStyle"]["fontFaces"][1]["sources"][0]["asset"]
                .as_str()
                .expect("asset"),
        );
        let saved = std::fs::read(&path).expect("read");
        std::fs::write(&path, vec![0; saved.len()]).expect("replace");
        assert_eq!(run(raw.clone(), &style).0, Err("unavailable-asset"));
        std::fs::remove_file(&path).expect("remove");
        assert_eq!(run(raw.clone(), &style).0, Err("unavailable-asset"));
        std::fs::write(path, saved).expect("restore");
        assert_eq!(run(raw, &style).0, cold);
    }

    #[test]
    fn missing_family_and_unknown_coverage_do_not_allow_skipping_a_face() {
        let dir = tempfile::tempdir().expect("dir");
        let (mut raw, mut style) = mixed(dir.path());
        let model_path = dir.path().join("model.json");
        let mut fonts = FontSession::new(&model_path);
        for family in ["Missing", "sans-serif", "Example"] {
            style.font.family = format!("{family}, 'Second, Family'");
            raw["documentStyle"]["fontFaces"][0]["screenEvidence"] = json!({"status":"unknown"});
            let model = serde_json::from_value(raw.clone()).expect("model");
            assert!(
                ArchiveText::new(&model, &mut fonts)
                    .local("가", &style, None)
                    .is_err()
            );
        }
        assert!(fonts.advances.is_empty());
    }
}
