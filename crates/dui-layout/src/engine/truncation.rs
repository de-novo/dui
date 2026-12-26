//! Truncation at the start or in the middle of a line (Android `ellipsize`, SwiftUI
//! `truncationMode`): the ellipsis replaces the beginning, or the middle, of a line that
//! overflows its box. The last line of a line clamp stands for all the text after it, and so it
//! does with an ellipsis at the end in the text systems of Apple: a label of two lines ends in
//! a part of the word that begins the third one (measured with `UILabel`, `NSTextField` and
//! `Text`).

use super::{
    bidi, glyph_space,
    inline::{
        items::{InlineSegment, InlineToken, Marker},
        line_box::{InlineLine, InlineStrut},
    },
    style_values::keyword,
};
use crate::{
    measure::{TextMeasure, TextMeasurer, TextStyle},
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use unicode_segmentation::UnicodeSegmentation;

/// Where truncated text shows its ellipsis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Position {
    #[default]
    End,
    /// At the end of a last line that holds as much of the text after it as fits, also a part
    /// of a word. Without an ellipsis the line runs on past the edge.
    EndFilled,
    Start {
        flush: bool,
    },
    /// Neither retained run borrows the unused part of the other half.
    MiddleBalanced,
    Middle {
        flush: bool,
    },
}

impl Position {
    pub(super) fn of(style: &ComputedStyle) -> Self {
        match keyword(&style.values, sm::StyleProperty::TruncationPosition) {
            Some("end-filled") => Self::EndFilled,
            Some("start") => Self::Start { flush: false },
            Some("start-flush") => Self::Start { flush: true },
            Some("middle-balanced") => Self::MiddleBalanced,
            Some("middle") => Self::Middle { flush: false },
            Some("middle-flush") => Self::Middle { flush: true },
            Some(_) | None => Self::End,
        }
    }
}

/// The ellipsis and the style and line box of the block that shows it.
pub(super) struct Ellipsis<'a> {
    pub measure: TextMeasure,
    pub style: &'a TextStyle,
    pub strut: InlineStrut,
}

impl Ellipsis<'_> {
    fn token(&self, paragraph: u8) -> InlineToken {
        InlineToken {
            joined: false,
            joined_in_parts: false,
            tail: false,
            atomic: None,
            contribution: None,
            tab: None,
            segments: vec![InlineSegment {
                item: None,
                node_id: None,
                list_marker: false,
                text: "\u{2026}".to_owned(),
                width: self.measure.width,
                height: self.measure.height,
                ascent: self.measure.ascent,
                layout_ascent: self.strut.ascent,
                layout_descent: self.strut.descent,
                style: self.style.clone().into(),
                break_widths: Vec::new(),
                bidi: bidi::Levels {
                    own: paragraph,
                    paragraph,
                    ..Default::default()
                },
                place: Default::default(),
                glyph: Default::default(),
            }],
            width: self.measure.width,
            line_height: self.strut.line_height(),
            space: false,
            marker: Default::default(),
            preserved_space: false,
            pretty: false,
            balance: None,
            fit: None,
            exclusion: None,
            overhang: Default::default(),
            unsupported_word_break: false,
            unknown_mark: false,
            unhyphenated: false,
            keeps: 0.0,
            hard_break: false,
            replaced: None,
            hyphen: None,
        }
    }
}

/// The tokens with an ellipsis in every one of `parts` that does not fit its line. `None`
/// when all of them fit, and for an ellipsis at the end, which does not move the text.
pub(super) fn truncate(
    position: Position,
    tokens: &[InlineToken],
    parts: &[Part],
    ellipsis: &Ellipsis<'_>,
    measurer: &mut dyn TextMeasurer,
) -> Option<Vec<InlineToken>> {
    if position == Position::End {
        return None;
    }
    let mut out = Vec::new();
    let mut done = 0;
    for part in parts {
        let cut = &tokens[part.tokens.clone()];
        // The end of the line leaves this much out.
        let trailing = cut.last().map_or(0.0, glyph_space::trailing);
        let natural = cut.iter().map(|token| token.width).sum::<f64>() - trailing;
        let breaks = cut.iter().any(|token| token.hard_break);
        if natural <= part.available + INLINE_TRUNCATION_EPSILON && !breaks {
            continue;
        }
        let room = (part.available - ellipsis.measure.width + trailing).max(0.0);
        // Android `TextUtils.ellipsize` (frameworks/base core/java/android/text/TextUtils.java,
        // android.googlesource.com): the tail that fits comes first, in half the room for the
        // middle, and the head takes what the tail leaves.
        let tail_room = match position {
            Position::Middle { .. } | Position::MiddleBalanced => room / 2.0,
            Position::Start { .. } => room,
            Position::EndFilled | Position::End => 0.0,
        };
        let (mut tail, used) = kept(cut.iter().rev(), tail_room, true, measurer);
        let head_room = match position {
            Position::MiddleBalanced => tail_room,
            Position::Middle { .. } => room - used,
            Position::EndFilled | Position::End => room,
            Position::Start { .. } => 0.0,
        };
        let (mut head, _) = kept(cut.iter(), head_room, false, measurer);
        // The labels of Apple show no space before the ellipsis.
        if position == Position::EndFilled {
            while head.last().is_some_and(|token| token.space) {
                head.pop();
            }
        }
        tail.reverse();
        let paragraph = cut
            .iter()
            .flat_map(|token| &token.segments)
            .next()
            .map_or(0, |segment| segment.bidi.paragraph);
        out.extend_from_slice(&tokens[done..part.tokens.start]);
        out.extend(head);
        let mut token = ellipsis.token(paragraph);
        token.marker = match position {
            Position::MiddleBalanced => Marker::Balanced,
            Position::Start { flush: true } | Position::Middle { flush: true }
                if !tail.is_empty() =>
            {
                Marker::FlushSuffix
            }
            Position::End
            | Position::EndFilled
            | Position::Start { .. }
            | Position::Middle { .. } => Marker::Normal,
        };
        out.push(token);
        out.extend(tail);
        done = part.tokens.end;
    }
    if done == 0 {
        return None;
    }
    out.extend_from_slice(&tokens[done..]);
    Some(out)
}

