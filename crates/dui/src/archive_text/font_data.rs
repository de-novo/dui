//! Decoded font tables of one archived face: shaping instance, advances and vertical metrics.

use super::face_choice::Reason;
use dui_core::source_model as sm;
use dui_layout::TextFont;
use std::collections::BTreeMap;
use ttf_parser::{Face, PlatformId, Tag, cmap::Format};

#[derive(Default)]
pub(super) struct Plans {
    data: Option<harfrust::ShaperData>,
    plans: BTreeMap<(u16, harfrust::Script, String), harfrust::ShapePlan>,
}

/// Resolved shaping inputs of one text style: the union feature map and the
/// variation axis requests of the source model, canonically ordered. `key` is the
/// exact identity of both lists for the per-pass shape caches.
pub(super) struct Shaping {
    features: Vec<sm::FontFeatureSetting>,
    pub(super) axes: Vec<sm::FontVariationAxis>,
    pub(super) key: String,
}

impl Shaping {
    pub(super) fn new(font: &TextFont) -> Self {
        let mut features = font.features.clone();
        features.sort_by(|left, right| left.tag.cmp(&right.tag));
        features.dedup_by(|left, right| left.tag == right.tag);
        // The rule of the face decides what becomes of the weight and slope that chose it.
        let matched = |axis: &sm::FontVariationAxis| {
            axis.origin == sm::FontVariationAxisOrigin::FontMatching && axis.tag != "wdth"
        };
        let mut axes = font.variation_axes.clone();
        axes.retain(|axis| !matched(axis));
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

    fn features(&self) -> Vec<harfrust::Feature> {
        self.features
            .iter()
            .filter_map(|setting| {
                let bytes: &[u8; 4] = setting.tag.as_bytes().try_into().ok()?;
                Some(harfrust::Feature::new(
                    harfrust::Tag::new(bytes),
                    setting.value,
                    ..,
                ))
            })
            .collect()
    }
}

pub(super) struct FontData(pub(super) Vec<u8>);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct VerticalMetrics {
    ascent: f64,
    descent: f64,
    line_gap: f64,
}

impl VerticalMetrics {
    pub(super) fn scaled_ascent(self, size: f64) -> f64 {
        self.ascent * size
    }

    pub(super) fn scaled_descent(self, size: f64) -> f64 {
        self.descent * size
    }

    pub(super) fn rounded_ascent(self, size: f64) -> f64 {
        self.scaled_ascent(size).round()
    }

    pub(super) fn rounded_descent(self, size: f64) -> f64 {
        self.scaled_descent(size).round()
    }

