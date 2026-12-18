//! Measure runs only when the selected screen proves a unique face for each character.
//! This refines advances, never font loading history, visibility or scroll authority.
use crate::expand_font_assets::{read_font_asset, recorded_font};
use dui_built_css::woff2::Tables;
use dui_core::source_model as sm;
use dui_layout::{
    DeterministicTextMeasurer, FontMetrics, TextMeasure, TextMeasurer, TextStyle,
    measure_with_advances,
};
use rustybuzz::ttf_parser::{Face, RawFaceTables, Tag};
use std::{collections::BTreeMap, path::Path, sync::Arc};

const MAX_FACES: usize = 8;
const MAX_DECODED: usize = 16 * 1024 * 1024;
const MAX_RUN_BYTES: usize = 512;
const MAX_SHAPES: usize = 4096;

type Plans = BTreeMap<(u16, rustybuzz::Script), rustybuzz::ShapePlan>;

enum FontData {
    Sfnt(Vec<u8>),
    Woff2(Tables),
}

/// Character-width and line metrics of one font instance as em ratios.
/// HTML's control sizing multiplies the widths by the used font size.
/// Each value stays `None` when the font file cannot prove it.
#[derive(Clone, Copy, Default)]
struct EmControlMetrics {
    average: Option<f64>,
    maximum: Option<f64>,
    line_height: Option<f64>,
}

