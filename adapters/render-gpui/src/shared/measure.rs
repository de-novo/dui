//! Measures text for the layout with the text system that paints it.

use super::{
    formula_text,
    known_fonts::{KnownFonts, Shaped},
    text_font,
    text_runs::{GlyphCoverage, line_glyphs, styled_runs, tracked_width},
    vertical_metrics, whole_pixels,
};
use dui_layout::{
    TextMeasure, TextMeasurer, TextStyle, UprightForm,
    math_font::{MathConstants, MathInk},
    math_sign::{Sign, SignAxis},
};
use gpui::{Pixels, SharedString, WindowTextSystem, px};
use std::rc::Rc;

/// Text measurement backed by GPUI's own text system. The wrapping and line composition
/// follow the shared `TextMeasurer` contract used by the other platform measurers:
/// white-space normalization, word wrapping at spaces within the available width and
/// normal line height from rounded shaped ascent and descent.
pub(crate) struct GpuiTextMeasurer {
    text_system: Rc<WindowTextSystem>,
    coverage: GlyphCoverage,
    /// The model comes from web sources: see [`text_font::is_web`].
    web: bool,
    /// Device pixels in a CSS pixel.
    device: f32,
    known: KnownFonts,
}

impl GpuiTextMeasurer {
    pub(super) fn new(
        text_system: Rc<WindowTextSystem>,
        coverage: GlyphCoverage,
        web: bool,
        device: f32,
    ) -> Self {
        Self {
            text_system,
            coverage,
            web,
            device,
            known: KnownFonts::default(),
        }
    }

    /// The width of a piece of text and the room its lines need over and under the baseline
    /// with `line-height: normal`.
    fn shape(&mut self, text: &str, style: &TextStyle) -> (f64, f64, f64) {
        crate::WIP_TEXT.with(|t| t[0].set(t[0].get() + 1.0));
        let shaped = self.known.text(text, &style.font).unwrap_or_else(|| {
            let before = (self.coverage.total.get(), self.coverage.missing.get());
            let began = web_time::Instant::now();
            let (width, over, under) = self.shape_anew(text, style);
            crate::WIP_TEXT.with(|t| {
                t[1].set(t[1].get() + 1.0);
                t[2].set(t[2].get() + began.elapsed().as_secs_f64() * 1e3);
            });
            let shaped = Shaped {
                width,
                over,
                under,
                glyphs: self.coverage.total.replace(before.0) - before.0,
                missing: self.coverage.missing.replace(before.1) - before.1,
            };
            self.known.keep_text(text, &style.font, shaped);
            shaped
        });
        // A repeated text counts each time.
        let GlyphCoverage { total, missing } = &self.coverage;
        total.set(total.get() + shaped.glyphs);
        missing.set(missing.get() + shaped.missing);
        (shaped.width, shaped.over, shaped.under)
    }

    fn shape_anew(&self, text: &str, style: &TextStyle) -> (f64, f64, f64) {
        if text.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let glyphs = line_glyphs(text);
        if glyphs.is_empty() {
            // A line break alone has the font's metrics and no advance.
            let (_, over, under) = self.shape_anew(" ", style);
            return (0.0, over, under);
        }
        let text = glyphs.as_ref();
        let size = text_font::glyph_size(style, self.web);
        let runs = styled_runs(&self.text_system, text, style, self.web);
        let mut line =
            self.text_system
                .shape_line(SharedString::from(text.to_owned()), px(size), &runs, None);
        if let Some(unit) = style.font.glyphs.and_then(|glyphs| glyphs.whole_advances) {
            let units = (self.device.recip(), 1.0);
            *line = whole_pixels::advances(&line, text, &self.text_system, unit, units).into();
        }
        self.coverage.count_line(&line);
        // CSS letter-spacing applies after every typographic character, including the last.
        let width = tracked_width(
            line.width,
            text,
            style.font.letter_spacing,
            style.font.word_spacing,
            style.font.glyphs,
        );
        let (over, under) =
            text_font::line_extent(&self.text_system, &line, &runs, style, self.web);
        (width, over, under)
    }

