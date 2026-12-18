use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFont {
    pub family: String,
    pub size: f64,
    pub weight: f64,
    pub italic: bool,
    pub letter_spacing: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextStyle {
    pub font: TextFont,
    pub line_height: Option<f64>,
    pub white_space: String,
    pub overflow_wrap: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextMeasure {
    pub width: f64,
    pub height: f64,
    pub ascent: f64,
}

/// Font-derived lengths in CSS pixels for one computed text style. Every field is
/// optional: a measurer that cannot prove a metric leaves it unknown rather than
/// approximating it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontMetrics {
    /// Advance width of U+0030 DIGIT ZERO (`ch`).
    pub zero_advance: Option<f64>,
    /// Font x-height (`ex`).
    pub x_height: Option<f64>,
    /// Font cap height (`cap`).
    pub cap_height: Option<f64>,
    /// Advance width of U+6C34 CJK UNIFIED IDEOGRAPH WATER (`ic`).
    pub water_advance: Option<f64>,
    /// The normal line height the measurer uses for this font.
    pub normal_line_height: Option<f64>,
    /// Average character width of the primary font in CSS pixels. Measurer
    /// implementations leave this `None` unless the primary font is proven.
    #[serde(default)]
    pub average_character_width: Option<f64>,
    /// Maximum character width of the primary font in CSS pixels, with the
    /// same provenance rule as the average width.
    #[serde(default)]
    pub maximum_character_width: Option<f64>,
    /// Height of one line at `line-height: normal` in the proven primary
    /// font, in CSS pixels. Unlike `normal_line_height`, which a measurer
    /// may estimate, implementations leave this `None` unless the primary
    /// font itself proves it.
    #[serde(default)]
    pub proven_normal_line_height: Option<f64>,
}

pub trait TextMeasurer {
    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f64>,
    ) -> TextMeasure;

    /// Constant per-character advance for an entire ASCII word, when known.
    /// Contextual shapers keep the default so each prefix is measured in context.
    fn uniform_ascii_advance(&self, _word: &str, _style: &TextStyle) -> Option<f64> {
        None
    }

    /// Raw ascent/descent metrics for the shaped text run, when the platform
    /// measurer exposes them. These may include glyph fallback fonts and are
    /// independent of the CSS line-height. They are used for `line-height:
    /// normal` inline layout.
    fn shaped_font_metrics(&mut self, _text: &str, _style: &TextStyle) -> Option<(f64, f64)> {
        None
    }

    /// Raw ascent/descent metrics of the first available font in the style's
    /// font-family list, when the platform measurer exposes them. CSS explicit
    /// line-height layout uses only this font's metrics; glyph fallback fonts
    /// must not be mixed into the result. These metrics are independent of the
    /// CSS line-height and of the shaped text.
    fn first_available_font_metrics(&mut self, _style: &TextStyle) -> Option<(f64, f64)> {
        None
    }

    /// Font-relative unit metrics for the same font data used by text measurement.
    /// Implementations leave metrics they cannot prove as `None`.
    fn font_metrics(&mut self, _style: &TextStyle) -> FontMetrics {
        FontMetrics::default()
    }
}

#[derive(Clone, Debug)]
pub struct DeterministicTextMeasurer {
    pub glyph_width_ratio: f64,
    pub wide_glyph_width_ratio: f64,
    pub average_character_width_ratio: f64,
    pub maximum_character_width_ratio: f64,
}

impl Default for DeterministicTextMeasurer {
    fn default() -> Self {
        Self {
            glyph_width_ratio: 0.52,
            wide_glyph_width_ratio: 1.0,
            average_character_width_ratio: 0.52,
            maximum_character_width_ratio: 1.0,
        }
    }
}

impl DeterministicTextMeasurer {
    fn grapheme_width(&self, ch: char, size: f64) -> f64 {
        let ratio = if ch.is_ascii() {
            self.glyph_width_ratio
        } else {
            self.wide_glyph_width_ratio
        };
        if ch.is_whitespace() {
            size * 0.28
        } else {
            size * ratio
        }
    }
}

impl TextMeasurer for DeterministicTextMeasurer {
    fn uniform_ascii_advance(&self, word: &str, style: &TextStyle) -> Option<f64> {
        word.bytes()
            .all(|b| b.is_ascii_graphic())
            .then(|| self.grapheme_width('0', style.font.size.max(0.0)) + style.font.letter_spacing)
    }