fn be_u16(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn be_u32(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn be_i16(data: &[u8], offset: usize) -> Option<i16> {
    be_u16(data, offset).map(|value| value as i16)
}

// Read one table out of a raw sfnt or the first face of a collection, matching
// the face ttf-parser parses at index zero. WOFF2 input never reaches this
// path; it is decoded into its own table directory.
fn sfnt_table<'a>(data: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    let mut base = 0usize;
    if data.get(..4) == Some(b"ttcf") {
        base = be_u32(data, 12)? as usize;
    }
    let count = be_u16(data, base.checked_add(4)?)? as usize;
    let directory = base.checked_add(12)?;
    for index in 0..count {
        let record = directory.checked_add(index.checked_mul(16)?)?;
        if data.get(record..record.checked_add(4)?) != Some(tag.as_slice()) {
            continue;
        }
        let offset = be_u32(data, record.checked_add(8)?)? as usize;
        let length = be_u32(data, record.checked_add(12)?)? as usize;
        return data.get(offset..offset.checked_add(length)?);
    }
    None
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
                ..Default::default()
            })
            .ok(),
        }
    }

    fn table(&self, tag: &[u8; 4]) -> Option<&[u8]> {
        match self {
            Self::Sfnt(data) => sfnt_table(data, tag),
            Self::Woff2(t) => t.get(tag),
        }
    }

    // The face at the requested wght instance. A variable value outside the
    // axis, or one the font cannot vary without HVAR deltas, is unproven.
    fn instance(&self, weight: u16, variable: bool) -> Option<Face<'_>> {
        let mut face = self.face()?;
        face.tables().hmtx?;
        let tag = Tag::from_bytes(b"wght");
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
        Some(face)
    }

    // OS/2 xAvgCharWidth, the maximum horizontal advance, and the normal line
    // height of the instance, each as a ratio of one em. Invalid or absent
    // sources stay `None` rather than falling back to another font's values.
    fn control_metrics(&self, weight: u16, variable: bool) -> EmControlMetrics {
        let Some(face) = self.instance(weight, variable) else {
            return EmControlMetrics::default();
        };
        let units = f64::from(face.units_per_em());
        if !(units > 0.0) {
            return EmControlMetrics::default();
        }
        let average = self
            .table(b"OS/2")
            .and_then(|os2| be_i16(os2, 2))
            .filter(|width| *width > 0)
            .map(|width| f64::from(width) / units);
        let maximum = (0..face.number_of_glyphs())
            .filter_map(|id| face.glyph_hor_advance(rustybuzz::ttf_parser::GlyphId(id)))
            .max()
            .filter(|advance| *advance > 0)
            .map(|advance| f64::from(advance) / units);
        let line_height = {
            let height = f64::from(face.ascender()) - f64::from(face.descender())
                + f64::from(face.line_gap());
            (height > 0.0).then_some(height / units)
        };
        EmControlMetrics {
            average,
            maximum,
            line_height,
        }
    }

    fn advance(&self, text: &str, weight: u16, variable: bool, plans: &mut Plans) -> Option<f64> {
        let face = self.instance(weight, variable)?;
        let units = f64::from(face.units_per_em());
        let mut buf = rustybuzz::UnicodeBuffer::new();
        buf.push_str(text);
        buf.guess_segment_properties();
        let face = rustybuzz::Face::from_face(face);
        // Supported runs are left-to-right without language or feature overrides.
        // Reuse the OpenType lookup plan across words and wrapping prefixes.
        let key = (weight, buf.script());
        let shaped = if plans.len() < 16 || plans.contains_key(&key) {
            let plan = plans.entry(key).or_insert_with(|| {
                rustybuzz::ShapePlan::new(&face, buf.direction(), Some(buf.script()), None, &[])
            });
            rustybuzz::shape_with_plan(&face, plan, buf)
        } else {
            rustybuzz::shape(&face, &[], buf)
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
    advances: BTreeMap<(String, u16, bool, String), f64>,
    decoded: BTreeMap<String, Arc<FontData>>,
}

impl<'a> FontSession<'a> {
    pub(crate) fn new(path: &'a Path) -> Self {
        Self {
            path,
            execution_cache: None,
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

    fn load(
        &mut self,
        face: &sm::FontFace,
        records: &[sm::RemoteResource],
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
        // Live execution has not materialized its output yet. A standalone
        // archive must be self-contained and cannot consult a user's cache.
        let data = match (external, self.execution_cache.as_deref()) {
            (true, Some(root)) => recorded_font(root, asset, *bytes)?,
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
    records: &'a [sm::RemoteResource],
    families: BTreeMap<String, Vec<Candidate<'a>>>,
    fonts: BTreeMap<usize, Option<Loaded>>,
    reused_assets: usize,
    choices: BTreeMap<(String, u16, char), Result<Choice, Reason>>,
    cache: BTreeMap<(usize, u16, String), Option<f64>>,
    runs: BTreeMap<(String, u16, String), Result<RunWidth, Reason>>,
    control_metrics: BTreeMap<(usize, u16), EmControlMetrics>,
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
        Self {
            session,
            records: model
                .executed_document
                .as_ref()
                .map_or(&[], |doc| doc.remote_resources.as_slice()),
            families,
            fonts: BTreeMap::new(),
            reused_assets: 0,
            choices: BTreeMap::new(),
            cache: BTreeMap::new(),
            runs: BTreeMap::new(),
            control_metrics: BTreeMap::new(),
            fallback: Default::default(),
            shaped: 0,
            estimated: 0,
            secondary: 0,
            reused: 0,
            verified: 0,
            reasons: BTreeMap::new(),
        }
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

    fn select(&mut self, family: &str, weight: u16, ch: char) -> Result<Choice, Reason> {
        self.select_candidate(family, weight, ch, true)
    }

    // The primary font of an element is the first available font for U+0020.
    // CSS Fonts 4 §5.2 only excludes it when a unicode-range descriptor does not
    // cover the space; whether the face actually has a space glyph is irrelevant.
    fn select_primary(&mut self, family: &str, weight: u16) -> Result<Choice, Reason> {
        self.select_candidate(family, weight, ' ', false)
    }

    fn select_candidate(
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
                    let (loaded, hit) = self.session.load(candidate.face, self.records)?;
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

    fn advance(&mut self, choice: Choice, weight: u16, run: &str) -> Result<f64, Reason> {
        let key = (choice.index, weight, run.to_owned());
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
        let shared = (font.digest.clone(), weight, choice.variable, run.to_owned());
        let result = if let Some(em) = self.session.advances.get(&shared) {
            self.reused += 1;
            Some(*em)
        } else {
            let em = font
                .data
                .advance(run, weight, choice.variable, &mut font.plans);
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

    // Widths are in em, independent of size and line height. Cache only within
    // this pass because the same family list can resolve differently next round.
    fn run_width(&mut self, family: &str, weight: u16, run: &str) -> Result<RunWidth, Reason> {
        let key = (family.to_owned(), weight, run.to_owned());
        if let Some(cached) = self.runs.get(&key) {
            return *cached;
        }
        let result = self.shape_spans(family, weight, run);
        if self.runs.len() < MAX_SHAPES {
            self.runs.insert(key, result);
        }
        result
    }

    fn shape_spans(&mut self, family: &str, weight: u16, run: &str) -> Result<RunWidth, Reason> {
        // Shape contiguous characters together to retain kerning and ligatures.
        let mut current: Option<Choice> = None;
        let mut start = 0;
        let mut total = 0.0;
        let mut secondary = false;
        let mut key = (family.to_owned(), weight, ' ');
        for (offset, ch) in run.char_indices() {
            key.2 = ch;
            let choice = if let Some(cached) = self.choices.get(&key) {
                (*cached)?
            } else {
                if self.choices.len() >= MAX_SHAPES {
                    return Err("selection-limit");
                }
                let result = self.select(family, weight, ch);
                self.choices.insert(key.clone(), result);
                result?
            };
            secondary |= choice.secondary;
            if let Some(previous) = current
                && previous.index != choice.index
            {
                total += self.advance(previous, weight, &run[start..offset])?;
                start = offset;
            }
            current = Some(choice);
        }
        if let Some(last) = current {
            total += self.advance(last, weight, &run[start..])?;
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
        let font = &style.font;
        if self.families.is_empty() {
            return Err("unavailable-family");
        }
        if text.is_empty()
            || text.len() > MAX_RUN_BYTES
            || font.family.len() > MAX_RUN_BYTES
            || font.family.contains('\\')
            || font.italic
            || font.letter_spacing != 0.0
            || font.weight.fract() != 0.0
            || !(1.0..=1000.0).contains(&font.weight)
            || !text.chars().all(|c| {
                matches!(c,' '..='~'|'가'..='힣')
                    || (c == '\u{a0}' && style.white_space == "pre" && limit.is_none())
            })
        {
            return Err("unsupported-run");
        }
        let weight = font.weight as u16;
        let mut secondary = false;
        let mut failure = "unsupported-shaping";
        let result = measure_with_advances(text, style, limit, |run| {
            // The wrapper can collapse a whitespace-only input to an empty
            // line. Verify the space for attribution but keep its width zero.
            let width = self
                .run_width(&font.family, weight, if run.is_empty() { " " } else { run })
                .map_err(|reason| failure = reason)
                .ok()?;
            secondary |= width.secondary;
            Some(if run.is_empty() {
                0.0
            } else {
                width.em * font.size
            })
        })
        .ok_or(failure)?;
        self.secondary += usize::from(secondary);
        Ok(result)
    }

    // Character-width and line metrics of the element's primary font, scaled
    // to CSS pixels at the style's font size. Every part stays unproven when
    // the family list, the face, or the font file cannot prove it.
    fn primary_control_metrics(&mut self, style: &TextStyle) -> Option<EmControlMetrics> {
        let font = &style.font;
        if self.families.is_empty()
            || font.family.len() > MAX_RUN_BYTES
            || font.family.contains('\\')
            || font.italic
            || font.weight.fract() != 0.0
            || !(1.0..=1000.0).contains(&font.weight)
            || !(font.size.is_finite() && font.size > 0.0)
        {
            return None;
        }
        let weight = font.weight as u16;
        let choice = self.select_primary(&font.family, weight).ok()?;
        if let Some(cached) = self.control_metrics.get(&(choice.index, weight)) {
            return Some(*cached);
        }
        let metrics = self
            .fonts
            .get(&choice.index)
            .and_then(Option::as_ref)
            .map_or_else(EmControlMetrics::default, |loaded| {
                loaded.data.control_metrics(weight, choice.variable)
            });
        self.control_metrics.insert((choice.index, weight), metrics);
        Some(metrics)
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

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        let mut metrics = self.fallback.font_metrics(style);
        // Control sizing may only use character widths and line heights the
        // archive can prove. Estimated fallbacks stay out of these fields.
        metrics.average_character_width = None;
        metrics.maximum_character_width = None;
        metrics.proven_normal_line_height = None;
        let Some(em) = self.primary_control_metrics(style) else {
            return metrics;
        };
        let size = style.font.size;
        metrics.average_character_width = em.average.map(|width| width * size);
        metrics.maximum_character_width = em.maximum.map(|width| width * size);
        metrics.proven_normal_line_height = em.line_height.map(|height| height * size);
        metrics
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

    // Two glyphs, 1000 units per em, printable ASCII mapped to a 300-unit glyph.
    fn font() -> Vec<u8> {
        let mut cmap = vec![0, 0, 0, 1, 0, 3, 0, 1, 0, 0, 0, 12, 0, 0, 1, 6, 0, 0];
        cmap.extend((0..256).map(|v| u8::from((32..127).contains(&v))));
        sfnt(cmap, 300)
    }

    fn sfnt(cmap: Vec<u8>, advance: u16) -> Vec<u8> {
        let [high, low] = advance.to_be_bytes();
        let mut head = vec![0; 54];
        head[18..20].copy_from_slice(&1000u16.to_be_bytes());
        let mut hhea = vec![0; 36];
        hhea[35] = 2;
        let tables = [
            (b"cmap", cmap),
            (b"head", head),
            (b"hhea", hhea),
            (b"hmtx", vec![0, 0, 0, 0, high, low, 0, 0]),
            (b"maxp", vec![0, 0, 80, 0, 0, 2]),
        ];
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

    fn fixture(path: &Path) -> (serde_json::Value, TextStyle) {
        let data = font();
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
            },
            line_height: Some(12.),
            white_space: "normal".into(),
            overflow_wrap: "normal".into(),
        };
        (model, style)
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
        let data = sfnt(cmap, 800);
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

    // A three-glyph font with distinct advances, an OS/2 table carrying
    // xAvgCharWidth, and hhea line metrics, for control character widths.
    fn control_sfnt(xavg: i16, advances: &[u16], line: (i16, i16, i16)) -> Vec<u8> {
        let mut cmap = vec![0, 0, 0, 1, 0, 3, 0, 1, 0, 0, 0, 12, 0, 0, 1, 6, 0, 0];
        cmap.extend((0..256).map(|v| u8::from((32..127).contains(&v))));
        let mut head = vec![0; 54];
        head[18..20].copy_from_slice(&1000u16.to_be_bytes());
        let mut hhea = vec![0; 36];
        hhea[4..6].copy_from_slice(&line.0.to_be_bytes());
        hhea[6..8].copy_from_slice(&line.1.to_be_bytes());
        hhea[8..10].copy_from_slice(&line.2.to_be_bytes());
        hhea[34..36].copy_from_slice(&(advances.len() as u16).to_be_bytes());
        let mut hmtx = Vec::new();
        for advance in advances {
            hmtx.extend(advance.to_be_bytes());
            hmtx.extend(0u16.to_be_bytes());
        }
        let mut os2 = vec![0; 78];
        os2[2..4].copy_from_slice(&xavg.to_be_bytes());
        let count = advances.len() as u16;
        let tables = [
            (b"OS/2", os2),
            (b"cmap", cmap),
            (b"head", head),
            (b"hhea", hhea),
            (b"hmtx", hmtx),
            (
                b"maxp",
                vec![0, 0, 80, 0, count.to_be_bytes()[0], count.to_be_bytes()[1]],
            ),
        ];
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

    fn control_fixture(path: &Path, data: &[u8]) -> (serde_json::Value, TextStyle) {
        let sha = format!("{:x}", Sha256::digest(data));
        let name = format!("asset-{sha}.ttf");
        std::fs::write(path.join(&name), data).expect("write fixture");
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
            },
            line_height: None,
            white_space: "normal".into(),
            overflow_wrap: "normal".into(),
        };
        (model, style)
    }

    #[test]
    fn control_metrics_come_from_the_proven_primary_font_file() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        let data = control_sfnt(280, &[100, 300, 500], (800, -200, 200));
        let (model, mut style) = control_fixture(dir.path(), &data);
        let model = serde_json::from_value(model).expect("model");
        let mut session = FontSession::new(&path);
        let mut m = ArchiveText::new(&model, &mut session);
        let close = |actual: Option<f64>, expected: f64| {
            assert!(
                actual.is_some_and(|value| (value - expected).abs() < 0.001),
                "{actual:?} != {expected}"
            );
        };
        let metrics = m.font_metrics(&style);
        close(metrics.average_character_width, 2.8);
        close(metrics.maximum_character_width, 5.0);
        close(metrics.proven_normal_line_height, 12.0);
        style.font.size = 20.;
        let metrics = m.font_metrics(&style);
        close(metrics.average_character_width, 5.6);
        close(metrics.maximum_character_width, 10.0);
        close(metrics.proven_normal_line_height, 24.0);
    }

    #[test]
    fn control_metrics_stay_unknown_when_the_primary_font_is_unproven() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        let data = control_sfnt(280, &[100, 300, 500], (800, -200, 200));
        let (model, mut style) = control_fixture(dir.path(), &data);
        for family in ["Missing, Example", "sans-serif", "Example"] {
            style.font.family = family.to_owned();
            for evidence in [json!({"status":"unknown"}), json!({"status":"applies"})] {
                let mut raw = model.clone();
                raw["documentStyle"]["fontFaces"][0]["screenEvidence"] = evidence.clone();
                let model = serde_json::from_value(raw).expect("model");
                let mut session = FontSession::new(&path);
                let metrics = ArchiveText::new(&model, &mut session).font_metrics(&style);
                let proven = evidence["status"] == "applies" && family == "Example";
                assert_eq!(
                    metrics.average_character_width.is_some(),
                    proven,
                    "{family} {evidence}"
                );
                if !proven {
                    assert_eq!(metrics.maximum_character_width, None);
                    assert_eq!(metrics.proven_normal_line_height, None);
                    // The estimated text fallback is unchanged for other consumers.
                    assert_eq!(metrics.normal_line_height, Some(12.0));
                }
            }
        }
        // An italic style has no proven face in this archive at all.
        let model = serde_json::from_value(model).expect("model");
        let mut session = FontSession::new(&path);
        let mut italic = style.clone();
        italic.font.family = "Example".to_owned();
        italic.font.italic = true;
        let metrics = ArchiveText::new(&model, &mut session).font_metrics(&italic);
        assert_eq!(metrics.average_character_width, None);
    }

    #[test]
    fn invalid_or_absent_character_widths_stay_none_independently() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        // xAvgCharWidth of zero is invalid; the maximum advance still proofs.
        let data = control_sfnt(0, &[100, 300, 500], (800, -200, 200));
        let (model, style) = control_fixture(dir.path(), &data);
        let model = serde_json::from_value(model).expect("model");
        let mut session = FontSession::new(&path);
        let metrics = ArchiveText::new(&model, &mut session).font_metrics(&style);
        assert_eq!(metrics.average_character_width, None);
        assert_eq!(metrics.maximum_character_width, Some(5.0));
        assert_eq!(metrics.proven_normal_line_height, Some(12.0));
    }

    #[test]
    fn primary_font_skips_unicode_excluded_faces_but_not_missing_space_glyphs() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        // The first face covers everything but U+0020 in its unicode-range.
        // The second covers the space in its range but its cmap has no space
        // glyph; CSS Fonts still makes it the first available font.
        let first = control_sfnt(280, &[100, 300, 500], (800, -200, 200));
        let second = control_sfnt(400, &[200, 200, 200], (1000, -100, 0));
        let mut faces = Vec::new();
        for (id, family_range, data) in [
            ("first", "U+21-10FFFF", &first),
            ("second", "U+??", &second),
        ] {
            let sha = format!("{:x}", Sha256::digest(data));
            let name = format!("asset-{sha}.ttf");
            std::fs::write(dir.path().join(&name), data).expect("write");
            faces.push(json!({
                "id":id,"family":"Example","unicodeRange":family_range,
                "screenEvidence":{"status":"applies"},
                "sources":[{"kind":"asset","path":"dist/font.ttf","asset":name,"sha256":sha,"bytes":data.len()}],
                "origin":"syntax","location":{"file":"dist/app.css","line":1,"column":1,"start":0,"end":1}
            }));
        }
        let raw = json!({"schemaVersion":1,"extractor":{"name":"test","version":"0"},"files":[],
        "documentStyle":{"fontFaces":faces}});
        let model = serde_json::from_value(raw).expect("model");
        let mut session = FontSession::new(&path);
        let mut style = TextStyle {
            font: dui_layout::TextFont {
                family: "Example".into(),
                size: 10.,
                weight: 400.,
                italic: false,
                letter_spacing: 0.,
            },
            line_height: None,
            white_space: "normal".into(),
            overflow_wrap: "normal".into(),
        };
        // Both faces share family Example: the first candidate whose range
        // covers U+0020 wins. The second face's missing space glyph is fine,
        // so its xAvgCharWidth of 400 proves the average width.
        let metrics = ArchiveText::new(&model, &mut session).font_metrics(&style);
        assert!(
            metrics
                .average_character_width
                .is_some_and(|v| (v - 4.0).abs() < 0.001)
        );
        assert!(
            metrics
                .maximum_character_width
                .is_some_and(|v| (v - 2.0).abs() < 0.001)
        );
        // With only the excluding face in the archive the width is unproven.
        style.font.family = "Example".into();
        let mut raw = serde_json::to_value(&model).expect("model");
        raw["documentStyle"]["fontFaces"]
            .as_array_mut()
            .expect("faces")
            .remove(1);
        let model = serde_json::from_value(raw).expect("model");
        let mut session = FontSession::new(&path);
        let metrics = ArchiveText::new(&model, &mut session).font_metrics(&style);
        assert_eq!(metrics.average_character_width, None);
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
