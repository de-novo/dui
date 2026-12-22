//! Cuts a line that is wider than its box and places the ellipsis.

use super::{
    item_bounds::{
        InlineBlockLayout, inline_item_bounds_and_lines_with_items_and_indent,
        inline_item_inside_laid_out_subtree,
    },
    items::{InlineItem, InlineToken},
    line_box::InlineLine,
    lines::layout_inline_tokens_with_indent,
    text_fragments::{inline_text_fragments_with_indent, laid_out_inline_text_ids},
    tokens::prepare_inline_tokens,
};
use crate::{
    engine::{
        atomic_baseline, bidi,
        output::{BlockEllipsisAnchor, LayoutError, TextLineFragment},
        percentages::bases::record_is_flex_or_grid_item,
        reasons::push_unresolved_once,
        static_position, text_fit, tightening,
        tree_build::{builder::Builder, record::InlineTruncationLine},
        truncation,
        truncation::{INLINE_TRUNCATION_EPSILON, grapheme_boundaries},
    },
    measure::{TextMeasure, TextMeasurer, TextStyle},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug)]
enum TruncationUnitKind {
    Text(usize),
    Atomic(usize),
}

#[derive(Clone, Copy, Debug)]
struct TruncationUnit {
    kind: TruncationUnitKind,
    start: f64,
    end: f64,
}

/// The side of a fragment that stays visible when the other side is cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeptSide {
    Left,
    Right,
}

/// The largest part of `fragment` on its `kept` side that fits `max_width`. `force_first`
/// keeps one typographic character when none fits.
fn trim_fragment(
    fragment: &TextLineFragment,
    kept: KeptSide,
    max_width: f64,
    force_first: bool,
    measurer: &mut dyn TextMeasurer,
) -> Option<TextLineFragment> {
    if fragment.width <= max_width + INLINE_TRUNCATION_EPSILON {
        return Some(fragment.clone());
    }
    let boundaries = grapheme_boundaries(&fragment.text);
    let [_, parts @ .., _] = boundaries.as_slice() else {
        return None;
    };
    let mut measured = |text: &str| measurer.measure(text, &fragment.style, None).width.max(0.0);
    let fits = |width: f64| width <= max_width + INLINE_TRUNCATION_EPSILON;
    // Right-to-left text starts at its right end, so its start stays when the left is cut.
    let keep_start = (kept == KeptSide::Left) != fragment.right_to_left;
    let (text, width) = if keep_start {
        let mut chosen = None;
        for end in parts {
            let text = &fragment.text[..*end];
            let width = measured(text);
            if !fits(width) {
                break;
            }
            chosen = Some((text, width));
        }
        chosen.or_else(|| {
            let text = &fragment.text[..*parts.first().unwrap_or(&fragment.text.len())];
            force_first.then(|| (text, measured(text)))
        })
    } else {
        parts
            .iter()
            .map(|start| &fragment.text[*start..])
            .map(|text| (text, measured(text)))
            .find(|(_, width)| fits(*width))
            .or_else(|| {
                let text = &fragment.text[*parts.last().unwrap_or(&0)..];
                force_first.then(|| (text, measured(text)))
            })
    }?;
    // Measuring the kept part on its own is intentional: a cut must not reshape or move
    // the content that remains visible.
    let x = match kept {
        KeptSide::Left => fragment.x,
        KeptSide::Right => fragment.x + (fragment.width - width).max(0.0),
    };
    Some(TextLineFragment {
        text: text.to_owned(),
        width,
        x,
        ..fragment.clone()
    })
}

fn truncation_units_for_line(
    line_index: usize,
    fragments: &[TextLineFragment],
    items: &[InlineItem],
    bounds: &[Option<(f64, f64, f64, f64)>],
    item_lines: &[Option<usize>],
) -> Vec<TruncationUnit> {
    let mut units = Vec::new();
    for (index, fragment) in fragments.iter().enumerate() {
        let object_placeholder = fragment.node_id.is_none() && fragment.text == "\u{fffc}";
        if !fragment.text.is_empty() && !object_placeholder {
            units.push(TruncationUnit {
                kind: TruncationUnitKind::Text(index),
                start: fragment.x,
                end: fragment.x + fragment.width,
            });
        }
    }
    for (index, item) in items.iter().enumerate() {
        if !item.atomic
            || inline_item_inside_laid_out_subtree(items, index)
            || item_lines.get(index).copied().flatten() != Some(line_index)
        {
            continue;
        }
        if let Some(Some((left, _, right, _))) = bounds.get(index) {
            units.push(TruncationUnit {
                kind: TruncationUnitKind::Atomic(index),
                start: *left - item.margin_left,
                end: *right + item.margin_right,
            });
        }
    }
    units
}