/// Let the last of the first `limit` lines hold the rest of its paragraph. Returns whether that
/// changed the line.
pub(super) fn run_on(tokens: &mut [InlineToken], lines: &[InlineLine], limit: usize) -> bool {
    let Some(line) = limit.checked_sub(1).and_then(|last| lines.get(last)) else {
        return false;
    };
    let shown = || line.entries.iter().filter_map(|entry| entry.token);
    let (Some(first), Some(last)) = (shown().min(), shown().max()) else {
        return false;
    };
    let rest = tokens[first..].iter();
    let end = first + rest.take_while(|token| !token.hard_break).count();
    if end <= last + 1 {
        return false;
    }
    for token in &mut tokens[first + 1..end] {
        token.joined = true;
        token.joined_in_parts = true;
    }
    true
}

/// The tokens a line shows, or would show if it did not end, and the width it has for them.
#[derive(Clone, Debug)]
pub(super) struct Part {
    pub tokens: std::ops::Range<usize>,
    pub available: f64,
}

/// What each line that can be truncated has to show: all the text of the last line of a
/// line clamp, and the own text of the other lines when `overflow` says that a line that is
/// too long is truncated.
pub(super) fn parts(
    tokens: &[InlineToken],
    lines: &[InlineLine],
    width: f64,
    clamp: Option<usize>,
    overflow: bool,
) -> Vec<Part> {
    let mut parts = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let of_line = || line.entries.iter().filter_map(|entry| entry.token);
        let clamped = clamp == Some(index);
        if !clamped && !(overflow && clamp.is_none_or(|last| index < last)) {
            continue;
        }
        let Some(first) = of_line().min() else {
            continue;
        };
        let end = if clamped {
            tokens.len()
        } else {
            of_line().max().map_or(first, |last| last + 1)
        };
        // Spaces at the end of a line are not shown, or hang after it (CSS Text 3 §4.1.3).
        let unseen = |token: &InlineToken| {
            token.collapsible_space() || token.pre_wrap_space() || token.stays() || token.hard_break
        };
        let end = tokens[..end]
            .iter()
            .rposition(|token| !unseen(token))
            .map_or(first, |last| last + 1);
        parts.push(Part {
            tokens: first..end.max(first),
            available: if line.available_width.is_finite() {
                line.available_width
            } else {
                width
            },
        });
    }
    parts
}

/// The longest run of tokens from one end that fits `room`, in the order they are given,
/// and its width.
fn kept<'a>(
    tokens: impl Iterator<Item = &'a InlineToken>,
    room: f64,
    from_end: bool,
    measurer: &mut dyn TextMeasurer,
) -> (Vec<InlineToken>, f64) {
    let mut out = Vec::new();
    let mut used = 0.0;
    for token in tokens {
        if token.hard_break {
            break;
        }
        if used + token.width <= room + INLINE_TRUNCATION_EPSILON {
            used += token.width;
            out.push(token.clone());
            continue;
        }
        if token.atomic.is_none() && token.tab.is_none() && token.replaced.is_none() {
            let part = part_of(token, room - used, from_end, measurer);
            if part.width > 0.0 {
                used += part.width;
                out.push(part);
            }
        }
        break;
    }
    (out, used)
}

/// The start or the end of a word that fits `room`.
fn part_of(
    token: &InlineToken,
    room: f64,
    from_end: bool,
    measurer: &mut dyn TextMeasurer,
) -> InlineToken {
    let mut left = room;
    let mut segments = Vec::new();
    let mut order: Vec<_> = token.segments.iter().collect();
    if from_end {
        order.reverse();
    }
    for segment in order {
        if segment.width <= left + INLINE_TRUNCATION_EPSILON {
            left -= segment.width;
            segments.push(segment.clone());
            continue;
        }
        let style = segment.style.preserved();
        let mut bounds = grapheme_boundaries(&segment.text);
        if from_end {
            bounds.reverse();
        }
        let mut best = None;
        for at in bounds.into_iter().skip(1) {
            let (text, after) = if from_end {
                (&segment.text[at..], segment.glyph.after)
            } else {
                (&segment.text[..at], 0.0)
            };
            let width = measurer.measure(text, style, None).width + after;
            if width > left + INLINE_TRUNCATION_EPSILON {
                break;
            }
            best = Some((text.to_owned(), width));
        }
        if let Some((text, width)) = best {
            segments.push(InlineSegment {
                text,
                width,
                break_widths: Vec::new(),
                ..segment.clone()
            });
        }
        break;
    }
    if from_end {
        segments.reverse();
    }
    InlineToken {
        width: segments.iter().map(|segment| segment.width).sum(),
        segments,
        hyphen: None,
        ..token.clone()
    }
}

pub(super) const INLINE_TRUNCATION_EPSILON: f64 = 0.01;

pub(super) fn grapheme_boundaries(text: &str) -> Vec<usize> {
    let mut boundaries: Vec<usize> = text
        .grapheme_indices(true)
        .map(|(index, _)| index)
        .collect();
    boundaries.push(text.len());
    boundaries
}
