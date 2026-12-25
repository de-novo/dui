//! `text-wrap-style: balance`. CSS Text 4 §5.4 asks for lines whose remaining space is even, in
//! as many lines as without it, and leaves the way open. This is Chrome's way, taken from its
//! documented behaviour (paragraph_line_breaker.cc and score_line_breaker.cc of Chromium, BSD)
//! and checked with Chrome 161 on paragraphs with inline code, links, larger words, an indent
//! and hyphens at every seventh width from 120 to 640 px:
//!
//! - Only the lines up to the first forced break take part, and only up to six of them.
//! - The line ends are the ones with the least sum of the squared remaining spaces. A last line
//!   with a single word costs much more.
//! - Where that needs another number of lines, or there are less than four words, the lines are
//!   broken at the narrowest width that keeps their number. Forced breaks rule this out.
//! - Lines with a word that is wider than the block stay as they are.
use super::{
    glyph_space,
    inline::{
        items::InlineToken,
        line_box::InlineLine,
        tokens::{advance_from, unit_end},
    },
    style_values::keyword,
};
use crate::style::ComputedStyle;
use dui_core::source_model as sm;
use std::collections::BTreeSet;

const MOST_LINES: usize = 6;
const SINGLE_LAST_WORD: f64 = 10_000.0;
const OVERFULL: f64 = 1e12;
/// How far a line may be too narrow and still hold its words.
const SLACK: f64 = 0.01;

/// Where lines end instead of at the width of the block.
#[derive(Clone, Debug)]
pub(super) enum LineEnds {
    /// Before the words that start with one of these tokens.
    Before(BTreeSet<usize>),
    /// At this width.
    Width(f64),
}

pub(super) fn eligible(style: &ComputedStyle, tokens: &[InlineToken]) -> bool {
    keyword(&style.values, sm::StyleProperty::LineBreakStrategy) == Some("balance")
        && keyword(&style.values, sm::StyleProperty::WhiteSpace).unwrap_or("normal") == "normal"
        && tokens.iter().all(|token| {
            token.tab.is_none()
                && !token.preserved_space
                && !token.unsupported_word_break
                && token.hyphen.is_none()
                && token.width.is_finite()
                && token.width >= 0.0
        })
}

/// What another line costs beside its remaining space, for each pixel of the block's width.
pub(super) fn line_cost(style: &ComputedStyle, font_size: f64) -> f64 {
    if keyword(&style.values, sm::StyleProperty::TextAlign) == Some("justify") {
        0.0
    } else {
        font_size * 4.0
    }
}

/// A place where a line may end, on a line without an end.
struct LineEnd {
    /// The end of the text before it.
    text: f64,
    /// The start of the text after it.
    next: f64,
    /// The token that starts the text after it.
    token: usize,
}

/// The start of the text and every line end in it up to a forced break.
fn line_ends(tokens: &[InlineToken]) -> Vec<LineEnd> {
    let mut ends: Vec<LineEnd> = Vec::new();
    let (mut at, mut index) = (0.0, 0);
    while let Some(token) = tokens.get(index).filter(|token| !token.hard_break) {
        if token.stays() || token.collapsible_space() {
            // Spaces at the start of the text are left out.
            if token.stays() || !ends.is_empty() {
                at += token.width;
            }
            index += 1;
            continue;
        }
        match ends.last_mut() {
            Some(end) => (end.next, end.token) = (at, index),
            None => ends.push(LineEnd {
                text: 0.0,
                next: 0.0,
                token: index,
            }),
        }
        let end = unit_end(tokens, index, true);
        at += advance_from(&tokens[index..end], 0.0);
        ends.push(LineEnd {
            text: at - glyph_space::trailing(&tokens[end - 1]),
            next: at,
            token: end,
        });
        index = end;
    }
    ends
}

/// The best way to come to a line end: what it costs, the line end before it and the number of
/// lines.
#[derive(Clone, Copy)]
struct Way {
    cost: f64,
    from: usize,
    lines: usize,
}

/// The tokens that start the lines after the first when the remaining spaces are the most even.
fn even_spaces(ends: &[LineEnd], limits: [f64; 2], line_cost: f64) -> Option<Vec<usize>> {
    let last = ends.len().checked_sub(1).filter(|last| *last >= 4)?;
    let mut ways = vec![Way {
        cost: 0.0,
        from: 0,
        lines: 0,
    }];
    for (index, end) in ends.iter().enumerate().skip(1) {
        let mut best = Way {
            cost: f64::INFINITY,
            from: 0,
            lines: 0,
        };
        for (from, way) in ways.iter().enumerate() {
            let limit = if way.lines == 0 { limits[0] } else { limits[1] };
            let left = limit - (end.text - ends[from].next);
            let space = if left < -SLACK { OVERFULL } else { left * left };
            if way.cost + space <= best.cost {
                best = Way {
                    cost: way.cost + space,
                    from,
                    lines: way.lines + 1,
                };
            }
        }
        best.cost += line_cost;
        if index + 1 == last {
            best.cost += SINGLE_LAST_WORD;
        }
        ways.push(best);
    }
    let mut starts = Vec::new();
    let mut from = ways[last].from;
    while from > 0 {
        starts.push(ends[from].token);
        from = ways[from].from;
    }
    Some(starts)
}

/// The number of lines up to the first forced break.
fn first_lines(lines: &[InlineLine]) -> usize {
    lines
        .iter()
        .position(|line| line.last)
        .map_or(lines.len(), |last| last + 1)
}

/// The narrowest width, to a pixel, that `lines` can be broken at without more of them.
fn narrowest(
    lines: &[InlineLine],
    widest: f64,
    word: f64,
    again: &impl Fn(LineEnds) -> Vec<InlineLine>,
) -> f64 {
    let average = lines.iter().map(|line| line.width).sum::<f64>() / lines.len() as f64;
    let (mut low, mut high) = (average * 0.8, widest);
    while low + 1.0 < high {
        let middle = f64::midpoint(low, high);
        if word <= middle + SLACK && again(LineEnds::Width(middle)).len() <= lines.len() {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

/// The lines with even remaining spaces. `again` breaks the same text at other line ends.
/// `None` when `lines` stay as they are.
pub(super) fn finish(
    lines: &[InlineLine],
    tokens: &[InlineToken],
    again: impl Fn(LineEnds) -> Vec<InlineLine>,
) -> Option<Vec<InlineLine>> {
    let line_cost = tokens.first()?.balance?;
    let count = first_lines(lines);
    if !(2..=MOST_LINES).contains(&count) {
        return None;
    }
    let (first, second) = (&lines[0], &lines[1]);
    let limits = [first.available_width, second.available_width];
    let ends = line_ends(tokens);
    let word = ends
        .windows(2)
        .map(|pair| pair[1].text - pair[0].next)
        .fold(0.0, f64::max);
    if word > limits[0].min(limits[1]) + SLACK {
        return None;
    }
    let starts = even_spaces(&ends, limits, line_cost * second.available_width);
    if let Some(starts) = starts.filter(|starts| starts.len() + 1 == count) {
        let even = again(LineEnds::Before(starts.into_iter().collect()));
        return (first_lines(&even) == count).then_some(even);
    }
    if tokens.iter().any(|token| token.hard_break) {
        return None;
    }
    let width = narrowest(lines, second.available_width, word, &again);
    Some(again(LineEnds::Width(width))).filter(|even| even.len() == count)
}