    fn metrics_anew(&self, style: &TextStyle) -> dui_layout::FontMetrics {
        // The cap height and x-height of the first available font, as the font tables
        // give them (CSS Values §6.1.1 `cap` and `ex`), and the advances of its `0` and `水`.
        // A font without the glyph uses 0.5em for `ch` and 1em for `ic`.
        let size = px(style.font.size.max(0.0) as f32);
        let first = styled_runs(&self.text_system, "x", style, self.web)
            .first()
            .map(|run| self.text_system.resolve_font(&run.font));
        let metric = |value: Pixels| Some(f64::from(f32::from(value))).filter(|value| *value > 0.0);
        let em = style.font.size.max(0.0);
        let advance = |glyph: char, fallback: f64| {
            first
                .and_then(|id| self.text_system.advance(id, size, glyph).ok())
                .and_then(|advance| metric(advance.width))
                .unwrap_or(fallback)
        };
        let zero_advance = Some(advance('0', em * 0.5));
        let water_advance = Some(advance('水', em));
        let water_height = first.and_then(|id| match self.text_system.advance(id, size, '水') {
            Ok(_) => vertical_metrics::upright_advance(&self.text_system, '水', style, self.web),
            Err(_) => Some(em),
        });
        dui_layout::FontMetrics {
            normal_line_height: Some(text_font::first_line_extent(
                &self.text_system,
                style,
                self.web,
            ))
            .map(|(over, under)| over + under)
            .filter(|height| *height > 0.0),
            cap_height: first.and_then(|id| metric(self.text_system.cap_height(id, size))),
            x_height: first.and_then(|id| text_font::x_height(&self.text_system, id, em, self.web)),
            zero_advance,
            water_advance,
            water_height,
            em_box_descent: text_font::em_box_descent(&self.text_system, style, self.web),
            glyph_extent: text_font::glyph_extent(&self.text_system, style, self.web),
        }
    }
}

fn normalized_text(text: &str, white_space: &str) -> String {
    if white_space.starts_with("pre") {
        return text.to_owned();
    }
    let mut output = String::new();
    let mut pending_space = false;
    for character in text.chars() {
        if matches!(character, ' ' | '\t' | '\r' | '\n' | '\x0c') {
            pending_space = true;
        } else {
            if pending_space && !output.is_empty() {
                output.push(' ');
            }
            pending_space = false;
            output.push(character);
        }
    }
    if pending_space && !output.is_empty() {
        output.push(' ');
    }
    if text.starts_with([' ', '\t', '\r', '\n', '\x0c']) && !output.starts_with(' ') {
        output.insert(0, ' ');
    }
    output
}

impl TextMeasurer for GpuiTextMeasurer {
    fn device_scale(&mut self) -> f64 {
        self.device.into()
    }

    fn symbol_extent(
        &mut self,
        symbol: &dui_core::source_model::Symbol,
        weight: f64,
        variant: &str,
        scale: &str,
    ) -> Option<(f64, f64)> {
        crate::symbol::system_extent(symbol, weight as f32, variant, scale)
    }

    fn hyphenation(&mut self, word: &str, language: &str) -> Option<Vec<usize>> {
        crate::hyphenation::places(word, language)
    }

    fn has_glyph_for(&mut self, feature: &str, ch: char, style: &TextStyle) -> bool {
        text_font::has_glyph_for(&self.text_system, style, self.web, feature, ch)
    }

    fn shaped_font_metrics(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        let (_, over, under) = self.shape(text, style);
        (over + under > 0.0).then_some((over, under))
    }

    fn first_available_font_metrics(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        let font = text_font::first_metrics(&self.text_system, style, self.web);
        (font.ascent + font.descent > 0.0).then_some((font.ascent, font.descent))
    }

    fn glyph_ink(&mut self, text: &str, style: &TextStyle) -> Option<(f64, f64)> {
        let mut chars = text.chars();
        let (Some(glyph), None) = (chars.next(), chars.next()) else {
            return None;
        };
        let runs = styled_runs(&self.text_system, text, style, self.web);
        let size = px(style.font.size.max(0.0) as f32);
        let line =
            self.text_system
                .shape_line(SharedString::from(text.to_owned()), size, &runs, None);
        let (left, right) = text_font::glyph_ink(&self.text_system, &line, glyph)?;
        Some((f32::from(left).into(), f32::from(right).into()))
    }

