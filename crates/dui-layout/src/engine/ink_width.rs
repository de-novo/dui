//! `textWidthMeasure`: lines whose width holds the ink of the glyphs at their ends, not only
//! the advances (Android `TextView.setUseBoundsForWidth`).
//!
//! As in AOSP `TextLine.metrics`, ink before the start and after the end makes a line wider.
//! The text still starts at the start of the line, unless the style moves it by the ink that
//! starts before it (`Layout.draw`, `setShiftDrawingOffsetForStartOverhang`).

use super::{
    inline::{
        items::{InlineLineEntry, InlineToken},
        line_box::InlineLine,
    },
    style_values::keyword,
};
use crate::{
    measure::{TextMeasurer, TextStyle},
    style::ComputedStyle,
};
use dui_core::source_model as sm;

/// The ink of a token outside its advance.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Overhang {
    start: f64,
    end: f64,
    /// The text moves so that the ink before it is inside the box.
    shifts: bool,
}

/// The ink of a character before its place and after its advance.
fn outside(ch: char, style: &TextStyle, measurer: &mut dyn TextMeasurer) -> (f64, f64) {
    let text = ch.encode_utf8(&mut [0; 4]).to_owned();
    let Some((left, right)) = measurer.glyph_ink(&text, style) else {
        return (0.0, 0.0);
    };
    let advance = measurer.measure(&text, style, None).width;
    ((-left).max(0.0), (right - advance).max(0.0))
}

/// Gives the words of a block the ink outside them, when its style counts it.
pub(super) fn plan(
    style: &ComputedStyle,
    tokens: &mut [InlineToken],
    measurer: &mut dyn TextMeasurer,
) {
    let shifts = match keyword(&style.values, sm::StyleProperty::TextWidthMeasure) {
        Some("ink") => false,
        Some("ink-shifted") => true,
        _ => return,
    };
    for token in tokens {
        if token.atomic.is_some() || token.collapsible_space() {
            continue;
        }
        let ends = [
            token
                .segments
                .first()
                .and_then(|part| Some((part.text.chars().next()?, part))),
            token
                .segments
                .last()
                .and_then(|part| Some((part.text.chars().last()?, part))),
        ];
        let [start, end] =
            ends.map(|at| at.map_or((0.0, 0.0), |(ch, part)| outside(ch, &part.style, measurer)));
        token.overhang = Overhang {
            start: start.0,
            end: end.1,
            shifts,
        };
    }
}

/// How much wider the ink makes a line from the first to the last of `tokens`.
///
/// A line asks for every word that may still join it, so only its two ends are looked for.
pub(super) fn of<'a>(tokens: impl DoubleEndedIterator<Item = &'a InlineToken>) -> f64 {
    let mut words = tokens.filter(|token| token.has_text() && !token.collapsible_space());
    let Some(first) = words.next() else {
        return 0.0;
    };
    let last = words.next_back().unwrap_or(first);
    first.overhang.start + last.overhang.end
}

/// The tokens of a line.
pub(super) fn on_line<'a>(
    entries: &'a [InlineLineEntry],
    tokens: &'a [InlineToken],
) -> impl DoubleEndedIterator<Item = &'a InlineToken> {
    entries
        .iter()
        .filter_map(|entry| entry.token.map(|index| &tokens[index]))
}

/// Moves the text of a block right by the ink that starts before its lines.
pub(super) fn shift(lines: &mut [InlineLine], tokens: &[InlineToken]) {
    if !tokens.iter().any(|token| token.overhang.shifts) {
        return;
    }
    let before = lines
        .iter()
        .filter_map(|line| {
            on_line(&line.entries, tokens)
                .find(|token| token.has_text() && !token.collapsible_space())
        })
        .map(|token| token.overhang.start)
        .fold(0.0, f64::max);
    for line in lines {
        line.x += before;
    }
}
