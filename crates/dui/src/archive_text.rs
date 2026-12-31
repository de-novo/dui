//! Measure runs only when the selected screen proves a unique face for each character.
//! This refines advances, never font loading history, visibility or scroll authority.

mod bundled;
mod face_choice;
mod font_data;
mod line_metrics;
mod session;
#[cfg(test)]
mod test_support;

use dui_core::source_model as sm;
use dui_layout::font_matching::{Wanted, WebFamily, web_families};
use dui_layout::{
    DeterministicTextMeasurer, FontMetrics, TextFont, TextMeasure, TextMeasurer, TextStyle,
    measure_with_advances_and_normal_metrics,
};
use face_choice::{Candidate, Choice, Reason, matching_faces};
use font_data::{Shaping, VerticalMetrics};
use line_metrics::{
    FirstAvailableVertical, NormalLineHeight, PreparedLineMetrics, ScaledVerticalMetrics,
    archived_vertical_error,
};
pub(crate) use session::FontSession;
use session::{Loaded, MAX_FACES};
use std::collections::BTreeMap;

const MAX_RUN_BYTES: usize = 512;
const MAX_SHAPES: usize = 4096;

/// What a text asks of the faces of a family.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct Asked {
    weight: u16,
    /// `font-stretch` in hundredths of a percent.
    stretch: u32,
    italic: bool,
}

impl Asked {
    fn wanted(self) -> Wanted {
        Wanted {
            weight: f64::from(self.weight),
            stretch: f64::from(self.stretch) / 100.0,
            italic: self.italic,
        }
    }
}

/// Whether the face of a character does not depend on the ones beside it, in text from left to
/// right: no controls, joiners, variation selectors, marks or emoji.
fn shapes_alone(c: char) -> bool {
    matches!(c,
        ' '..='~' | '\u{a1}'..='\u{2ff}' | '\u{370}'..='\u{482}' | '\u{48a}'..='\u{52f}'
        | '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{205e}' | '\u{20a0}'..='\u{20bf}'
        | '\u{3001}'..='\u{3029}' | '\u{3041}'..='\u{3096}' | '\u{30a0}'..='\u{30ff}'
        | '\u{4e00}'..='\u{9fff}' | '가'..='힣' | '\u{ff01}'..='\u{ffee}')
        && !matches!(c, '\u{ad}' | '\u{203c}' | '\u{2049}')
}

#[derive(Clone, Copy)]
struct RunWidth {
    em: f64,
    secondary: bool,
}

// The first face and its design metrics are independent of the run and
// size. Keep the exact axis requests: different instances can have MVAR.
struct FirstFace {
    family: String,
    asked: Asked,
    axes: Vec<sm::FontVariationAxis>,
    result: FirstAvailableVertical,
}

/// What a measurer learned about the texts of a page. Another measurer of the same page goes
/// on from it.
#[derive(Default)]
pub(crate) struct PageTexts {
    fonts: BTreeMap<usize, Option<Loaded>>,
    reused_assets: usize,
    choices: BTreeMap<(String, Asked, char), Result<Choice, Reason>>,
    cache: BTreeMap<(usize, u16, String, String), Option<f64>>,
    runs: BTreeMap<(String, Asked, String, String), Result<RunWidth, Reason>>,
    first_faces: Vec<FirstFace>,
    zero_widths: BTreeMap<(usize, u16, String), f64>,
    bundled: bundled::Bundled,
    bundled_runs: usize,
    bundled_faces: BTreeMap<&'static str, usize>,
    shaped: usize,
    estimated: usize,
    secondary: usize,
    reused: usize,
    verified: usize,
    reasons: BTreeMap<Reason, usize>,
}

impl PageTexts {
    pub(crate) fn estimated_advances_only(&self) -> bool {
        self.shaped == 0 && self.bundled_runs == 0
    }
}

