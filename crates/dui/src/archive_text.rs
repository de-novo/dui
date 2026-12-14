//! Measure runs only when the selected screen proves a unique first-family face.
//! This refines advances, never font loading history, visibility or scroll authority.
use crate::expand_font_assets::read_font_asset;
use dui_built_css::woff2::Tables;
use dui_core::source_model as sm;
use dui_layout::{
    DeterministicTextMeasurer, FontMetrics, TextMeasure, TextMeasurer, TextStyle,
    measure_with_advances,
};
use rustybuzz::ttf_parser::{Face, RawFaceTables, Tag};
use std::{collections::BTreeMap, path::Path};

const MAX_FACES: usize = 8;
const MAX_DECODED: usize = 16 * 1024 * 1024;
const MAX_RUN_BYTES: usize = 512;
const MAX_SHAPES: usize = 4096;

type Plans = BTreeMap<(u16, rustybuzz::Script), rustybuzz::ShapePlan>;

enum FontData {
    Sfnt(Vec<u8>),
    Woff2(Tables),
}

impl FontData {
    fn read(path: &Path, face: &sm::FontFace, remaining: &mut usize) -> Option<Self> {
        let [
            sm::FontSource::Asset {
                asset,
                bytes,
                sha256,
                ..
            },
        ] = face.sources.as_slice()
        else {
            return None;
        };
        if asset.strip_prefix("asset-")?.split_once('.')?.0 != sha256 {
            return None;
        }
        let data = read_font_asset(path, asset)?;
        if data.len() as u64 != *bytes {
            return None;
        }
        if data.starts_with(b"wOF2") {
            let tables = Tables::parse(&data)?;
            *remaining = remaining.checked_sub(tables.decoded_len())?;
            Some(Self::Woff2(tables))
        } else {
            *remaining = remaining.checked_sub(data.len())?;
            Some(Self::Sfnt(data))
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

    fn advance(&self, text: &str, weight: u16, variable: bool, plans: &mut Plans) -> Option<f64> {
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

pub(crate) struct ArchiveText<'a> {
    path: &'a Path,
    families: BTreeMap<String, Vec<Candidate<'a>>>,
    fonts: BTreeMap<usize, Option<(FontData, Plans)>>,
    remaining: usize,
    cache: BTreeMap<(usize, u16, String), Option<f64>>,
    fallback: DeterministicTextMeasurer,
    shaped: usize,
    estimated: usize,
}

impl<'a> ArchiveText<'a> {
    pub(crate) fn new(model: &'a sm::SourceModel, path: &'a Path) -> Self {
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
            path,
            families,
            fonts: BTreeMap::new(),
            remaining: MAX_DECODED,
            cache: BTreeMap::new(),
            fallback: Default::default(),
            shaped: 0,
            estimated: 0,
        }
    }

    pub(crate) fn report(&self) -> serde_json::Value {
        serde_json::json!({"archivedRuns":self.shaped,"estimatedRuns":self.estimated,"uniqueShapes":self.cache.len()})
    }

    fn local(&mut self, text: &str, style: &TextStyle, limit: Option<f64>) -> Option<TextMeasure> {
        let font = &style.font;
        if self.families.is_empty()
            || text.is_empty()
            || text.len() > MAX_RUN_BYTES
            || font.italic
            || font.letter_spacing != 0.0
            || font.weight.fract() != 0.0
            || !(1.0..=1000.0).contains(&font.weight)
            || !text.chars().all(|c| matches!(c,' '..='~'|'가'..='힣'))
        {
            return None;
        }
        let family = font.family.split(',').next()?.trim();
        let family = if family.starts_with(['"', '\'']) {
            family.get(1..)?.strip_suffix(family.chars().next()?)?
        } else {
            family
        };
        let weight = font.weight as u16;
        let mut selected = None;
        for candidate in self.families.get(&family.to_ascii_lowercase())? {
            let face = candidate.face;
            let (low, high) = candidate.weight?;
            if !(low..=high).contains(&weight) || face.style.as_deref() == Some("italic") {
                continue;
            }
            let ranges = candidate.ranges.as_ref()?;
            let covers = |c: char| ranges.iter().any(|&(a, b)| (a..=b).contains(&(c as u32)));
            if !text.chars().any(covers) {
                continue;
            }
            if selected.is_some()
                || !text.chars().all(covers)
                || face.screen_evidence.as_ref()?.status != sm::FontFaceScreenApplicability::Applies
                || !matches!(face.stretch.as_deref(), None | Some("normal" | "100%"))
                || !matches!(face.style.as_deref(), None | Some("normal"))
            {
                return None;
            }
            selected = Some((candidate.index, face, low != high));
        }
        let (id, face, variable) = selected?;
        if self.fonts.len() >= MAX_FACES && !self.fonts.contains_key(&id) {
            return None;
        }
        let (data, plans) = self
            .fonts
            .entry(id)
            .or_insert_with(|| {
                FontData::read(self.path, face, &mut self.remaining)
                    .map(|font| (font, Plans::new()))
            })
            .as_mut()?;
        measure_with_advances(text, style, limit, |run| {
            if run.is_empty() {
                return Some(0.0);
            }
            let key = (id, weight, run.to_owned());
            if self.cache.len() >= MAX_SHAPES && !self.cache.contains_key(&key) {
                return None;
            }
            let em = (*self
                .cache
                .entry(key)
                .or_insert_with(|| data.advance(run, weight, variable, plans)))?;
            Some(em * font.size)
        })
    }
}

impl TextMeasurer for ArchiveText<'_> {
    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        self.fallback.font_metrics(style)
    }
    fn measure(&mut self, text: &str, style: &TextStyle, limit: Option<f64>) -> TextMeasure {
        if let Some(result) = self.local(text, style, limit) {
            self.shaped += 1;
            result
        } else {
            self.estimated += 1;
            self.fallback.measure(text, style, limit)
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
        let mut head = vec![0; 54];
        head[18..20].copy_from_slice(&1000u16.to_be_bytes());
        let mut hhea = vec![0; 36];
        hhea[35] = 2;
        let mut cmap = vec![0, 0, 0, 1, 0, 3, 0, 1, 0, 0, 0, 12, 0, 0, 1, 6, 0, 0];
        cmap.extend((0..256).map(|v| u8::from((32..127).contains(&v))));
        let tables = [
            (b"cmap", cmap),
            (b"head", head),
            (b"hhea", hhea),
            (b"hmtx", vec![0, 0, 0, 0, 1, 44, 0, 0]),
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
        let mut m = ArchiveText::new(&model, &path);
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
        assert!(m.local("a", &style, None).is_none());
    }

    #[test]
    fn rejects_unproven_ambiguous_or_mismatched_assets() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join("model.json");
        let (original, style) = fixture(dir.path());
        let missing = |model: serde_json::Value| {
            let model = serde_json::from_value(model).expect("model");
            assert!(
                ArchiveText::new(&model, &path)
                    .local("aa", &style, None)
                    .is_none()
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
}
