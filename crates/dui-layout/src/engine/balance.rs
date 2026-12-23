//! `text-wrap-style: balance` (CSS Text 4 §7.2): the UA picks soft breaks so that
//! line lengths stay even while the line count matches the unbalanced greedy result.
//! The spec leaves the algorithm open; this pass binary-searches the narrowest line
//! width whose greedy wrap still produces the same number of lines, which is the
//! technique the spec sketch describes. Only fully measured, direct ASCII text
//! participates; anything else keeps the greedy result rather than inventing breaks.
use super::{
    glyph_space,
    inline::{
        items::{InlineItem, InlineLineEntry, InlineToken},
        line_box::{InlineLine, InlineStrut},
    },
    leaf_context::TextIndent,
    style_values::keyword,
};
use crate::style::ComputedStyle;
use dui_core::source_model as sm;

pub(super) fn eligible(
    style: &ComputedStyle,
    items: &[InlineItem],
    tokens: &[InlineToken],
) -> bool {
    keyword(&style.values, sm::StyleProperty::LineBreakStrategy) == Some("balance")
        && keyword(&style.values, sm::StyleProperty::WhiteSpace).unwrap_or("normal") == "normal"
        && items.is_empty()
        && !style
            .values
            .get(&sm::StyleProperty::TextIndent)
            .is_some_and(|v| TextIndent::nonzero_value(v, 0))
        && tokens.iter().all(|token| {
            token.tab.is_none()
                && !token.preserved_space
                && !token.unsupported_word_break
                && token.replaced.is_none()
                && token.width.is_finite()
                && token.width >= 0.0
                && token.segments.iter().all(|segment| segment.text.is_ascii())
        })
}

/// Collect the word token indices of one hard-break segment in order. Spaces are not
/// words; a duplicated or out-of-order index means the segment is not simple text.
fn word_indices(lines: &[InlineLine], tokens: &[InlineToken]) -> Option<Vec<usize>> {
    let mut words = Vec::new();
    for line in lines {
        for entry in &line.entries {
            let Some(index) = entry.token else { continue };
            if tokens[index].space || tokens[index].hard_break {
                continue;
            }
            if words.last().is_some_and(|last| *last >= index) {
                return None;
            }
            words.push(index);
        }
    }
    (words.len() >= 2).then_some(words)
}

/// Widths of each word and of the collapsed separator run before each following word.
fn widths_and_spaces(words: &[usize], tokens: &[InlineToken]) -> Option<(Vec<f64>, Vec<f64>)> {
    let mut widths = Vec::with_capacity(words.len());
    let mut spaces = Vec::with_capacity(words.len() - 1);
    for (index, &token_index) in words.iter().enumerate() {
        widths.push(tokens[token_index].width);
        if index + 1 == words.len() {
            break;
        }
        let next = words[index + 1];
        let between = &tokens[token_index + 1..next];
        if between.is_empty() || !between.iter().all(|token| token.space) {
            return None;
        }
        spaces.push(between.iter().map(|token| token.width).sum());
    }
    Some((widths, spaces))
}

/// Greedy first-fit partition of `widths` into lines of at most `limit`, dropping the
/// separator at each break. A word wider than `limit` stays alone on its line.
fn greedy_partition(
    widths: &[f64],
    spaces: &[f64],
    ends: &[f64],
    limit: f64,
) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut used = widths[0];
    for index in 1..widths.len() {
        let added = spaces[index - 1] + widths[index];
        if used + added - ends[index] > limit + 0.01 {
            out.push((start, index));
            start = index;
            used = widths[index];
        } else {
            used += added;
        }
    }
    out.push((start, widths.len()));
    out
}

pub(super) fn finish(
    lines: &mut [InlineLine],
    tokens: &[InlineToken],
    floor: f64,
    strut: Option<InlineStrut>,
) {
    let line_count = lines.len();
    // CSS Text 4 §5.4 lets the UA treat `balance` as `auto` when more than ten
    // lines would be balanced; the greedy result is the correct geometry there.
    if !(2..=10).contains(&line_count) {
        return;
    }
    let Some(words) = word_indices(lines, tokens) else {
        return;
    };
    if words.len() < line_count {
        return;
    }
    let Some((widths, spaces)) = widths_and_spaces(&words, tokens) else {
        return;
    };
    // What each word leaves out when a line ends with it.
    let ends: Vec<f64> = words
        .iter()
        .map(|word| glyph_space::trailing(&tokens[*word]))
        .collect();
    let capacity = lines
        .iter()
        .map(|line| line.available_width)
        .fold(f64::INFINITY, f64::min);
    if !capacity.is_finite() || capacity <= 0.0 {
        return;
    }
    if greedy_partition(&widths, &spaces, &ends, capacity).len() != line_count {
        // The greedy builder already produced these lines at this width; a mismatch
        // means the token stream is not the simple alternating shape this pass needs.
        return;
    }
    // Narrowest width that still wraps greedily into the same line count. The count is
    // monotonically non-increasing in width, so binary search converges on the point
    // where one more line would appear; at that width every line count stays even.
    let mut low = 0.0f64;
    let mut high = capacity;
    for _ in 0..48 {
        let mid = (low + high) / 2.0;
        if greedy_partition(&widths, &spaces, &ends, mid).len() <= line_count {
            high = mid;
        } else {
            low = mid;
        }
    }
    let partition = greedy_partition(&widths, &spaces, &ends, high);
    if partition.len() != line_count {
        return;
    }

    let mut y = lines.first().map(|line| line.y).unwrap_or(0.0);
    for (row, (start, end)) in partition.iter().copied().enumerate() {
        let mut entries = Vec::new();
        let mut width = 0.0;
        for word in start..end {
            if word != start {
                // Reattach the collapsed separator before this word. It is the first
                // space token after the previous word, which `widths_and_spaces`
                // already validated.
                let token_index = words[word - 1] + 1;
                let space = spaces[word - 1];
                entries.push(InlineLineEntry::new(Some(token_index), space));
                width += space;
            }
            entries.push(InlineLineEntry::new(Some(words[word]), widths[word]));
            width += widths[word];
        }
        let line = &mut lines[row];
        glyph_space::end_line(&mut entries, &mut width, tokens, line.available_width);
        line.entries = entries;
        line.width = width;
        line.measure(tokens, floor, strut);
        line.y = y;
        y += line.line_height;
    }
}