pub(crate) struct ArchiveText<'a, 's> {
    session: &'a mut FontSession<'s>,
    records: Vec<&'a sm::RemoteResource>,
    families: BTreeMap<String, Vec<Candidate<'a>>>,
    fallback: DeterministicTextMeasurer,
    found: PageTexts,
}

impl<'a, 's> ArchiveText<'a, 's> {
    pub(crate) fn new(model: &'a sm::SourceModel, session: &'a mut FontSession<'s>) -> Self {
        Self::resuming(model, session, PageTexts::default())
    }

    /// A measurer that knows already what another one of the same page `found`.
    pub(crate) fn resuming(
        model: &'a sm::SourceModel,
        session: &'a mut FontSession<'s>,
        found: PageTexts,
    ) -> Self {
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
                .push(Candidate::new(index, face));
        }
        // Of the rules that match alike a later one wins, whatever sheet it is in.
        for faces in families.values_mut() {
            faces.sort_by_key(Candidate::position);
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
            fallback: Default::default(),
            found,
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

    /// The ascent and the descent of the first font of a laid out line, in the whole pixels of
    /// its content area. Nothing when the page's own fonts do not give the width of the line.
    pub(crate) fn proven_content_area(
        &mut self,
        line: &dui_layout::TextLineFragment,
    ) -> Option<(f64, f64)> {
        let measured = self.local(&line.text, &line.style, None).ok()?;
        if (measured.width - line.width).abs() > 1e-3 {
            return None;
        }
        let font = &line.style.font;
        let asked = self.asked(&line.style).ok()?;
        match self.first_available_vertical(&font.family, asked, &font.variation_axes) {
            FirstAvailableVertical::Metrics { metrics, .. } => {
                let area = Self::scaled_vertical(metrics, font.size.max(0.0));
                Some((area.ascent, area.descent))
            }
            FirstAvailableVertical::Unknown(_) | FirstAvailableVertical::Deterministic => None,
        }
    }

    pub(crate) fn into_texts(self) -> PageTexts {
        self.found
    }

    pub(crate) fn estimated_advances_only(&self) -> bool {
        self.found.estimated_advances_only()
    }

    pub(crate) fn report(&self) -> serde_json::Value {
        serde_json::json!({
            "bundledRuns": self.found.bundled_runs,
            "bundledByReason": self.found.bundled_faces.iter().map(|(name, count)| {
                (format!("system font not archived, drawn with {name}"), count)
            }).collect::<BTreeMap<_,_>>(),
            "archivedRuns":self.found.shaped, "estimatedRuns":self.found.estimated,
            "secondaryRuns":self.found.secondary, "estimatedByReason":self.found.reasons,
            "uniqueShapes":self.found.cache.len(), "reusedShapes":self.found.reused,
            "shapingAttempts":self.found.cache.len()-self.found.reused, "verifiedAssets":self.found.verified,"reusedAssets":self.found.reused_assets,
        })
    }

    fn select(
        &mut self,
        family: &str,
        asked: Asked,
        ch: char,
        require_glyph: bool,
    ) -> Result<Choice, Reason> {
        let families = dui_css::value::font_family_parts(family).ok_or("unsupported-family")?;
        let mut reason = "unavailable-family";
        for (position, family) in web_families(families.iter().map(String::as_str)).enumerate() {
            let WebFamily::Named(name) = family else {
                return Err(reason);
            };
            // An absent family may be installed outside this archive. Its absence
            // cannot prove a missing glyph or authorize a later family.
            let candidates = self
                .families
                .get(&name.to_ascii_lowercase())
                .ok_or(reason)?;
            let faces: Vec<_> = matching_faces(candidates, asked.wanted(), ch)?
                .into_iter()
                .map(|face| (face.index, face.weight(asked.weight), face.face))
                .collect();
            if faces.is_empty() {
                reason = "unicode-excluded";
            }
            for (index, weight, face) in faces {
                if !self.loaded(index, face)?.data.maps_character(ch)? && require_glyph {
                    reason = "missing-glyph";
                    continue;
                }
                return Ok(Choice {
                    index,
                    weight,
                    secondary: position > 0,
                });
            }
        }
        Err(reason)
    }

    fn loaded(&mut self, index: usize, face: &'a sm::FontFace) -> Result<&Loaded, Reason> {
        if self.found.fonts.len() >= MAX_FACES && !self.found.fonts.contains_key(&index) {
            return Err("face-limit");
        }
        self.found
            .fonts
            .entry(index)
            .or_insert_with(|| {
                let (loaded, hit) = self.session.load(face, &self.records)?;
                self.found.verified += 1;
                self.found.reused_assets += usize::from(hit);
                Some(loaded)
            })
            .as_ref()
            .ok_or("unavailable-asset")
    }

    fn advance(&mut self, choice: Choice, run: &str, shaping: &Shaping) -> Result<f64, Reason> {
        let weight = choice.weight;
        let key = (choice.index, weight, run.to_owned(), shaping.key.clone());
        if let Some(result) = self.found.cache.get(&key) {
            return result.ok_or("unsupported-shaping");
        }
        if self.found.cache.len() >= MAX_SHAPES {
            return Err("shape-limit");
        }
        let font = self
            .found
            .fonts
            .get_mut(&choice.index)
            .and_then(Option::as_mut)
            .ok_or("unavailable-asset")?;
        let shared = (
            font.digest.clone(),
            weight,
            run.to_owned(),
            shaping.key.clone(),
        );
        let result = if let Some(em) = self.session.advances.get(&shared) {
            self.found.reused += 1;
            Some(*em)
        } else {
            let em = font.data.advance(run, weight, shaping, &mut font.plans);
            if let Some(value) = em
                && self.session.advances.len() < MAX_SHAPES
            {
                self.session.advances.insert(shared, value);
            }
            em
        };
        self.found.cache.insert(key, result);
        result.ok_or("unsupported-shaping")
    }

    fn choice_for(&mut self, family: &str, asked: Asked, ch: char) -> Result<Choice, Reason> {
        let key = (family.to_owned(), asked, ch);
        if let Some(cached) = self.found.choices.get(&key) {
            return *cached;
        }
        if self.found.choices.len() >= MAX_SHAPES {
            return Err("selection-limit");
        }
        let result = self.select(family, asked, ch, true);
        self.found.choices.insert(key, result);
        result
    }

    fn asked(&self, style: &TextStyle) -> Result<Asked, Reason> {
        let font = &style.font;
        if self.families.is_empty() {
            return Err("unavailable-family");
        }
        if font.family.len() > MAX_RUN_BYTES
            || font.family.contains('\\')
            || glyph_size(font).is_none()
            || !font.size.is_finite()
            || font.weight.fract() != 0.0
            || !(1.0..=1000.0).contains(&font.weight)
        {
            return Err("unsupported-run");
        }
        let wanted = Wanted::of(font);
        Ok(Asked {
            weight: font.weight as u16,
            stretch: (wanted.stretch * 100.0).round() as u32,
            italic: wanted.italic,
        })
    }

    fn vertical_for_choice(
        &mut self,
        choice: Choice,
        axes: &[sm::FontVariationAxis],
    ) -> Result<VerticalMetrics, Reason> {
        let font = self
            .found
            .fonts
            .get(&choice.index)
            .and_then(Option::as_ref)
            .ok_or("unavailable-asset")?;
        font.data.vertical_metrics(choice.weight, axes)
    }

    fn first_available_vertical(
        &mut self,
        family: &str,
        asked: Asked,
        axes: &[sm::FontVariationAxis],
    ) -> FirstAvailableVertical {
        if let Some(hit) = self
            .found
            .first_faces
            .iter()
            .find(|f| f.asked == asked && f.family == family && f.axes == axes)
        {
            return hit.result;
        }
        // CSS Fonts 4 defines the first available font by the U+0020
        // unicode-range match; whether that font actually has a space glyph
        // does not disqualify it.
        let result = match self.select(family, asked, ' ', false) {
            Ok(choice) => match self.vertical_for_choice(choice, axes) {
                Ok(metrics) => FirstAvailableVertical::Metrics { choice, metrics },
                Err(reason) => FirstAvailableVertical::Unknown(reason),
            },
            Err(reason) if archived_vertical_error(reason) => {
                FirstAvailableVertical::Unknown(reason)
            }
            Err(_) => FirstAvailableVertical::Deterministic,
        };
        if self.found.first_faces.len() < 64 && axes.len() <= 32 {
            self.found.first_faces.push(FirstFace {
                family: family.to_owned(),
                asked,
                axes: axes.to_vec(),
                result,
            });
        }
        result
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
        asked: Asked,
        text: &str,
        size: f64,
        axes: &[sm::FontVariationAxis],
    ) -> Result<PreparedLineMetrics, Reason> {
        let size = size.max(0.0);
        let deterministic_height = (size * 1.2).max(size);
        let mut faces = BTreeMap::new();
        let base = match self.first_available_vertical(family, asked, axes) {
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
            let choice = self.choice_for(family, asked, ch)?;
            choices.insert(ch, choice.index);
            if let std::collections::btree_map::Entry::Vacant(entry) = faces.entry(choice.index) {
                let metrics = self.vertical_for_choice(choice, axes)?;
                entry.insert(Self::scaled_vertical(metrics, size));
            }
        }
        Ok(PreparedLineMetrics {
            base,
            faces,
            choices,
        })
    }

    // CSS ch uses the unspaced advance of zero in the first font. Match
    // the web text system's probe for that font and its half-em fallback.
    fn zero_width(&mut self, style: &TextStyle) -> Option<f64> {
        let font = &style.font;
        let asked = self.asked(style).ok()?;
        let choice = self.choice_for(&font.family, asked, 'x').ok()?;
        let shaping = Shaping::new(font);
        let key = (choice.index, choice.weight, shaping.key);
        let em = if let Some(em) = self.found.zero_widths.get(&key) {
            *em
        } else {
            let data = &self.found.fonts.get(&choice.index)?.as_ref()?.data;
            let em = data
                .zero_advance(choice.weight, &shaping.axes)
                .unwrap_or(0.5);
            if self.found.zero_widths.len() < MAX_SHAPES {
                self.found.zero_widths.insert(key, em);
            }
            em
        };
        Some(em * font.size.max(0.))
    }

    fn normal_line_height_state(&mut self, style: &TextStyle) -> NormalLineHeight {
        let Ok(asked) = self.asked(style) else {
            return NormalLineHeight::Deterministic;
        };
        let size = style.font.size.max(0.0);
        match self.first_available_vertical(&style.font.family, asked, &style.font.variation_axes) {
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
        asked: Asked,
        run: &str,
        shaping: &Shaping,
    ) -> Result<RunWidth, Reason> {
        let key = (
            family.to_owned(),
            asked,
            run.to_owned(),
            shaping.key.clone(),
        );
        if let Some(cached) = self.found.runs.get(&key) {
            return *cached;
        }
        let result = self.shape_spans(family, asked, run, shaping);
        if self.found.runs.len() < MAX_SHAPES {
            self.found.runs.insert(key, result);
        }
        result
    }

    fn shape_spans(
        &mut self,
        family: &str,
        asked: Asked,
        run: &str,
        shaping: &Shaping,
    ) -> Result<RunWidth, Reason> {
        // Shape contiguous characters together to retain kerning and ligatures.
        let mut current: Option<Choice> = None;
        let mut start = 0;
        let mut total = 0.0;
        let mut secondary = false;
        for (offset, ch) in run.char_indices() {
            let choice = self.choice_for(family, asked, ch)?;
            secondary |= choice.secondary;
            if let Some(previous) = current
                && previous.index != choice.index
            {
                total += self.advance(previous, &run[start..offset], shaping)?;
                start = offset;
            }
            current = Some(choice);
        }
        if let Some(last) = current {
            total += self.advance(last, &run[start..], shaping)?;
        }
        Ok(RunWidth {
            em: total,
            secondary,
        })
    }

    // A run outside the archive shaper's supported subset can still belong
    // entirely to the viewer's fallback. Never bypass an unverified page face
    // or replace a run that needs both an archived and a bundled face.
    fn all_unarchived(&mut self, text: &str, style: &TextStyle) -> bool {
        self.families.is_empty()
            || self.asked(style).is_ok_and(|asked| {
                text.chars().all(|ch| {
                    matches!(
                        self.choice_for(&style.font.family, asked, ch),
                        Err("unavailable-family" | "unicode-excluded" | "missing-glyph")
                    )
                })
            })
    }

    fn local(
        &mut self,
        text: &str,
        style: &TextStyle,
        limit: Option<f64>,
    ) -> Result<TextMeasure, Reason> {
        let asked = self.asked(style)?;
        let font = &style.font;
        if text.is_empty()
            || text.len() > MAX_RUN_BYTES
            || !text.chars().all(|c| {
                shapes_alone(c) || (c == '\u{a0}' && style.white_space == "pre" && limit.is_none())
            })
        {
            return Err("unsupported-run");
        }
        let shaping = Shaping::new(font);
        let line_metrics = style
            .line_height
            .is_none()
            .then(|| self.prepare_line_metrics(&font.family, asked, text, font.size, &shaping.axes))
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
                        asked,
                        if run.is_empty() { " " } else { run },
                        &shaping,
                    )
                    .map_err(|reason| failure = reason)
                    .ok()?;
                secondary |= width.secondary;
                Some(if run.is_empty() {
                    0.0
                } else {
                    // The wrapping helper already accounts for word spacing.
                    dui_layout::shaped_text::tracked_width(
                        width.em * font.size * glyph_size(font).unwrap_or(1.0),
                        run,
                        font.letter_spacing,
                        0.0,
                        None,
                    )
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
        self.found.secondary += usize::from(secondary);
        Ok(result)
    }
}

/// The size of the glyphs as a part of the font size: one, or the smaller size of made-up
/// small capitals. None for any other change of the glyphs, which the archive does not shape.
fn glyph_size(font: &TextFont) -> Option<f64> {
    match font.glyphs {
        None => Some(1.0),
        Some(shape) if shape.size > 0.0 => (dui_layout::GlyphShape { size: 1.0, ..shape }
            == dui_layout::GlyphShape::default())
        .then_some(shape.size),
        Some(_) => None,
    }
}

impl TextMeasurer for ArchiveText<'_, '_> {
    fn uniform_ascii_advance(&self, word: &str, style: &TextStyle) -> Option<f64> {
        // Match the whole-run fallback in local(). Shaping just the first
        // MAX_RUN_BYTES would mix two different fonts within one word.
        if word.len() > MAX_RUN_BYTES {
            return self.fallback.uniform_ascii_advance(word, style);
        }
        None
    }

    /// Another glyph is known by its other glyph, as the viewer's text system knows it: a
    /// small capital may be as wide as the letter it replaces.
    fn has_glyph_for(&mut self, feature: &str, ch: char, style: &TextStyle) -> bool {
        let Ok(asked) = self.asked(style) else {
            return false;
        };
        let Ok(choice) = self.choice_for(&style.font.family, asked, ch) else {
            return false;
        };
        let Some(font) = self
            .found
            .fonts
            .get_mut(&choice.index)
            .and_then(Option::as_mut)
        else {
            return false;
        };
        let mut varied = style.font.clone();
        varied.features.push(sm::FontFeatureSetting {
            tag: feature.into(),
            value: 1,
        });
        let text = ch.to_string();
        let plain = font.data.glyph_ids(
            &text,
            choice.weight,
            &Shaping::new(&style.font),
            &mut font.plans,
        );
        let other = font.data.glyph_ids(
            &text,
            choice.weight,
            &Shaping::new(&varied),
            &mut font.plans,
        );
        matches!((plain, other), (Some(plain), Some(other)) if plain != other)
    }

    fn shaped_font_metrics(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        if self.families.is_empty() {
            return self.found.bundled.extent(text, style);
        }
        let asked = self.asked(style).ok()?;
        if text.len() > MAX_RUN_BYTES
            || !text
                .chars()
                .all(|c| shapes_alone(c) || (c == '\u{a0}' && style.white_space == "pre"))
        {
            return (text.len() <= MAX_RUN_BYTES && self.all_unarchived(text, style))
                .then(|| self.found.bundled.extent(text, style))
                .flatten();
        }
        let prepared = match self.prepare_line_metrics(
            &style.font.family,
            asked,
            text,
            style.font.size,
            &style.font.variation_axes,
        ) {
            Ok(prepared) => prepared,
            Err("unavailable-family") => return self.found.bundled.extent(text, style),
            Err(_) => return None,
        };
        let metrics = prepared.for_line(text)?;
        Some((metrics.ascent, metrics.descent))
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        // When no proven archived face is the first available font, the run
        // belongs to the fallback measurer just like its measurement does.
        if self.families.is_empty() {
            return Some(bundled::first(style));
        }
        let Ok(asked) = self.asked(style) else {
            return self.fallback.first_available_font_metrics(style);
        };
        match self.first_available_vertical(&style.font.family, asked, &style.font.variation_axes) {
            FirstAvailableVertical::Metrics { metrics, .. } => {
                let size = style.font.size.max(0.0);
                Some((metrics.scaled_ascent(size), metrics.scaled_descent(size)))
            }
            FirstAvailableVertical::Unknown(_) => None,
            FirstAvailableVertical::Deterministic => Some(bundled::first(style)),
        }
    }

    fn fallback_field_character_widths(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        match self.normal_line_height_state(style) {
            NormalLineHeight::Deterministic => bundled::field_widths(style),
            NormalLineHeight::Archived(_) | NormalLineHeight::Unknown(_) => None,
        }
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        if self.families.is_empty() {
            return bundled::metrics(style);
        }
        let mut metrics = self.fallback.font_metrics(style);
        match self.normal_line_height_state(style) {
            NormalLineHeight::Archived(line_height) => {
                metrics.normal_line_height = Some(line_height);
                metrics.zero_advance = self.zero_width(style);
            }
            NormalLineHeight::Deterministic => return bundled::metrics(style),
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
        let Ok(asked) = self.asked(style) else {
            return self
                .fallback
                .first_available_font_metrics_unknown_reason(style);
        };
        match self.first_available_vertical(&style.font.family, asked, &style.font.variation_axes) {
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
        // No inline content makes no line box, even with an explicit line height.
        if text.is_empty() {
            return TextMeasure::default();
        }

        match self.local(text, style, limit) {
            Ok(result) => {
                self.found.shaped += 1;
                result
            }
            Err(reason)
                if text.len() <= MAX_RUN_BYTES
                    && (reason == "unavailable-family"
                        || (reason == "unsupported-run" && self.all_unarchived(text, style))) =>
            {
                self.found.bundled_runs += 1;
                let name = bundled::face_name(text, &style.font);
                *self.found.bundled_faces.entry(name).or_default() += 1;
                self.found.bundled.measure(text, style, limit)
            }
            Err(reason) => {
                self.found.estimated += 1;
                *self.found.reasons.entry(reason).or_default() += 1;
                self.fallback.measure(text, style, limit)
            }
        }
    }
}

#[cfg(test)]
mod tests;
