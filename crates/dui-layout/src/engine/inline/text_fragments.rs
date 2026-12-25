//! The text runs a painter draws on each line.

#[cfg(test)]
use super::line_align::LineAlign;
use super::{
    block_layout::InlineBlockLayout,
    items::{InlineItem, InlineSegment, InlineToken},
    line_box::InlineLine,
};
#[cfg(test)]
use crate::engine::leaf_context::FloatRect;
use crate::engine::{
    atomic_baseline, bidi, glyph_space, inline_align, model_text::collect_source_text_ids,
    output::TextLineFragment, static_position,
};
use std::collections::BTreeSet;

#[cfg(test)]
pub(super) fn inline_text_fragments(
    tokens: &[InlineToken],
    width: f64,
    container_line_height: f64,
    align: Option<&str>,
    no_wrap: bool,
    floats: &[FloatRect],
) -> Vec<TextLineFragment> {
    inline_text_fragments_with_indent(
        tokens,
        InlineBlockLayout {
            width,
            container_line_height,
            align: LineAlign::same(align),
            no_wrap,
            floats,
            first_line_indent: 0.0,
            strut: None,
        },
    )
    .into_iter()
    .filter(|fragment| !atomic_baseline::is_line_mark(fragment))
    .collect()
}

/// A fragment, and what decides whether the next one joins it.
struct Run {
    fragment: TextLineFragment,
    /// Text after a widened separator keeps its own position.
    ends_apart: bool,
    bidi: bidi::Levels,
}

pub(in crate::engine) fn inline_text_fragments_with_indent(
    tokens: &[InlineToken],
    layout: InlineBlockLayout<'_>,
) -> Vec<TextLineFragment> {
    let tokens = layout.prepare(tokens);
    let (tokens, lines) = layout.aligned_lines(&tokens);
    let mut runs = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        collect_line_runs(&mut runs, index, line, &tokens);
    }
    let mut fragments = join_runs(runs);
    for (index, line) in lines.iter().enumerate().filter(|(_, line)| !line.phantom) {
        let style = line
            .entries
            .iter()
            .filter_map(|entry| entry.token.or(entry.end))
            .find_map(|token| tokens[token].segments.first())
            .map_or_else(Default::default, |segment| (*segment.style).clone());
        fragments.push(atomic_baseline::line_mark(
            index,
            line.y + line.baseline,
            line.y,
            line.line_height,
            &style,
        ));
    }
    fragments
}

fn collect_line_runs(
    runs: &mut Vec<Run>,
    line_index: usize,
    line: &InlineLine,
    tokens: &[InlineToken],
) {
    let mut cursor = line.x;
    let visual = bidi::visual_positions(line, tokens);
    for (entry_index, entry) in line.entries.iter().enumerate() {
        if let Some(token) = entry.token.map(|index| &tokens[index]) {
            let mut x = cursor;
            let first_run = runs.len();
            for (segment_index, segment) in token.segments.iter().enumerate() {
                if let Some(visual) = &visual {
                    x = visual[entry_index][segment_index];
                }
                // The place of an out-of-flow box.
                if static_position::holds_box(segment) {
                    runs.push(Run {
                        fragment: segment_fragment(line_index, line, segment, x),
                        ends_apart: false,
                        bidi: segment.bidi,
                    });
                }
                if !segment.text.is_empty() {
                    let mut style = glyph_space::segment_style(token, segment_index, entry);
                    if line.ink_offset != 0.0 && segment.place.group.is_none() {
                        style.font.glyphs.get_or_insert_default().ink_offset = line.ink_offset;
                    }
                    runs.push(Run {
                        fragment: TextLineFragment {
                            text: segment.text.clone(),
                            list_marker: segment.list_marker,
                            width: token.segment_width(segment, entry),
                            style,
                            ..segment_fragment(line_index, line, segment, x)
                        },
                        ends_apart: glyph_space::ends_apart(token, segment_index, entry),
                        bidi: segment.bidi,
                    });
                }
                x += token.segment_width(segment, entry);
            }
            // A line that ends at a soft hyphen shows the hyphenation character.
            if entry.hyphen > 0.0
                && let Some((text, _)) = &token.hyphen
                && let Some(run) = runs[first_run..].last_mut()
            {
                run.fragment.text.push_str(text);
            }
        }
        cursor += entry.width;
    }
}

/// An empty fragment at the place of `segment` on its line.
fn segment_fragment(
    line_index: usize,
    line: &InlineLine,
    segment: &InlineSegment,
    x: f64,
) -> TextLineFragment {
    let baseline = if segment.text.is_empty() {
        line.baseline
    } else {
        line.ink_baseline()
    };
    TextLineFragment {
        line: line_index,
        text: String::new(),
        node_id: segment.node_id.as_deref().map(str::to_owned),
        list_marker: false,
        right_to_left: segment.bidi.own % 2 == 1,
        marker_symbol: None,
        turn: None,
        squeeze: None,
        glyphs: Vec::new(),
        x,
        y: line.y,
        width: 0.0,
        height: line.line_height,
        baseline: line.y + inline_align::segment_baseline(baseline, &line.groups, segment)
            - segment.place.lift,
        style: (*segment.style).clone(),
    }
}

/// Joins runs that a painter can draw as one text.
fn join_runs(runs: Vec<Run>) -> Vec<TextLineFragment> {
    let mut joined: Vec<TextLineFragment> = Vec::new();
    let mut after_apart = false;
    let mut last_bidi = None;
    for Run {
        fragment,
        ends_apart,
        bidi,
    } in runs
    {
        // Text of two embedding levels never shares a fragment: the font system shapes each
        // fragment as one run of one direction.
        let split = std::mem::replace(&mut after_apart, ends_apart)
            || last_bidi.replace(bidi).is_some_and(|last| last != bidi);
        let last = joined.last_mut().filter(|_| !split);
        if let Some(last) = last.filter(|last| continues(last, &fragment)) {
            let end = (last.x + last.width).max(fragment.x + fragment.width);
            last.text.push_str(&fragment.text);
            last.width = end - last.x;
            last.height = last.height.max(fragment.height);
        } else {
            joined.push(fragment);
        }
    }
    joined
}

/// Whether `next` is more text of the same run, right after `last`.
fn continues(last: &TextLineFragment, next: &TextLineFragment) -> bool {
    // Text after a tab keeps its own position: the font system has other tab stops.
    last.line == next.line
        && !last.text.ends_with('\t')
        && last.node_id == next.node_id
        && last.list_marker == next.list_marker
        && last.style == next.style
        && !last
            .style
            .font
            .glyphs
            .is_some_and(|shape| shape.mark.is_some())
        && (last.y - next.y).abs() <= 0.01
        && (last.baseline - next.baseline).abs() <= 0.01
        && (last.x + last.width - next.x).abs() <= 0.01
}

pub(in crate::engine) fn laid_out_inline_text_ids(items: &[InlineItem]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for item in items {
        if let Some(subtree) = item.subtree.as_ref()
            && subtree.root.is_some()
        {
            collect_source_text_ids(subtree.element.visual_children(), &mut out);
        }
    }
    out
}
