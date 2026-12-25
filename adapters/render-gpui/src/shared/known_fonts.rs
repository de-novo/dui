//! What one layout has asked the fonts already. Lines are measured again for every width a box
//! is tried in, most of their texts are the same, and every element asks for the metrics of its
//! font.

use dui_layout::{FontMetrics, TextFont};
use std::collections::HashMap;

/// What shaping a text on one line gives.
#[derive(Clone, Copy)]
pub(super) struct Shaped {
    pub(super) width: f64,
    /// The room its line needs over and under the baseline with `line-height: normal`.
    pub(super) over: f64,
    pub(super) under: f64,
    /// Its glyphs, and those the fonts do not have.
    pub(super) glyphs: usize,
    pub(super) missing: usize,
}

struct KnownFont {
    font: TextFont,
    metrics: Option<FontMetrics>,
    texts: HashMap<String, Shaped>,
}

/// A page has few fonts and asks about one of them many times in a row, so the font asked
/// about last is looked at first.
#[derive(Default)]
pub(super) struct KnownFonts {
    fonts: Vec<KnownFont>,
    last: usize,
}

impl KnownFonts {
    fn find(&mut self, font: &TextFont) -> Option<&mut KnownFont> {
        let is_it = |known: &KnownFont| known.font == *font;
        if !self.fonts.get(self.last).is_some_and(is_it) {
            self.last = self.fonts.iter().position(is_it)?;
        }
        self.fonts.get_mut(self.last)
    }

    fn find_or_add(&mut self, font: &TextFont) -> &mut KnownFont {
        if self.find(font).is_none() {
            self.last = self.fonts.len();
            self.fonts.push(KnownFont {
                font: font.clone(),
                metrics: None,
                texts: HashMap::new(),
            });
        }
        &mut self.fonts[self.last]
    }

    pub(super) fn text(&mut self, text: &str, font: &TextFont) -> Option<Shaped> {
        self.find(font)?.texts.get(text).copied()
    }

    pub(super) fn keep_text(&mut self, text: &str, font: &TextFont, shaped: Shaped) {
        let known = self.find_or_add(font);
        known.texts.insert(text.to_owned(), shaped);
    }

    pub(super) fn metrics(&mut self, font: &TextFont) -> Option<FontMetrics> {
        self.find(font)?.metrics
    }

    pub(super) fn keep_metrics(&mut self, font: &TextFont, metrics: FontMetrics) {
        self.find_or_add(font).metrics = Some(metrics);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_known_for_the_font_that_was_asked() {
        let font = |size| TextFont {
            family: "serif".to_owned(),
            size,
            weight: 400.0,
            ..TextFont::default()
        };
        let shaped = |width| Shaped {
            width,
            over: 12.0,
            under: 4.0,
            glyphs: 4,
            missing: 0,
        };
        let mut fonts = KnownFonts::default();
        fonts.keep_text("word", &font(16.0), shaped(30.0));
        fonts.keep_text("word", &font(8.0), shaped(15.0));
        let mut width = |text, size| fonts.text(text, &font(size)).map(|shaped| shaped.width);
        assert_eq!(width("word", 16.0), Some(30.0));
        assert_eq!(width("word", 8.0), Some(15.0));
        assert_eq!(width("word", 9.0), None);
        assert_eq!(width("other", 16.0), None);
        let metrics = FontMetrics {
            x_height: Some(7.0),
            ..FontMetrics::default()
        };
        fonts.keep_metrics(&font(16.0), metrics);
        assert_eq!(fonts.metrics(&font(16.0)), Some(metrics));
        assert_eq!(fonts.metrics(&font(8.0)), None);
        assert!(fonts.text("word", &font(16.0)).is_some());
    }
}
