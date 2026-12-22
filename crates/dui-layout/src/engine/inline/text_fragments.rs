//! The text runs a painter draws on each line.

#[cfg(test)]
use super::line_align::LineAlign;
use super::{
    item_bounds::InlineBlockLayout,
    items::{InlineItem, InlineToken},
    lines::layout_inline_tokens_with_indent,
    tokens::prepare_inline_tokens,
};
#[cfg(test)]
use crate::engine::leaf_context::FloatRect;
use crate::engine::{
    atomic_baseline, bidi, glyph_space, inline_align, model_text::collect_source_text_ids,
    output::TextLineFragment, static_position, text_fit,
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

pub(in crate::engine) fn inline_text_fragments_with_indent(
    tokens: &[InlineToken],
    layout: InlineBlockLayout<'_>,
) -> Vec<TextLineFragment> {
    let InlineBlockLayout {
        width,
        container_line_height,
        align,
        no_wrap,
        floats,
        first_line_indent,
        strut,
    } = layout;
    let tokens = prepare_inline_tokens(tokens, Some(width), no_wrap, floats);
    let tokens = tokens.as_ref();
    let mut lines = layout_inline_tokens_with_indent(
        tokens,
        Some(width),
        no_wrap,
        container_line_height,
        floats,
        first_line_indent,
        strut,
    );
    let tokens = text_fit::scaled(tokens, &lines);
    let tokens = tokens.as_ref();
    align.apply(&mut lines, tokens, width);
    let mut fragments = Vec::new();
    // Text after a widened separator keeps its own position.
    let mut justified = Vec::new();
    for (line_index, line) in lines.iter().enumerate() {
        let line_y = line.y;
        let mut cursor = line.x;
        let visual = bidi::visual_positions(line, tokens);
        for (entry_index, entry) in line.entries.iter().enumerate() {
            if let Some(token_index) = entry.token {
                let token = &tokens[token_index];
                let mut segment_x = cursor;
                let first_fragment = fragments.len();
                for (segment_index, segment) in token.segments.iter().enumerate() {
                    if let Some(visual) = &visual {
                        segment_x = visual[entry_index][segment_index];
                    }
                    let baseline = line_y
                        + inline_align::segment_baseline(line.baseline, &line.groups, segment)
                        - segment.place.lift;
                    // The place of an out-of-flow box.
                    if static_position::holds_box(segment) {
                        justified.push((false, segment.bidi));
                        fragments.push(TextLineFragment {
                            line: line_index,
                            text: String::new(),
                            node_id: segment.node_id.clone(),
                            list_marker: false,
                            right_to_left: segment.bidi.own % 2 == 1,
                            marker_symbol: None,
                            turn: None,
                            squeeze: None,
                            x: segment_x,
                            y: line_y,
                            width: 0.0,
                            height: line.line_height,
                            baseline,
                            style: segment.style.clone(),
                        });
                    }
                    if !segment.text.is_empty() {
                        let apart = glyph_space::ends_apart(token, segment_index, entry);
                        justified.push((apart, segment.bidi));
                        fragments.push(TextLineFragment {
                            line: line_index,
                            text: segment.text.clone(),
                            node_id: segment.node_id.clone(),
                            list_marker: segment.list_marker,
                            right_to_left: segment.bidi.own % 2 == 1,
                            marker_symbol: None,
                            turn: None,
                            squeeze: None,
                            x: segment_x,
                            y: line_y,
                            width: token.segment_width(segment, entry),
                            height: line.line_height,
                            baseline,
                            style: glyph_space::segment_style(token, segment_index, entry),
                        });
                    }
                    segment_x += token.segment_width(segment, entry);
                }
                // A line that ends at a soft hyphen shows the hyphenation character.
                if entry.hyphen > 0.0
                    && let Some((text, _)) = &token.hyphen
                    && let Some(fragment) = fragments[first_fragment..].last_mut()
                {
                    fragment.text.push_str(text);
                }
            }
            cursor += entry.width;
        }
    }

    let mut merged: Vec<TextLineFragment> = Vec::new();
    let mut after_justified = false;
    let mut last_bidi = None;
    for (fragment, (justified, bidi)) in fragments.into_iter().zip(justified) {
        // Text of two embedding levels never shares a fragment: the font system shapes each
        // fragment as one run of one direction.
        let split = std::mem::replace(&mut after_justified, justified)
            || last_bidi.replace(bidi).is_some_and(|last| last != bidi);
        if let Some(last) = merged.last_mut().filter(|_| !split) {
            let adjacent = (last.x + last.width - fragment.x).abs() <= 0.01;
            let same_baseline = (last.baseline - fragment.baseline).abs() <= 0.01;
            // Text after a tab keeps its own position: the font system has other tab stops.
            if last.line == fragment.line
                && !last.text.ends_with('\t')
                && last.node_id == fragment.node_id
                && last.list_marker == fragment.list_marker
                && last.style == fragment.style
                && (last.y - fragment.y).abs() <= 0.01
                && same_baseline
                && adjacent
            {
                let end = (last.x + last.width).max(fragment.x + fragment.width);
                last.text.push_str(&fragment.text);
                last.width = end - last.x;
                last.height = last.height.max(fragment.height);
                continue;
            }
        }
        merged.push(fragment);
    }
    for (index, line) in lines.iter().enumerate().filter(|(_, line)| !line.phantom) {
        let style = line
            .entries
            .iter()
            .filter_map(|entry| entry.token.or(entry.end))
            .find_map(|token| tokens[token].segments.first())
            .map(|segment| segment.style.clone())
            .unwrap_or_default();
        merged.push(atomic_baseline::line_mark(
            index,
            line.y + line.baseline,
            line.y,
            line.line_height,
            &style,
        ));
    }
    merged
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
