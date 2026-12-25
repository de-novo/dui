//! Line composition shared by the web viewer and the browserless measurer.
//! The caller supplies the shaper and the faces available to the page.

use crate::{GlyphShape, TextMeasure, TextStyle};
use std::borrow::Cow;
use unicode_segmentation::UnicodeSegmentation;

/// The text of one line without its preserved line breaks. They end a line and draw
/// nothing, and GPUI's single-line shaper rejects them.
pub fn line_glyphs(text: &str) -> Cow<'_, str> {
    if text.contains(['\n', '\r']) {
        Cow::Owned(text.replace(['\n', '\r'], ""))
    } else {
        Cow::Borrowed(text)
    }
}

/// The size at which the glyphs of a style are drawn. Chrome cuts it to hundredths of a pixel
/// (measured with 14 sizes in three fonts): text of 13.3333px advances as at 13.33px.
/// It cuts the size before `textFit` scales the text, and not after.
pub fn glyph_size(style: &TextStyle, web: bool) -> f32 {
    let part = style.font.glyphs.map_or(1.0, |shape| shape.size);
    let size = (style.font.size * part).max(0.0);
    // The noise of the factors of a size must not take a whole hundredth away.
    let fit = style.font.fit_scale.filter(|fit| *fit > 0.0).unwrap_or(1.0);
    let cut = |size: f64| (size / fit * 100.0 + 1e-3).floor() / 100.0 * fit;
    (if web { cut(size) } else { size }) as f32
}

/// Chrome on macOS uses the advance of x, at least its nearest whole
/// pixel, and the rounded ascent for the last character of a text field.
pub fn field_character_widths(advance: f64, ascent: f64) -> (f64, f64) {
    (advance.max(advance.round()), ascent.round())
}

/// The advance after scaling glyphs and adding CSS letter and word spacing.
pub fn tracked_width(
    mut width: f64,
    text: &str,
    spacing: f64,
    word_spacing: f64,
    shape: Option<GlyphShape>,
) -> f64 {
    if let Some(shape) = shape {
        width = match shape.fixed_advance {
            Some(advance) => advance * text.graphemes(true).count() as f64,
            None => width * shape.scale_x,
        };
    }
    if spacing == 0.0 {
        return (width + crate::word_spacing_advance(text, word_spacing)).max(0.0);
    }
    (width
        + spacing * text.graphemes(true).count() as f64
        + crate::word_spacing_advance(text, word_spacing))
    .max(0.0)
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

/// Measure with the width, ascent and descent of each shaped line.
pub fn measure(
    text: &str,
    style: &TextStyle,
    available_width: Option<f64>,
    mut shape: impl FnMut(&str) -> (f64, f64, f64),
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
                let (width, ascent, descent) = shape(line);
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
        let (width, ascent, descent) = shape(&normalized);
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
            let (width, _, _) = shape(&candidate);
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
        let (width, ascent, descent) = shape(line);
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

/// The emoji em Chrome uses on macOS. The line ascent and the advance of
/// a missing emoji cluster both round this value to a whole CSS pixel.
pub fn emoji_em(size: f64) -> f64 {
    (size * 1.25).min(size.max(12.0 + size / 2.0))
}

/// Emoji presentation candidates, in UTF-8 byte order. Callers must check
/// that the actual font lacks the cluster before reserving a fallback cell.
pub fn emoji_clusters(text: &str) -> impl Iterator<Item = std::ops::Range<usize>> + '_ {
    use unicode_properties::{EmojiStatus as Status, UnicodeEmoji};
    text.grapheme_indices(true).filter_map(|(start, cluster)| {
        let mut chars = cluster.chars();
        let first = chars.next()?;
        if !first.is_emoji_char() || cluster.contains('\u{fe0e}') {
            return None;
        }
        let default = matches!(
            first.emoji_status(),
            Status::EmojiPresentation | Status::EmojiPresentationAndModifierBase
        );
        let flag = matches!(first, '🇦'..='🇿') && matches!(chars.next(), Some('🇦'..='🇿'));
        let modified = matches!(first.emoji_status(), Status::EmojiModifierBase)
            && cluster.chars().any(|ch| matches!(ch, '🏻'..='🏿'));
        let selected =
            cluster.contains('\u{fe0f}') && (!first.is_ascii() || cluster.ends_with('\u{20e3}'));
        (default || flag || modified || selected).then_some(start..start + cluster.len())
    })
}

#[cfg(test)]
mod emoji_tests {
    use super::*;

    #[test]
    fn emoji_presentation_is_one_cell_per_grapheme() {
        let text = "1 © ✌ ☺︎ 👋🏼 ✌🏼 👨‍👩‍👧‍👦 🇰🇷 😄😄 ©️ 1️⃣";
        let clusters: Vec<_> = emoji_clusters(text).map(|range| &text[range]).collect();
        assert_eq!(clusters, ["👋🏼", "✌🏼", "👨‍👩‍👧‍👦", "🇰🇷", "😄", "😄", "©️", "1️⃣"]);
        for (size, expected) in [
            (12., 15.),
            (14., 18.),
            (16., 20.),
            (18., 21.),
            (24., 24.),
            (32., 32.),
        ] {
            assert_eq!(emoji_em(size).round(), expected);
        }
    }
}
