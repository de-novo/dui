//! The places of the texts of a line: Chrome lays out in units of 1/64 px and rounds the width
//! of each text on a line up to them, so what comes after a text starts on a whole unit.

use super::{
    items::{InlineToken, Marker},
    line_box::InlineLine,
};
use crate::engine::solver::layout_units;
use std::borrow::Cow;

/// Less than any glyph shows: the noise of the sums of advances.
const LEAST: f64 = 1e-9;

/// How much wider the last piece of a text gets.
struct More {
    entry: usize,
    token: usize,
    segment: usize,
    width: f64,
}

/// A text of a line that something may follow: its width and its last piece, as the indices of
/// the entry, the token and the segment.
#[derive(Default)]
struct LineText {
    width: f64,
    last: Option<(usize, usize, usize)>,
}

impl LineText {
    /// Ends the text, and says what widens its last piece to the units that hold the text.
    fn end(&mut self) -> Option<More> {
        let Self { width, last } = std::mem::take(self);
        let (entry, token, segment) = last?;
        let more = layout_units(width) - width;
        (more > LEAST).then_some(More {
            entry,
            token,
            segment,
            width: more,
        })
    }
}

/// What widens the texts of a line to the units that hold them there. The last text of a line
/// has nothing after it and stays as it is. An atomic box has a width of its own, whatever the
/// text in it takes.
fn more_of(tokens: &[InlineToken], line: &InlineLine) -> Vec<More> {
    let mut all = Vec::new();
    let mut text = LineText::default();
    for (entry, on_line) in line.entries.iter().enumerate() {
        let Some(token) = on_line.token else {
            continue;
        };
        // A balanced ellipsis splits a line into two independently measured pieces.
        // Its missing source node must not round up the head and the marker as
        // separate inline boxes. Keep rounding at real boundaries within each piece.
        if tokens[token].marker == Marker::Balanced || tokens[token].tab.is_some() {
            text = LineText::default();
            continue;
        }
        if tokens[token].atomic.is_some() {
            all.extend(text.end());
            continue;
        }
        for (segment, here) in tokens[token].segments.iter().enumerate() {
            if let Some((_, token, piece)) = text.last
                && tokens[token].segments[piece].node_id != here.node_id
            {
                all.extend(text.end());
            }
            if !here.text.is_empty() {
                text.width += tokens[token].segment_width(here, on_line);
                text.last = Some((entry, token, segment));
            }
        }
    }
    all
}

/// The width of a line with its texts widened.
pub(super) fn width_of(tokens: &[InlineToken], line: &InlineLine) -> f64 {
    line.width
        + more_of(tokens, line)
            .iter()
            .map(|more| more.width)
            .sum::<f64>()
}

/// Widens the last piece of each text of a line to the units that hold the text there.
pub(super) fn widen_texts(tokens: &mut Cow<'_, [InlineToken]>, lines: &mut [InlineLine]) {
    for line in lines {
        for more in more_of(tokens, line) {
            tokens.to_mut()[more.token].segments[more.segment].width += more.width;
            line.entries[more.entry].width += more.width;
            line.width += more.width;
        }
    }
}
