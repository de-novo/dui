//! Glyphs stretched along the line and leaning about their baseline (`glyphScaleX`,
//! `glyphSkewX`), as a native text system's horizontal text scale and skew set them.
//!
//! Android `Paint.setTextScaleX` stretches the glyphs and their advances by the factor;
//! `Paint.setTextSkewX` and `NSAttributedString` obliqueness lean them without changing
//! the advances (developer.android.com/reference/android/graphics/Paint#setTextScaleX(float),
//! developer.apple.com/documentation/foundation/nsattributedstring/key/obliqueness). Layout
//! measures stretched text through [`Scaled`], which multiplies every advance; the painter
//! draws the glyphs at their natural width under the scale, and leans them about the baseline.

use crate::measure::{FontMetrics, GlyphTransform, TextMeasure, TextMeasurer, TextStyle};
use crate::style::ComputedStyle;
use dui_core::source_model as sm;

/// The scale and lean the style gives its glyphs, when it changes them.
pub(crate) fn of(style: &ComputedStyle) -> Option<GlyphTransform> {
    let number = |property| match style.values.get(&property) {
        Some(sm::StyleValue::Number { value }) if value.is_finite() => Some(*value),
        Some(_) | None => None,
    };
    let scale = number(sm::StyleProperty::GlyphScaleX).filter(|scale| *scale > 0.0);
    let skew = number(sm::StyleProperty::GlyphSkewX);
    let transform = GlyphTransform {
        scale: scale.unwrap_or(1.0),
        skew: skew.unwrap_or(0.0),
    };
    (transform.scale != 1.0 || transform.skew != 0.0).then_some(transform)
}

/// The factor a style stretches its advances by.
fn scale_of(style: &TextStyle) -> f64 {
    style
        .font
        .glyph_transform
        .map_or(1.0, |transform| transform.scale)
}

/// A measurer that stretches the advances of scaled text, and measures everything else as
/// the measurer it wraps.
pub(crate) struct Scaled<'m> {
    inner: &'m mut dyn TextMeasurer,
}

impl<'m> Scaled<'m> {
    pub(crate) fn new(inner: &'m mut dyn TextMeasurer) -> Self {
        Self { inner }
    }
}

impl TextMeasurer for Scaled<'_> {
    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f64>,
    ) -> TextMeasure {
        let scale = scale_of(style);
        if scale == 1.0 {
            return self.inner.measure(text, style, available_width);
        }
        // The wrapped measurer sees the natural glyphs, so a second wrapper does not scale
        // them again.
        let mut natural = style.clone();
        natural.font.glyph_transform = None;
        let mut measured =
            self.inner
                .measure(text, &natural, available_width.map(|width| width / scale));
        measured.width *= scale;
        measured
    }

    fn uniform_ascii_advance(&self, word: &str, style: &TextStyle) -> Option<f64> {
        let mut natural = style.clone();
        natural.font.glyph_transform = None;
        self.inner
            .uniform_ascii_advance(word, &natural)
            .map(|advance| advance * scale_of(style))
    }

    fn shaped_font_metrics(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        self.inner.shaped_font_metrics(text, style)
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        self.inner.first_available_font_metrics(style)
    }

    fn glyph_ink(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        let mut natural = style.clone();
        natural.font.glyph_transform = None;
        let scale = scale_of(style);
        self.inner
            .glyph_ink(text, &natural)
            .map(|(left, right)| (left * scale, right * scale))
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

    #[test]
    fn scaled_text_takes_its_advances_times_the_scale() {
        let mut plain = DeterministicTextMeasurer::default();
        let mut style = TextStyle::default();
        style.font.size = 10.0;
        let natural = plain.measure("abc", &style, None).width;
        style.font.glyph_transform = Some(GlyphTransform {
            scale: 1.5,
            skew: 0.25,
        });
        let mut inner = DeterministicTextMeasurer::default();
        let mut scaled = Scaled::new(&mut inner);
        assert_eq!(scaled.measure("abc", &style, None).width, natural * 1.5);
        style.font.glyph_transform = Some(GlyphTransform {
            scale: 1.0,
            skew: 0.25,
        });
        assert_eq!(scaled.measure("abc", &style, None).width, natural);
    }
}
