//! The places of the texts of a line: Chrome lays out in units of 1/64 px and rounds the width
//! of each text on a line up to them, so what comes after a text starts on a whole unit.

use super::{items::InlineToken, line_box::InlineLine};
use crate::engine::solver::layout_units;
use std::borrow::Cow;

/// Less than any glyph shows: the noise of the sums of advances.
const LEAST: f64 = 1e-9;

/// Widens the last piece of each text of a line to the units that hold the text there. The
/// last text of a line has nothing after it and stays as it is.
pub(super) fn widen_texts(tokens: &mut Cow<'_, [InlineToken]>, lines: &mut [InlineLine]) {
    for line in lines {
        let mut width = 0.0;
        let mut last: Option<(usize, usize, usize)> = None;
        for entry_index in 0..line.entries.len() {
            let Some(at) = line.entries[entry_index].token else {
                continue;
            };
            if tokens[at].tab.is_some() {
                (width, last) = (0.0, None);
                continue;
            }
            for segment in 0..tokens[at].segments.len() {
                let here = &tokens[at].segments[segment];
                if let Some((entry, token, piece)) = last
                    && tokens[token].segments[piece].node_id != here.node_id
                {
                    let more = layout_units(width) - width;
                    if more > LEAST {
                        tokens.to_mut()[token].segments[piece].width += more;
                        line.entries[entry].width += more;
                    }
                    (width, last) = (0.0, None);
                }
                let here = &tokens[at].segments[segment];
                if !here.text.is_empty() {
                    width += tokens[at].segment_width(here, &line.entries[entry_index]);
                    last = Some((entry_index, at, segment));
                }
            }
        }
    }
}
