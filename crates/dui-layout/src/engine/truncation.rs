//! Truncation at the start or in the middle of a line (Android `ellipsize`, SwiftUI
//! `truncationMode`): the ellipsis replaces the beginning, or the middle, of a line of text
//! that overflows its box, and the text that stays keeps its own advances.

use super::*;

/// Where truncated text shows its ellipsis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Position {
    #[default]
    End,
    Start,
    Middle,
}

impl Position {
    pub(super) fn of(style: &ComputedStyle) -> Self {
        match keyword(&style.values, sm::StyleProperty::TruncationPosition) {
            Some("start") => Self::Start,
            Some("middle") => Self::Middle,
            Some(_) | None => Self::End,
        }
    }
}

pub(super) const MIXED_CONTENT: &str = "truncationPosition: start and middle truncation of a line with more than one text run is not laid out yet";

/// The visible fragments of a left-to-right line of one text fragment truncated at
/// `position`, with the ellipsis fragment among them, or `None` when the line fits.
pub(super) fn truncate_single_run(
    position: Position,
    fragment: &TextLineFragment,
    line: &InlineLine,
    available: f64,
    ellipsis: TextMeasure,
    ellipsis_style: &TextStyle,
    measurer: &mut dyn TextMeasurer,
) -> Option<Vec<TextLineFragment>> {
    let left = line.x;
    if fragment.x + fragment.width <= left + available + INLINE_TRUNCATION_EPSILON {
        return None;
    }
    let room = (available - ellipsis.width).max(0.0);
    let bounds = grapheme_boundaries(&fragment.text);
    let width = |text: &str, measurer: &mut dyn TextMeasurer| {
        measurer.measure(text, &fragment.style, None).width
    };
    // Android `TextUtils.ellipsize` (frameworks/base core/java/android/text/TextUtils.java,
    // android.googlesource.com): the tail that fits comes first, in half the room for the
    // middle, and the head takes what the tail leaves.
    let tail_room = match position {
        Position::Middle => room / 2.0,
        Position::Start | Position::End => room,
    };
    let (tail, tail_width) = longest_tail(&fragment.text, &bounds, tail_room, measurer, &width);
    let head_room = match position {
        Position::Middle => room - tail_width,
        Position::Start | Position::End => 0.0,
    };
    let mut head = 0usize;
    let mut head_width = 0.0;
    for end in bounds.iter().copied().skip(1) {
        if end > tail || head_room <= 0.0 {
            break;
        }
        let measured = width(&fragment.text[..end], measurer);
        if measured > head_room + INLINE_TRUNCATION_EPSILON {
            break;
        }
        (head, head_width) = (end, measured);
    }
    let mut out = Vec::new();
    let mut x = left;
    if head > 0 {
        let mut part = fragment.clone();
        part.text = fragment.text[..head].to_owned();
        part.x = x;
        part.width = head_width;
        x += head_width;
        out.push(part);
    }
    out.push(TextLineFragment {
        line: fragment.line,
        text: "…".to_owned(),
        node_id: None,
        x,
        y: line.y,
        width: ellipsis.width,
        height: line.line_height,
        baseline: line.y + line.baseline,
        style: ellipsis_style.clone(),
        list_marker: false,
        right_to_left: false,
        marker_symbol: None,
        turn: None,
        squeeze: None,
    });
    x += ellipsis.width;
    if tail < fragment.text.len() {
        let mut part = fragment.clone();
        part.text = fragment.text[tail..].to_owned();
        part.x = x;
        part.width = tail_width;
        out.push(part);
    }
    Some(out)
}

/// The start and width of the longest tail of `text` within `room`.
fn longest_tail(
    text: &str,
    bounds: &[usize],
    room: f64,
    measurer: &mut dyn TextMeasurer,
    width: &dyn Fn(&str, &mut dyn TextMeasurer) -> f64,
) -> (usize, f64) {
    let mut tail = text.len();
    let mut tail_width = 0.0;
    for start in bounds.iter().copied().rev().skip(1) {
        let measured = width(&text[start..], measurer);
        if measured > room + INLINE_TRUNCATION_EPSILON {
            break;
        }
        (tail, tail_width) = (start, measured);
    }
    (tail, tail_width)
}
