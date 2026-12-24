//! The places of the texts of a line: Chrome lays out in units of 1/64 px and rounds the width
//! of each text on a line up to them, so what comes after a text starts on a whole unit.

use super::{items::InlineToken, line_box::InlineLine};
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

/// What widens the texts of a line to the units that hold them there. The last text of a line
/// has nothing after it and stays as it is.
fn more_of(tokens: &[InlineToken], line: &InlineLine) -> Vec<More> {
    let mut all = Vec::new();
    let mut width = 0.0;
    let mut last: Option<(usize, usize, usize)> = None;
    for (entry, on_line) in line.entries.iter().enumerate() {
        let Some(token) = on_line.token else {
            continue;
        };
        if tokens[token].tab.is_some() {
            (width, last) = (0.0, None);
            continue;
        }
        for (segment, here) in tokens[token].segments.iter().enumerate() {
            if let Some((entry, token, segment)) = last
                && tokens[token].segments[segment].node_id != here.node_id
            {
                let more = layout_units(width) - width;
                if more > LEAST {
                    all.push(More {
                        entry,
                        token,
                        segment,
                        width: more,
                    });
                }
                (width, last) = (0.0, None);
            }
            if !here.text.is_empty() {
                width += tokens[token].segment_width(here, on_line);
                last = Some((entry, token, segment));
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