struct InlineTruncationLineInput<'a> {
    line_index: usize,
    line: &'a InlineLine,
    line_fragments: &'a [TextLineFragment],
    units: Vec<TruncationUnit>,
    rtl: bool,
    ellipsis_measure: TextMeasure,
    container_style: &'a TextStyle,
    width: f64,
    /// The line ends with an ellipsis even when its content fits.
    clamped: bool,
}

fn truncate_inline_line(
    input: InlineTruncationLineInput<'_>,
    measurer: &mut dyn TextMeasurer,
) -> Option<InlineTruncationLine> {
    let InlineTruncationLineInput {
        line_index,
        line,
        line_fragments,
        mut units,
        rtl,
        ellipsis_measure,
        container_style,
        width,
        clamped,
    } = input;
    let ellipsis_width = ellipsis_measure.width;
    if units.is_empty() && !clamped {
        return None;
    }
    let available_width = if line.available_width.is_finite() {
        line.available_width
    } else {
        width.max(0.0)
    };
    if !available_width.is_finite() {
        return None;
    }
    let left_edge = line.x;
    let right_edge = line.x + available_width;
    let content_start = units
        .iter()
        .map(|unit| unit.start)
        .fold(f64::INFINITY, f64::min);
    let content_end = units
        .iter()
        .map(|unit| unit.end)
        .fold(f64::NEG_INFINITY, f64::max);
    let overflows_end = if rtl {
        content_start < left_edge - INLINE_TRUNCATION_EPSILON
    } else {
        content_end > right_edge + INLINE_TRUNCATION_EPSILON
    };
    if !overflows_end && !clamped {
        return None;
    }

    if rtl {
        units.sort_by(|a, b| {
            b.end
                .total_cmp(&a.end)
                .then_with(|| b.start.total_cmp(&a.start))
        });
    } else {
        units.sort_by(|a, b| {
            a.start
                .total_cmp(&b.start)
                .then_with(|| a.end.total_cmp(&b.end))
        });
    }
    // A clamped line whose content fits may be aligned away from its start. Chrome measures
    // the room for the ellipsis from the start of the content and moves nothing, so the
    // ellipsis of right-aligned text is outside the box.
    let aligned = clamped && !units.is_empty() && !overflows_end;
    let cutoff = if rtl {
        let end = if aligned { content_end } else { right_edge };
        end - available_width + ellipsis_width
    } else {
        let start = if aligned { content_start } else { left_edge };
        start + available_width - ellipsis_width
    };
    let mut fragments = Vec::new();
    let mut hidden_items = BTreeSet::new();
    let mut truncation_started = false;
    let mut protected_first = false;
    // The ellipsis of an empty line is at the line's start.
    let line_start = if rtl { right_edge } else { left_edge };
    let mut visible_start = units.is_empty().then_some(line_start);
    let mut visible_end = visible_start;
    macro_rules! note_visible {
        ($start:expr, $end:expr) => {{
            visible_start = Some(visible_start.map_or($start, |current: f64| current.min($start)));
            visible_end = Some(visible_end.map_or($end, |current: f64| current.max($end)));
        }};
    }

    for (position, unit) in units.iter().copied().enumerate() {
        let fits = if rtl {
            unit.start >= cutoff - INLINE_TRUNCATION_EPSILON
        } else {
            unit.end <= cutoff + INLINE_TRUNCATION_EPSILON
        };
        if !truncation_started && fits {
            match unit.kind {
                TruncationUnitKind::Text(index) => {
                    let fragment = line_fragments[index].clone();
                    note_visible!(fragment.x, fragment.x + fragment.width);
                    fragments.push(fragment);
                }
                TruncationUnitKind::Atomic(_) => {
                    note_visible!(unit.start, unit.end);
                }
            }
            continue;
        }
        if !truncation_started {
            truncation_started = true;
            protected_first = position == 0;
            match unit.kind {
                TruncationUnitKind::Text(index) => {
                    let fragment = &line_fragments[index];
                    let (kept, available) = if rtl {
                        (KeptSide::Right, unit.end - cutoff)
                    } else {
                        (KeptSide::Left, cutoff - unit.start)
                    };
                    let trimmed = trim_fragment(fragment, kept, available, position == 0, measurer);
                    if let Some(fragment) = trimmed {
                        note_visible!(fragment.x, fragment.x + fragment.width);
                        fragments.push(fragment);
                    }
                }
                TruncationUnitKind::Atomic(index) => {
                    if position == 0 {
                        note_visible!(unit.start, unit.end);
                    } else {
                        hidden_items.insert(index);
                    }
                }
            }
            continue;
        }
        if let TruncationUnitKind::Atomic(index) = unit.kind {
            hidden_items.insert(index);
        }
    }

    let (Some(visible_start), Some(visible_end)) = (visible_start, visible_end) else {
        return Some(InlineTruncationLine {
            fragments,
            hidden_items,
            anchor: None,
            clamped,
        });
    };
    let insert_ellipsis = if protected_first {
        if rtl {
            visible_start > left_edge + INLINE_TRUNCATION_EPSILON
        } else {
            visible_end < right_edge - INLINE_TRUNCATION_EPSILON
        }
    } else {
        true
    };
    let mut anchor = None;
    if insert_ellipsis {
        let x = if rtl {
            visible_start - ellipsis_width
        } else {
            visible_end
        };
        let baseline = line.y + line.baseline;
        let available = if rtl { x - left_edge } else { right_edge - x }.max(0.0);
        let ellipsis_anchor = BlockEllipsisAnchor {
            line: line_index,
            x,
            y: line.y,
            height: line.line_height,
            baseline,
            available,
            style: container_style.clone(),
        };
        fragments.push(TextLineFragment {
            line: line_index,
            text: "…".to_owned(),
            node_id: None,
            x,
            y: line.y,
            width: ellipsis_width,
            height: line.line_height,
            baseline,
            style: container_style.clone(),
            list_marker: false,
            right_to_left: false,
            marker_symbol: None,
            turn: None,
            squeeze: None,
        });
        anchor = Some(ellipsis_anchor);
    }
    fragments.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.text.cmp(&b.text)));
    Some(InlineTruncationLine {
        fragments,
        hidden_items,
        anchor,
        clamped,
    })
}