    fn font_metrics(&mut self, style: &TextStyle) -> FontMetrics {
        let size = style.font.size.max(0.0);
        FontMetrics {
            zero_advance: Some(size * self.glyph_width_ratio),
            x_height: None,
            cap_height: None,
            water_advance: Some(size * self.wide_glyph_width_ratio),
            normal_line_height: Some((size * 1.2).max(size)),
            average_character_width: Some(size * self.average_character_width_ratio),
            maximum_character_width: Some(size * self.maximum_character_width_ratio),
            proven_normal_line_height: Some((size * 1.2).max(size)),
        }
    }

    fn measure(
        &mut self,
        text: &str,
        style: &TextStyle,
        available_width: Option<f64>,
    ) -> TextMeasure {
        let size = style.font.size.max(0.0);
        let spacing = style.font.letter_spacing;
        // A generic fixed-pitch face gives an ASCII space the same advance
        // as an ASCII glyph. This is still the deterministic estimate, never
        // evidence for any particular local or archived font.
        let family = style.font.family.split(',').next().unwrap_or("").trim();
        let fixed_pitch =
            family.eq_ignore_ascii_case("monospace") || family.eq_ignore_ascii_case("ui-monospace");
        let width_of = |value: &str| -> f64 {
            value
                .chars()
                .map(|ch| {
                    let glyph = if fixed_pitch && ch == ' ' { '0' } else { ch };
                    self.grapheme_width(glyph, size) + spacing
                })
                .sum()
        };
        measure_with_advances(text, style, available_width, |value| Some(width_of(value)))
            .expect("deterministic widths are always available")
    }
}

/// Keep whitespace, line heights and greedy word wrapping consistent for callers
/// supplying their own advances. Missing evidence invalidates the entire run.
pub fn measure_with_advances(
    text: &str,
    style: &TextStyle,
    available_width: Option<f64>,
    mut width_of: impl FnMut(&str) -> Option<f64>,
) -> Option<TextMeasure> {
    let size = style.font.size.max(0.0);
    let normalized = if style.white_space.starts_with("pre") {
        text.to_owned()
    } else {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let mut lines: Vec<String> = Vec::new();
    let nowrap = style.white_space == "nowrap" || style.white_space == "pre";
    for hard_line in normalized.split('\n') {
        if nowrap || available_width.is_none() {
            lines.push(hard_line.to_owned());
            continue;
        }
        let limit = available_width.unwrap_or(f64::INFINITY);
        let mut current = String::new();
        for word in hard_line.split(' ') {
            let candidate = if current.is_empty() {
                word.to_owned()
            } else {
                format!("{current} {word}")
            };
            if !current.is_empty() && width_of(&candidate)? > limit {
                lines.push(current);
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
    for line in &lines {
        max_width = max_width.max(width_of(line)?);
    }
    let line_height = style.line_height.unwrap_or(size * 1.2).max(size);
    Some(TextMeasure {
        width: max_width,
        height: line_height * lines.len() as f64,
        ascent: line_height * 0.8,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(size: f64, line_height: f64) -> TextStyle {
        TextStyle {
            font: TextFont {
                family: "test".to_owned(),
                size,
                weight: 400.0,
                italic: false,
                letter_spacing: 0.0,
            },
            line_height: Some(line_height),
            white_space: "normal".to_owned(),
            overflow_wrap: "normal".to_owned(),
        }
    }

    #[test]
    fn deterministic_measurer_wraps_at_words_not_inside_a_word() {
        let mut measurer = DeterministicTextMeasurer::default();
        let measured = measurer.measure("aa bb", &style(10.0, 12.0), Some(20.0));
        assert_eq!(measured.height, 24.0);
        assert!(measured.width <= 20.0);
        let one_line = measurer.measure("abcdef", &style(10.0, 12.0), Some(10.0));
        assert_eq!(one_line.height, 12.0);
    }

    #[test]
    fn deterministic_measurement_is_repeatable() {
        let mut first = DeterministicTextMeasurer::default();
        let mut second = DeterministicTextMeasurer::default();
        let style = style(13.0, 18.0);
        assert_eq!(
            first.measure("deterministic text", &style, Some(80.0)),
            second.measure("deterministic text", &style, Some(80.0))
        );
    }
}
