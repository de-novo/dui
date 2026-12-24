//! The places of the texts of a line: Chrome lays out in units of 1/64 px and rounds the width
//! of each text on a line up to them, so what comes after a text starts on a whole unit.

use super::{items::InlineToken, line_box::InlineLine};
use crate::engine::solver::layout_units;
use std::borrow::Cow;

/// Less than any glyph shows: the noise of the sums of advances.
const LEAST: f64 = 1e-9;

/// A text of a line that something may follow: its width and its last piece, as the indices of
/// the entry, the token and the segment.
#[derive(Clone, Copy, Default)]
struct LineText {
    width: f64,
    last: Option<(usize, usize, usize)>,
}

impl LineText {
    /// Widens the last piece to the units that hold the text, for what comes after it.
    fn end(self, tokens: &mut Cow<'_, [InlineToken]>, line: &mut InlineLine) {
        let more = layout_units(self.width) - self.width;
        if let Some((entry, token, piece)) = self.last
            && more > LEAST
        {
            tokens.to_mut()[token].segments[piece].width += more;
            line.entries[entry].width += more;
        }
    }
}

/// Widens the last piece of each text of a line to the units that hold the text there. The
/// last text of a line has nothing after it and stays as it is. An atomic box has a width of
/// its own, whatever the text in it takes.
pub(super) fn widen_texts(tokens: &mut Cow<'_, [InlineToken]>, lines: &mut [InlineLine]) {
    for line in lines {
        let mut text = LineText::default();
        for entry in 0..line.entries.len() {
            let Some(at) = line.entries[entry].token else {
                continue;
            };
            if tokens[at].tab.is_some() {
                text = LineText::default();
                continue;
            }
            if tokens[at].atomic.is_some() {
                text.end(tokens, line);
                text = LineText::default();
                continue;
            }
            for segment in 0..tokens[at].segments.len() {
                let node = &tokens[at].segments[segment].node_id;
                if let Some((_, token, piece)) = text.last
                    && tokens[token].segments[piece].node_id != *node
                {
                    text.end(tokens, line);
                    text = LineText::default();
                }
                let here = &tokens[at].segments[segment];
                if !here.text.is_empty() {
                    text.width += tokens[at].segment_width(here, &line.entries[entry]);
                    text.last = Some((entry, at, segment));
                }
            }
        }
    }
}
