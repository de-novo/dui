//! Splits text into runs of one font and places their glyphs.

use super::{
    font_families::{
        PLATFORM_SANS_FAMILY, cascading_gpui_font, family_is_available, font_supports_char,
        shared_text_families,
    },
    text_font,
};
use crate::hsla;
use dui_layout::TextStyle;
use gpui::{Font, FontFeatures, Pixels, TextRun, WindowTextSystem, px};
use std::{borrow::Cow, cell::Cell, rc::Rc, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;

fn joins_neighboring_glyphs(character: char) -> bool {
    matches!(
        character,
        '\u{0300}'..='\u{036f}'
            | '\u{1ab0}'..='\u{1aff}'
            | '\u{1dc0}'..='\u{1dff}'
            | '\u{20d0}'..='\u{20ff}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{200c}'
            | '\u{200d}'
    )
}

fn fallback_text_runs(
    text_system: &WindowTextSystem,
    text: &str,
    family: &str,
    weight: f64,
    italic: bool,
    variant_numeric: Option<&str>,
    web: bool,
) -> Vec<TextRun> {
    if text.is_empty() {
        return Vec::new();
    }
    let families = shared_text_families(family, web);
    let available_families: Vec<String> = families
        .iter()
        .filter(|candidate| family_is_available(text_system, candidate))
        .cloned()
        .collect();
    let default_family = available_families
        .first()
        .cloned()
        .unwrap_or_else(|| PLATFORM_SANS_FAMILY.to_owned());
    let mut pieces: Vec<(String, String)> = Vec::new();
    let mut current_family: Option<String> = None;
    let mut current_text = String::new();
    for character in text.chars() {
        let selected = if joins_neighboring_glyphs(character) && current_family.is_some() {
            current_family.clone()
        } else {
            available_families
                .iter()
                .find(|family| font_supports_char(text_system, family, weight, italic, character))
                .cloned()
        };
        if selected != current_family && !current_text.is_empty() {
            pieces.push((
                current_family
                    .clone()
                    .unwrap_or_else(|| default_family.clone()),
                std::mem::take(&mut current_text),
            ));
        }
        current_family = selected;
        current_text.push(character);
    }
    if !current_text.is_empty() {
        pieces.push((
            current_family.unwrap_or_else(|| default_family.clone()),
            current_text,
        ));
    }
    pieces
        .into_iter()
        .map(|(family, piece)| {
            let font = cascading_gpui_font(
                &family,
                text_font::matched_weight(text_system, &family, weight, italic),
                italic,
                &available_families,
                variant_numeric,
            );
            text_run(font, piece.len())
        })
        .collect()
}

pub(super) fn styled_runs(
    system: &WindowTextSystem,
    text: &str,
    style: &TextStyle,
    web: bool,
) -> Vec<TextRun> {
    let font = &style.font;
    let mut runs = fallback_text_runs(
        system,
        text,
        &font.family,
        font.weight,
        font.italic,
        font.variant_numeric.as_deref(),
        web,
    );
    if !font.features.is_empty() {
        let features = FontFeatures(Arc::new(
            font.features
                .iter()
                .map(|f| (f.tag.clone(), f.value))
                .collect(),
        ));
        for run in &mut runs {
            run.font.features = features.clone();
        }
    }
    runs
}

pub(super) fn tracked_width(
    width: Pixels,
    text: &str,
    spacing: f64,
    word_spacing: f64,
    shape: Option<dui_layout::GlyphShape>,
) -> f64 {
    let mut width = f64::from(f32::from(width));
    if let Some(shape) = shape {
        width = match shape.fixed_advance {
            Some(advance) => advance * text.graphemes(true).count() as f64,
            None => width * shape.scale_x,
        };
    }
    if spacing == 0.0 {
        return (width + dui_layout::word_spacing_advance(text, word_spacing)).max(0.0);
    }
    (width
        + spacing * text.graphemes(true).count() as f64
        + dui_layout::word_spacing_advance(text, word_spacing))
    .max(0.0)
}

pub(super) fn scale_fixed_advance(font: &mut dui_layout::TextFont, scale: f64) {
    if let Some(shape) = &mut font.glyphs {
        shape.fixed_advance = shape.fixed_advance.map(|advance| advance * scale);
    }
}

// GPUI caches untracked layouts. Preserve their shaping and move whole clusters
// in paint order, even when the shaper returns descending source indices.
pub(super) fn tracked_layout(
    layout: &gpui::LineLayout,
    text: &str,
    spacing: f64,
    word_spacing: f64,
    shape: Option<dui_layout::GlyphShape>,
) -> gpui::LineLayout {
    let shape = shape.unwrap_or_default();
    let starts: Vec<_> = text.grapheme_indices(true).collect();
    let mut previous: Option<usize> = None;
    let mut offset = 0.0;
    // Where the font puts the cluster, and how many clusters are before it.
    let (mut cluster_start, mut clusters) = (0.0, 0usize);
    let mut runs = layout.runs.clone();
    for run in &mut runs {
        let mut glyphs = std::mem::take(&mut run.glyphs).into_vec();
        for glyph in &mut glyphs {
            let cluster = starts.partition_point(|&(i, _)| i <= glyph.index);
            if let Some(last) = previous
                && last != cluster
            {
                offset += spacing;
                if let Some((_, part)) = last.checked_sub(1).and_then(|index| starts.get(index)) {
                    offset += dui_layout::word_spacing_advance(part, word_spacing);
                }
            }
            let at = f64::from(f32::from(glyph.position.x));
            if previous != Some(cluster) {
                clusters += usize::from(previous.is_some());
                cluster_start = at;
            }
            previous = Some(cluster);
            let at = match shape.fixed_advance {
                Some(advance) => advance * clusters as f64 + (at - cluster_start) * shape.scale_x,
                None => at * shape.scale_x,
            };
            glyph.position.x = px((at + offset) as f32);
        }
        run.glyphs = gpui::ShapedGlyphs::from_vec(glyphs);
    }
    gpui::LineLayout {
        width: px(tracked_width(layout.width, text, spacing, word_spacing, Some(shape)) as f32),
        runs,
        font_size: layout.font_size,
        ascent: layout.ascent,
        descent: layout.descent,
        len: layout.len,
    }
}

/// Glyph-coverage evidence collected while shaping text for measurement or painting.
/// GPUI does not expose glyph ids publicly, so the check reads the debug representation
/// of the shaped glyph id; the zero id is the font's missing-glyph (.notdef) entry.
#[derive(Clone, Default)]
pub struct GlyphCoverage {
    pub missing: Rc<Cell<usize>>,
    pub total: Rc<Cell<usize>>,
}

impl GlyphCoverage {
    pub(super) fn count_line(&self, line: &gpui::LineLayout) {
        for run in &line.runs {
            for glyph in &run.glyphs {
                self.total.set(self.total.get() + 1);
                if format!("{:?}", glyph.id).ends_with("(0)") {
                    self.missing.set(self.missing.get() + 1);
                }
            }
        }
    }
}

fn text_run(font: Font, len: usize) -> TextRun {
    TextRun {
        len,
        font,
        color: hsla(0x000000ff),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// The text of one line without its preserved line breaks. They end a line and draw
/// nothing, and GPUI's single-line shaper rejects them.
pub(super) fn line_glyphs(text: &str) -> Cow<'_, str> {
    if text.contains(['\n', '\r']) {
        Cow::Owned(text.replace(['\n', '\r'], ""))
    } else {
        Cow::Borrowed(text)
    }
}

#[cfg(test)]
mod tests {
    use super::tracked_layout;
    use gpui::{point, px};

    fn glyph_run(indices: &[usize]) -> gpui::ShapedRun {
        gpui::ShapedRun {
            font_id: gpui::FontId(0),
            glyphs: indices
                .iter()
                .map(|&index| gpui::ShapedGlyph {
                    id: gpui::GlyphId(1),
                    index,
                    position: point(px(0.), px(0.)),
                    is_emoji: false,
                })
                .collect(),
        }
    }

    #[test]
    fn preserved_line_breaks_draw_no_glyph() {
        assert_eq!(super::line_glyphs("plain text"), "plain text");
        assert_eq!(super::line_glyphs("\n"), "");
        assert_eq!(super::line_glyphs("a\r\nb\n"), "ab");
    }

    #[test]
    fn word_spacing_moves_only_clusters_after_separators() {
        let layout = gpui::LineLayout {
            width: px(30.),
            runs: vec![glyph_run(&[0, 1]), glyph_run(&[2, 3, 5])],
            ..Default::default()
        };
        let tracked = tracked_layout(&layout, "a b\u{a0}c", 0., 3., None);
        assert_eq!(tracked.width, px(36.));
        assert_eq!(tracked.runs[0].glyphs[1].position.x, px(0.));
        assert_eq!(tracked.runs[1].glyphs[0].position.x, px(3.));
        assert_eq!(tracked.runs[1].glyphs[2].position.x, px(6.));
        assert_eq!(layout.runs[1].glyphs[2].position.x, px(0.));
    }

    #[test]
    fn negative_tracking_moves_glyphs_across_runs_and_keeps_cached_positions() {
        let layout = gpui::LineLayout {
            width: px(140.),
            runs: vec![glyph_run(&[0, 1, 2]), glyph_run(&[3, 4, 5, 6, 7, 8])],
            ..Default::default()
        };
        let tracked = tracked_layout(&layout, "123456789", -0.75, 0., None);
        assert_eq!(tracked.width, px(133.25));
        assert_eq!(tracked.runs[1].glyphs[0].position.x, px(-2.25));
        assert_eq!(tracked.runs[1].glyphs[5].position.x, px(-6.));
        assert_eq!(layout.runs[1].glyphs[5].position.x, px(0.));
    }

    #[test]
    fn tracking_preserves_combining_marks_and_follows_visual_order() {
        let layout = gpui::LineLayout {
            width: px(20.),
            runs: vec![glyph_run(&[3, 0, 1])],
            ..Default::default()
        };
        let tracked = tracked_layout(&layout, "a\u{301}b", 2., 0., None);
        assert_eq!(tracked.width, px(24.));
        assert_eq!(tracked.runs[0].glyphs[0].position.x, px(0.));
        assert_eq!(tracked.runs[0].glyphs[1].position.x, px(2.));
        assert_eq!(tracked.runs[0].glyphs[2].position.x, px(2.));
    }
}
