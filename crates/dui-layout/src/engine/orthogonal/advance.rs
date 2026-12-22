//! How far upright characters advance along a vertical line.
//!
//! The logical layout of a vertical subtree lays its lines out along `x`. A sideways run
//! advances by its horizontal advances, but an upright character takes a cell as long as
//! the font is high: its ascent and descent, each rounded (measured in Chrome; CSS Writing
//! Modes 4 §5.1 leaves the vertical metrics to the font). [`UprightAdvances`] measures the
//! logical text that way, so lines break and cells are placed by the advances Chrome uses.

use super::upright::Glyphs;
use crate::measure::{FontMetrics, TextMeasure, TextMeasurer, TextStyle};

/// The measurer cannot give the vertical advance of an upright character.
pub(super) const UNKNOWN: &str = "verticalGlyphOrientation: the text measurer does not know the \
     vertical advance of an upright character, as for a face the style does not name; its \
     horizontal advance is used";
/// Elements of the subtree set different orientations.
pub(super) const MIXED_ORIENTATIONS: &str = "verticalGlyphOrientation: a vertical subtree \
     whose elements set different orientations advances by the orientation of its root";

/// A measurer for the logical layout of a vertical subtree whose glyphs stand as `glyphs`.
pub(super) struct UprightAdvances<'m> {
    inner: &'m mut dyn TextMeasurer,
    glyphs: Glyphs,
    /// Reasons met while measuring.
    pub unresolved: Vec<&'static str>,
}

impl<'m> UprightAdvances<'m> {
    pub(super) fn new(inner: &'m mut dyn TextMeasurer, glyphs: Glyphs) -> Self {
        UprightAdvances {
            inner,
            glyphs,
            unresolved: Vec::new(),
        }
    }

    pub(super) fn note(&mut self, reason: &'static str) {
        if !self.unresolved.contains(&reason) {
            self.unresolved.push(reason);
        }
    }

    /// The width of `text` on one line: as the font sets it, with each upright character's
    /// horizontal advance replaced by its cell.
    fn line_width(&mut self, text: &str, style: &TextStyle) -> f64 {
        let mut width = self.inner.measure(text, style, None).width;
        let glyphs = self.glyphs;
        for ch in text.chars().filter(|ch| glyphs.stands(*ch)) {
            width += self.cell(ch, style) - self.alone(ch, style);
        }
        width
    }

    /// The length an upright character takes along the line: its vertical advance and the
    /// letter spacing after it.
    fn cell(&mut self, ch: char, style: &TextStyle) -> f64 {
        let Some(advance) = self.inner.upright_advance(ch, style) else {
            self.note(UNKNOWN);
            return self.alone(ch, style);
        };
        advance + style.font.letter_spacing
    }

    /// The horizontal advance of one character set on its own, a space included.
    fn alone(&mut self, ch: char, style: &TextStyle) -> f64 {
        let mut kept = style.clone();
        kept.white_space = "pre".to_owned();
        self.sideways(ch.encode_utf8(&mut [0; 4]), &kept)
    }

    /// The ascent and descent of the style's first available font, rounded as Chrome rounds
    /// the font's metrics.
    pub(super) fn rounded_metrics(&mut self, style: &TextStyle) -> (f64, f64) {
        let (ascent, descent) = self
            .inner
            .first_available_font_metrics(style)
            .unwrap_or_else(|| {
                let measure = self.inner.measure("国", style, None);
                (measure.ascent, (measure.height - measure.ascent).max(0.0))
            });
        (ascent.round(), descent.round())
    }

    /// The horizontal advance of `text`, as it is set sideways.
    pub(super) fn sideways(&mut self, text: &str, style: &TextStyle) -> f64 {
        self.inner.measure(text, style, None).width
    }