    pub(super) fn normal_line_height(self, size: f64) -> f64 {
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

/// Conventional faces on macOS use the horizontal header directly. Values are font units.
fn horizontal_header_metrics(face: &Face<'_>) -> VerticalMetrics {
    let hhea = face.tables().hhea;
    VerticalMetrics {
        ascent: f64::from(hhea.ascender),
        descent: -f64::from(hhea.descender),
        line_gap: f64::from(hhea.line_gap),
    }
}

/// Color, CFF2, and avar2 web faces use the platform-independent metric source order: the
/// typographic values when the font asks for them or has no others, then the Windows values.
fn web_font_metrics(face: &Face<'_>) -> VerticalMetrics {
    let tables = face.tables();
    let hhea = (
        f64::from(tables.hhea.ascender),
        f64::from(tables.hhea.descender),
        f64::from(tables.hhea.line_gap),
    );
    let os2 = tables.os2;
    let typo = os2.map(|os2| {
        (
            f64::from(os2.typographic_ascender()),
            f64::from(os2.typographic_descender()),
            f64::from(os2.typographic_line_gap()),
        )
    });
    let is_empty = |(ascent, descent, _): (f64, f64, f64)| ascent == 0.0 && descent == 0.0;
    let (mut ascent, mut descent, mut line_gap) = match (os2, typo) {
        (Some(os2), Some(typo)) if os2.use_typographic_metrics() => typo,
        (Some(_), Some(typo)) if is_empty(hhea) && !is_empty(typo) => typo,
        (Some(os2), _) if is_empty(hhea) => (
            f64::from(os2.windows_ascender()),
            f64::from(os2.windows_descender()),
            0.0,
        ),
        _ => hhea,
    };
    let coordinates = face.variation_coordinates();
    if !coordinates.is_empty()
        && let Some(mvar) = tables.mvar
    {
        for (tag, value) in [
            (b"hasc", &mut ascent),
            (b"hdsc", &mut descent),
            (b"hlgp", &mut line_gap),
        ] {
            if let Some(delta) = mvar.metric_offset(Tag::from_bytes(tag), coordinates) {
                *value += f64::from(delta);
            }
        }
    }
    VerticalMetrics {
        ascent: ascent.abs(),
        descent: descent.abs(),
        line_gap,
    }
}

impl FontData {
    pub(super) fn size(&self) -> usize {
        self.0.len()
    }

    pub(super) fn face(&self) -> Option<Face<'_>> {
        Face::parse(&self.0, 0).ok()
    }

    /// Whether the face has a glyph for `ch`, read only from a cmap whose coverage is decided by
    /// the character alone.
    pub(super) fn maps_character(&self, ch: char) -> Result<bool, Reason> {
        let face = self.face().ok_or("invalid-face")?;
        let cmap = face.tables().cmap.ok_or("unverified-cmap")?;
        if !cmap.subtables.into_iter().any(|t| {
            t.is_unicode()
                && !matches!(
                    t.format,
                    Format::MixedCoverage | Format::UnicodeVariationSequences(_)
                )
        }) {
            return Err("unverified-cmap");
        }
        Ok(face.glyph_index(ch).is_some_and(|id| id.0 != 0))
    }

    fn raw_table(&self, wanted: &[u8; 4]) -> Option<&[u8]> {
        let data = &self.0;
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

    fn face_for_shaping(&self, weight: u16, axes: &[sm::FontVariationAxis]) -> Option<Face<'_>> {
        let mut face = self.face()?;
        let asked = (axes.iter()).map(|axis| (axis.tag.as_str(), axis.value));
        // An explicit weight axis comes after the weight of the text and replaces it.
        for (tag, value) in std::iter::once(("wght", f64::from(weight))).chain(asked) {
            let bytes: &[u8; 4] = tag.as_bytes().try_into().ok()?;
            let tag = Tag::from_bytes(bytes);
            let Some(fvar_axis) = face
                .variation_axes()
                .into_iter()
                .find(|axis| axis.tag == tag)
            else {
                // Browsers ignore variation axes the font does not provide, so the
                // measurement without that axis is exactly what they shape.
                continue;
            };
            if !value.is_finite() {
                return None;
            }
            // CSS Fonts 4 §7.4: variation values are clamped to the axis range the
            // font declares, after which instantiation is exact font machinery.
            let value = (value as f32).clamp(fvar_axis.min_value, fvar_axis.max_value);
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

    pub(super) fn zero_advance(&self, weight: u16, axes: &[sm::FontVariationAxis]) -> Option<f64> {
        let face = self.face_for_shaping(weight, axes)?;
        let advance = face.glyph_hor_advance(face.glyph_index('0')?)?;
        (advance > 0).then(|| f64::from(advance) / f64::from(face.units_per_em()))
    }

    pub(super) fn vertical_metrics(
        &self,
        weight: u16,
        axes: &[sm::FontVariationAxis],
    ) -> Result<VerticalMetrics, Reason> {
        let face = self
            .face_for_shaping(weight, axes)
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

        let metrics = if non_system_backend {
            web_font_metrics(&face)
        } else {
            horizontal_header_metrics(&face)
        };
        Ok(VerticalMetrics {
            ascent: metrics.ascent / units,
            descent: metrics.descent / units,
            line_gap: metrics.line_gap / units,
        })
    }

    pub(super) fn advance(
        &self,
        text: &str,
        weight: u16,
        shaping: &Shaping,
        plans: &mut Plans,
    ) -> Option<f64> {
        let (shaped, units) = self.shaped(text, weight, shaping, plans)?;
        if shaped.glyph_infos().iter().any(|info| info.glyph_id == 0) {
            return None;
        }
        let total = shaped
            .glyph_positions()
            .iter()
            .map(|p| f64::from(p.x_advance))
            .sum::<f64>();
        (total > 0.0).then_some(total / units)
    }

    /// The glyphs `text` is shaped into, as the viewer's text system tells a feature that
    /// changes a glyph: by its other glyph, whatever its width.
    pub(super) fn glyph_ids(
        &self,
        text: &str,
        weight: u16,
        shaping: &Shaping,
        plans: &mut Plans,
    ) -> Option<Vec<u32>> {
        let (shaped, _) = self.shaped(text, weight, shaping, plans)?;
        Some(
            shaped
                .glyph_infos()
                .iter()
                .map(|info| info.glyph_id)
                .collect(),
        )
    }

    fn shaped(
        &self,
        text: &str,
        weight: u16,
        shaping: &Shaping,
        plans: &mut Plans,
    ) -> Option<(harfrust::GlyphBuffer, f64)> {
        let face = self.face_for_shaping(weight, &shaping.axes)?;
        face.tables().hmtx?;
        let units = f64::from(face.units_per_em());
        let mut buf = harfrust::UnicodeBuffer::new();
        buf.push_str(text);
        buf.guess_segment_properties();
        // Use the same shaper as cosmic-text. In particular a PairPos format 1
        // device offset starts at the pair set, including its two-byte count.
        // Use the coordinates we already resolved for the face's metrics.
        let font = harfrust::FontRef::from_index(&self.0, 0).ok()?;
        let instance = harfrust::ShaperInstance::from_coords(
            &font,
            face.variation_coordinates()
                .iter()
                .map(|c| harfrust::NormalizedCoord::from_bits(c.get())),
        );
        let data = plans
            .data
            .get_or_insert_with(|| harfrust::ShaperData::new(&font));
        let shaper = data.shaper(&font).instance(Some(&instance)).build();
        let plans = &mut plans.plans;
        let features = shaping.features();
        // Supported runs are left-to-right without language overrides. Feature
        // overrides come from the resolved union feature map; absent features keep
        // the shaper defaults exactly like the browser's HarfBuzz shaping.
        // Reuse the OpenType lookup plan across words and wrapping prefixes.
        let key = (weight, buf.script(), shaping.key.clone());
        let shaped = if plans.len() < 16 || plans.contains_key(&key) {
            let plan = plans.entry(key).or_insert_with(|| {
                harfrust::ShapePlan::new(
                    &shaper,
                    buf.direction(),
                    Some(buf.script()),
                    None,
                    &features,
                )
            });
            shaper.shape_with_plan(plan, buf, &features)
        } else {
            shaper.shape(buf, &features)
        };
        (!shaped.is_empty()).then_some((shaped, units))
    }
}
