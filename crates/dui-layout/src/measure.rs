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
    pub line_height: f64,
    pub white_space: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextMeasure {
    pub width: f64,
    pub height: f64,
    pub ascent: f64,
}

pub trait TextMeasurer {
    fn measure(&mut self, text: &str, style: &TextStyle, available_width: Option<f64>) -> TextMeasure;
}

#[derive(Clone, Debug)]
pub struct DeterministicTextMeasurer {
    pub glyph_width_ratio: f64,
    pub wide_glyph_width_ratio: f64,
}

impl Default for DeterministicTextMeasurer {
    fn default() -> Self {
        Self { glyph_width_ratio: 0.52, wide_glyph_width_ratio: 1.0 }
    }
}

impl DeterministicTextMeasurer {
    fn grapheme_width(&self, ch: char, size: f64) -> f64 {
        let ratio = if ch.is_ascii() { self.glyph_width_ratio } else { self.wide_glyph_width_ratio };
        if ch.is_whitespace() { size * 0.28 } else { size * ratio }
    }
}

impl TextMeasurer for DeterministicTextMeasurer {
    fn measure(&mut self, text: &str, style: &TextStyle, available_width: Option<f64>) -> TextMeasure {
        let size = style.font.size.max(0.0);
        let spacing = style.font.letter_spacing;
        let width_of = |value: &str| -> f64 {
            value
                .chars()
                .map(|ch| self.grapheme_width(ch, size) + spacing)
                .sum()
        };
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
                if !current.is_empty() && width_of(&candidate) > limit {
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
        let max_width = lines.iter().map(|line| width_of(line)).fold(0.0f64, f64::max);
        let line_height = style.line_height.max(size);
        TextMeasure {
            width: max_width,
            height: line_height * lines.len() as f64,
            ascent: line_height * 0.8,
        }
    }
}