    /// `text` broken at its spaces into lines no longer than `limit` where it can be, each
    /// as high as `line`.
    fn wrapped(
        &mut self,
        text: &str,
        style: &TextStyle,
        limit: f64,
        line: TextMeasure,
    ) -> TextMeasure {
        let (mut lines, mut widest) = (0_u32, 0.0_f64);
        let mut current = String::new();
        for word in text.split(' ').filter(|word| !word.is_empty()) {
            let candidate = if current.is_empty() {
                word.to_owned()
            } else {
                format!("{current} {word}")
            };
            if !current.is_empty() && self.line_width(&candidate, style) > limit {
                widest = widest.max(self.line_width(&current, style));
                lines += 1;
                current = word.to_owned();
            } else {
                current = candidate;
            }
        }
        widest = widest.max(self.line_width(&current, style));
        TextMeasure {
            width: widest,
            height: line.height * f64::from(lines + 1),
            ascent: line.ascent,
        }
    }
}

impl TextMeasurer for UprightAdvances<'_> {
    fn measure(&mut self, text: &str, style: &TextStyle, available: Option<f64>) -> TextMeasure {
        if !text.chars().any(|ch| self.glyphs.stands(ch)) {
            return self.inner.measure(text, style, available);
        }
        let line = self.inner.measure(text, style, None);
        let width = self.line_width(text, style);
        match available {
            Some(limit) if width > limit => self.wrapped(text, style, limit, line),
            Some(_) | None => TextMeasure { width, ..line },
        }
    }

    fn uniform_ascii_advance(&self, word: &str, style: &TextStyle) -> Option<f64> {
        if word.chars().any(|ch| self.glyphs.stands(ch)) {
            return None;
        }
        self.inner.uniform_ascii_advance(word, style)
    }

    fn shaped_font_metrics(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        self.inner.shaped_font_metrics(text, style)
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        self.inner.first_available_font_metrics(style)
    }

    fn glyph_ink(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        self.inner.glyph_ink(text, style)
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        self.inner.font_metrics(style)
    }

    fn normal_line_height_unknown_reason(&mut self, style: &TextStyle) -> Option<String> {
        self.inner.normal_line_height_unknown_reason(style)
    }

    fn first_available_font_metrics_unknown_reason(&mut self, style: &TextStyle) -> Option<String> {
        self.inner
            .first_available_font_metrics_unknown_reason(style)
    }

    fn upright_advance(&mut self, ch: char, style: &TextStyle) -> Option<f64> {
        self.inner.upright_advance(ch, style)
    }

    fn font_bounds(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        self.inner.font_bounds(style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::measure::DeterministicTextMeasurer;

    /// Each character 10 wide; upright cells 17 long, as Arial 16px in Chrome.
    struct Cells(DeterministicTextMeasurer);

    impl TextMeasurer for Cells {
        fn measure(&mut self, text: &str, style: &TextStyle, limit: Option<f64>) -> TextMeasure {
            let mut measure = self.0.measure(text, style, limit);
            measure.width = 10.0 * text.chars().count() as f64;
            measure
        }

        fn upright_advance(&mut self, _ch: char, _style: &TextStyle) -> Option<f64> {
            Some(17.0)
        }
    }

    #[test]
    fn upright_characters_advance_by_their_cells_and_sideways_runs_by_their_widths() {
        let mut cells = Cells(DeterministicTextMeasurer::default());
        let style = TextStyle::default();
        let mut upright = UprightAdvances::new(&mut cells, Glyphs::Upright);
        assert_eq!(upright.measure("Ab x", &style, None).width, 68.0);
        let mut mixed = UprightAdvances::new(&mut cells, Glyphs::Mixed);
        assert_eq!(mixed.measure("Ab 国x", &style, None).width, 57.0);
        assert_eq!(mixed.uniform_ascii_advance("Ab", &style), None);
        let mut spaced = TextStyle::default();
        spaced.font.letter_spacing = 3.0;
        let mut upright = UprightAdvances::new(&mut cells, Glyphs::Upright);
        assert_eq!(upright.measure("Ab", &spaced, None).width, 40.0);
        assert_eq!(upright.measure("Ab x", &spaced, Some(45.0)).width, 40.0);
        assert!(upright.unresolved.is_empty());
    }

    #[test]
    fn an_unknown_upright_advance_is_reported() {
        let mut plain = DeterministicTextMeasurer::default();
        let mut upright = UprightAdvances::new(&mut plain, Glyphs::Upright);
        upright.measure("Ab", &TextStyle::default(), None);
        assert_eq!(upright.unresolved, [UNKNOWN]);
    }
}