pub(in crate::engine) fn prepare_inline_truncations(
    builder: &mut Builder<'_>,
) -> Result<(), LayoutError> {
    let tree = &builder.tree;
    let measurer = &mut *builder.measurer;
    for index in 0..builder.records.len() {
        let record = &builder.records[index];
        let clamp = record.max_lines.filter(|_| record.block_ellipsis);
        if !(record.inline_truncation || clamp.is_some()) || record.inline_tokens.is_empty() {
            continue;
        }
        let clipping_overflow =
            |value| matches!(value, Some("hidden" | "scroll" | "auto" | "clip"));
        let truncates = record.inline_truncation
            && (clipping_overflow(record.inline_truncation_overflow_x.as_deref())
                || clipping_overflow(record.inline_truncation_overflow_y.as_deref()));
        if !truncates && clamp.is_none() {
            continue;
        }
        // CSS Display §2.7: an inline flex or grid item is blockified and
        // establishes a container for its own overflowing line.
        match record.display.as_deref() {
            Some(
                "block" | "flow-root" | "inline-block" | "list-item" | "table-cell"
                | "table-caption",
            ) => {}
            Some("inline") if record_is_flex_or_grid_item(&builder.records, index) => {}
            _ => continue,
        }
        let record = &mut builder.records[index];
        let mut inline_tokens = record.inline_tokens.clone();
        let inline_items = record.inline_items.clone();
        let layout = tree
            .layout(record.taffy)
            .map_err(|error| LayoutError(error.to_string()))?;
        let border_left = f64::from(layout.border.left);
        let padding_left = f64::from(layout.padding.left);
        let content_width = (f64::from(layout.size.width)
            - border_left
            - f64::from(layout.border.right)
            - padding_left
            - f64::from(layout.padding.right))
        .max(0.0);
        let container_line_height = record.container_strut.line_height();
        let first_line_indent = tree
            .get_node_context(record.taffy)
            .and_then(|context| {
                context
                    .text_indent
                    .as_ref()
                    .and_then(|indent| indent.px(Some(content_width), false))
            })
            .unwrap_or(0.0);
        let floats = tree
            .get_node_context(record.taffy)
            .map(|context| context.float_rects.as_slice())
            .unwrap_or(&[]);
        let align = record.line_align();
        let prepare = |tokens: &[InlineToken]| {
            let no_wrap = record.inline_no_wrap;
            prepare_inline_tokens(tokens, Some(content_width), no_wrap, floats).into_owned()
        };
        let break_lines = |tokens: &[InlineToken]| {
            layout_inline_tokens_with_indent(
                tokens,
                Some(content_width),
                record.inline_no_wrap,
                container_line_height,
                floats,
                first_line_indent,
                Some(record.container_strut),
            )
        };
        let mut prepared = prepare(&inline_tokens);
        let mut lines = break_lines(&prepared);
        let ellipsis_measure = measurer.measure("…", &record.inline_container_style, None);
        let ellipsis_width = ellipsis_measure.width;
        if !ellipsis_width.is_finite() || ellipsis_width < 0.0 {
            push_unresolved_once(
                &mut record.unresolved,
                "inlineTruncation: ellipsis measurement is not proven",
            );
            continue;
        }
        let position = record.truncation_position;
        if record.clamp.tightens || position != truncation::Position::End {
            // The text of the blocks after this one is not in these tokens.
            let last = clamp
                .filter(|_| !record.clamp.continues)
                .and_then(|limit| limit.checked_sub(1));
            let ellipsis = truncation::Ellipsis {
                measure: ellipsis_measure,
                style: &record.inline_container_style,
                strut: record.container_strut,
            };
            let mut changed = false;
            for tightens in [true, false] {
                let parts = truncation::parts(&prepared, &lines, content_width, last, truncates);
                let tokens = if tightens {
                    record
                        .clamp
                        .tightens
                        .then(|| tightening::tighten(&prepared, &parts))
                        .flatten()
                } else {
                    truncation::truncate(position, &prepared, &parts, &ellipsis, measurer)
                };
                if let Some(tokens) = tokens {
                    prepared = tokens;
                    lines = break_lines(&prepared);
                    changed = true;
                }
            }
            if changed {
                inline_tokens.clone_from(&prepared);
                record.inline_tokens.clone_from(&prepared);
            }
        }
        let prepared = text_fit::scaled(&prepared, &lines);
        let laid_out_text_ids = laid_out_inline_text_ids(&inline_items);
        let fragments: Vec<_> = inline_text_fragments_with_indent(
            &inline_tokens,
            InlineBlockLayout {
                width: content_width,
                container_line_height,
                align,
                no_wrap: record.inline_no_wrap,
                floats,
                first_line_indent,
                strut: Some(record.container_strut),
            },
        )
        .into_iter()
        .filter(|fragment| {
            !static_position::is_placeholder(fragment)
                && !atomic_baseline::is_line_mark(fragment)
                && fragment
                    .node_id
                    .as_ref()
                    .is_none_or(|id| !laid_out_text_ids.contains(id))
        })
        .collect();
        let (bounds, item_lines) = inline_item_bounds_and_lines_with_items_and_indent(
            &inline_tokens,
            &inline_items,
            InlineBlockLayout {
                width: content_width,
                container_line_height,
                align,
                no_wrap: record.inline_no_wrap,
                floats,
                first_line_indent,
                strut: Some(record.container_strut),
            },
        );
        let mut truncations = BTreeMap::new();
        let shown = record.max_lines.unwrap_or(lines.len());
        let clamped_line = clamp
            .filter(|limit| {
                record.clamp.continues || lines.iter().skip(*limit).any(|line| !line.phantom)
            })
            .and_then(|limit| limit.checked_sub(1));
        for (line_index, line) in lines.iter().enumerate().take(shown) {
            let clamped = clamped_line == Some(line_index);
            if !truncates && !clamped {
                continue;
            }
            let line_fragments: Vec<_> = fragments
                .iter()
                .filter(|fragment| fragment.line == line_index)
                .cloned()
                .collect();
            let units = truncation_units_for_line(
                line_index,
                &line_fragments,
                &inline_items,
                &bounds,
                &item_lines,
            );
            if let Some(truncation) = truncate_inline_line(
                InlineTruncationLineInput {
                    line_index,
                    line,
                    line_fragments: &line_fragments,
                    units,
                    // The side a line ends on follows its own paragraph.
                    rtl: bidi::paragraph_level(line, prepared.as_ref())
                        .map_or(record.inline_rtl, |level| level % 2 == 1),
                    ellipsis_measure,
                    container_style: &record.inline_container_style,
                    width: content_width,
                    clamped,
                },
                measurer,
            ) {
                truncations.insert(line_index, truncation);
            }
        }
        record.inline_truncations = truncations;
    }
    Ok(())
}