    fn font_metrics(&mut self, style: &TextStyle) -> dui_layout::FontMetrics {
        if let Some(metrics) = self.known.metrics(&style.font) {
            return metrics;
        }
        let began = web_time::Instant::now();
        let metrics = self.metrics_anew(style);
        crate::WIP_TEXT.with(|t| {
            t[3].set(t[3].get() + 1.0);
            t[4].set(t[4].get() + began.elapsed().as_secs_f64() * 1e3);
        });
        self.known.keep_metrics(&style.font, metrics);
        metrics
    }

    fn math_constants(&mut self, style: &TextStyle) -> Option<MathConstants> {
        formula_text::constants(&self.text_system, style, self.web)
    }

    fn math_ink(&mut self, text: &str, style: &TextStyle) -> Option<MathInk> {
        formula_text::ink(&self.text_system, text, style, self.web)
    }

    fn math_sign(
        &mut self,
        ch: char,
        style: &TextStyle,
        axis: SignAxis,
        right_to_left: bool,
    ) -> Option<Sign> {
        let shown = (ch, right_to_left);
        formula_text::sign(&self.text_system, shown, style, axis, self.web)
    }

    fn upright_advance(&mut self, ch: char, style: &TextStyle) -> Option<f64> {
        vertical_metrics::upright_advance(&self.text_system, ch, style, self.web)
    }

    fn upright_form(&mut self, ch: char, style: &TextStyle) -> Option<UprightForm> {
        vertical_metrics::upright_form(&self.text_system, ch, style, self.web)
    }

    fn field_character_widths(&mut self, style: &TextStyle) -> Option<(f64, f64)> {
        text_font::field_character_widths(&self.text_system, style, self.web)
    }

    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f64>,
    ) -> TextMeasure {
        if text.is_empty() {
            return TextMeasure {
                width: 0.0,
                height: 0.0,
                ascent: 0.0,
            };
        }
        let size = style.font.size.max(0.0);
        let line_height_of = |ascent: f64, descent: f64| -> f64 {
            match style.line_height {
                None => {
                    let normal = ascent + descent;
                    if normal > 0.0 {
                        normal
                    } else {
                        (size * 1.2).max(size)
                    }
                }
                Some(explicit) => explicit.max(0.0),
            }
        };
        let preserve = style.white_space.starts_with("pre");
        let nowrap = style.white_space == "nowrap" || style.white_space == "pre";
        let normalized = normalized_text(text, &style.white_space);

        if nowrap || available_width.is_none() {
            if preserve && normalized.contains('\n') {
                let mut max_width = 0.0f64;
                let mut first_ascent = 0.0f64;
                let mut height = 0.0f64;
                for line in normalized.split('\n') {
                    let (width, ascent, descent) = self.shape(line, style);
                    max_width = max_width.max(width);
                    if first_ascent == 0.0 {
                        first_ascent = ascent;
                    }
                    height += line_height_of(ascent, descent);
                }
                return TextMeasure {
                    width: max_width,
                    height,
                    ascent: first_ascent,
                };
            }
            let (width, ascent, descent) = self.shape(&normalized, style);
            return TextMeasure {
                width,
                height: line_height_of(ascent, descent),
                ascent,
            };
        }

        let limit = available_width.unwrap_or(f64::INFINITY);
        let mut lines: Vec<String> = Vec::new();
        for hard_line in normalized.split('\n') {
            let mut current = String::new();
            for word in hard_line.split(' ').filter(|word| !word.is_empty()) {
                let candidate = if current.is_empty() {
                    word.to_owned()
                } else {
                    format!("{current} {word}")
                };
                let (width, _, _) = self.shape(&candidate, style);
                if !current.is_empty() && width > limit {
                    lines.push(std::mem::take(&mut current));
                    current = word.to_owned();
                } else {
                    current = candidate;
                }
            }
            lines.push(current);
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        let mut max_width = 0.0f64;
        let mut first_ascent = size * 0.8;
        let mut height = 0.0f64;
        for line in &lines {
            let (width, ascent, descent) = self.shape(line, style);
            max_width = max_width.max(width);
            first_ascent = ascent;
            height += line_height_of(ascent, descent);
        }
        TextMeasure {
            width: max_width,
            height,
            ascent: first_ascent,
        }
    }
}
