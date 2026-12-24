//! Cuts a line that is wider than its box and places the ellipsis.

use super::{
    block_layout::InlineBlockLayout,
    item_bounds::{
        inline_item_bounds_and_lines_with_items_and_indent, inline_item_inside_laid_out_subtree,
    },
    items::{InlineItem, InlineToken},
    line_box::InlineLine,
    text_fragments::{inline_text_fragments_with_indent, laid_out_inline_text_ids},
};
use crate::{
    engine::{
        atomic_baseline, bidi, glyph_space,
        output::{BlockEllipsisAnchor, LayoutError, TextLineFragment},
        percentages::bases::record_is_flex_or_grid_item,
        reasons::push_unresolved_once,
        static_position, text_fit,
        tightening::{self, Tightening},
        tree_build::{
            builder::Builder,
            record::{InlineTruncationLine, Record},
        },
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

/// A line that may be cut, and what it is cut with.
struct CutLine<'a> {
    index: usize,
    line: &'a InlineLine,
    fragments: &'a [TextLineFragment],
    rtl: bool,
    ellipsis: TextMeasure,
    container_style: &'a TextStyle,
    /// The width of the box, for a line without its own.
    width: f64,
    /// The line ends with an ellipsis even when its content fits.
    clamped: bool,
}

/// Where the content of a line has to end.
struct Cut {
    left_edge: f64,
    right_edge: f64,
    cutoff: f64,
}

/// What stays visible on a cut line.
struct Kept {
    fragments: Vec<TextLineFragment>,
    hidden_items: BTreeSet<usize>,
    /// The start and end of the visible content.
    visible: Option<(f64, f64)>,
    /// The first unit does not fit, and stays anyway.
    protected_first: bool,
}

impl Kept {
    fn show(&mut self, start: f64, end: f64) {
        self.visible = Some(self.visible.map_or((start, end), |(first, last)| {
            (first.min(start), last.max(end))
        }));
    }

    fn show_fragment(&mut self, fragment: TextLineFragment) {
        self.show(fragment.x, fragment.x + fragment.width);
        self.fragments.push(fragment);
    }
}

impl CutLine<'_> {
    /// The cut of a line that is too wide or clamped.
    fn cut(&self, units: &[TruncationUnit]) -> Option<Cut> {
        if units.is_empty() && !self.clamped {
            return None;
        }
        let available_width = if self.line.available_width.is_finite() {
            self.line.available_width
        } else {
            self.width.max(0.0)
        };
        if !available_width.is_finite() {
            return None;
        }
        let left_edge = self.line.x;
        let right_edge = self.line.x + available_width;
        let content_start = units
            .iter()
            .map(|unit| unit.start)
            .fold(f64::INFINITY, f64::min);
        let content_end = units
            .iter()
            .map(|unit| unit.end)
            .fold(f64::NEG_INFINITY, f64::max);
        // Preserved spaces that hang after the line are no part of what has to fit (CSS Text 3
        // §4.1.3).
        let hang = self.line.hang;
        let overflows_end = if self.rtl {
            content_start + hang < left_edge - INLINE_TRUNCATION_EPSILON
        } else {
            content_end - hang > right_edge + INLINE_TRUNCATION_EPSILON
        };
        if !overflows_end && !self.clamped {
            return None;
        }
        // A clamped line whose content fits may be aligned away from its start. Chrome
        // measures the room for the ellipsis from the start of the content and moves nothing,
        // so the ellipsis of right-aligned text is outside the box.
        let aligned = self.clamped && !units.is_empty() && !overflows_end;
        let cutoff = if self.rtl {
            let end = if aligned { content_end } else { right_edge };
            end - available_width + self.ellipsis.width
        } else {
            let start = if aligned { content_start } else { left_edge };
            start + available_width - self.ellipsis.width
        };
        Some(Cut {
            left_edge,
            right_edge,
            cutoff,
        })
    }

    /// Puts the units in the order they are read.
    fn sort(&self, units: &mut [TruncationUnit]) {
        if self.rtl {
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
    }

    fn fits(&self, unit: TruncationUnit, cut: &Cut) -> bool {
        if self.rtl {
            unit.start >= cut.cutoff - INLINE_TRUNCATION_EPSILON
        } else {
            unit.end <= cut.cutoff + INLINE_TRUNCATION_EPSILON
        }
    }

    fn keep(&self, units: &[TruncationUnit], cut: &Cut, measurer: &mut dyn TextMeasurer) -> Kept {
        // The ellipsis of an empty line is at the line's start.
        let line_start = if self.rtl {
            cut.right_edge
        } else {
            cut.left_edge
        };
        let mut kept = Kept {
            fragments: Vec::new(),
            hidden_items: BTreeSet::new(),
            visible: units.is_empty().then_some((line_start, line_start)),
            protected_first: false,
        };
        let fitting = units
            .iter()
            .take_while(|unit| self.fits(**unit, cut))
            .count();
        for unit in &units[..fitting] {
            match unit.kind {
                TruncationUnitKind::Text(index) => {
                    kept.show_fragment(self.fragments[index].clone());
                }
                TruncationUnitKind::Atomic(_) => kept.show(unit.start, unit.end),
            }
        }
        let Some((unit, rest)) = units[fitting..].split_first() else {
            return kept;
        };
        kept.protected_first = fitting == 0;
        match unit.kind {
            TruncationUnitKind::Text(index) => {
                let (side, available) = if self.rtl {
                    (KeptSide::Right, unit.end - cut.cutoff)
                } else {
                    (KeptSide::Left, cut.cutoff - unit.start)
                };
                let fragment = &self.fragments[index];
                let trimmed = trim_fragment(fragment, side, available, fitting == 0, measurer);
                if let Some(fragment) = trimmed {
                    kept.show_fragment(fragment);
                }
            }
            TruncationUnitKind::Atomic(_) if fitting == 0 => kept.show(unit.start, unit.end),
            TruncationUnitKind::Atomic(index) => {
                kept.hidden_items.insert(index);
            }
        }
        for unit in rest {
            if let TruncationUnitKind::Atomic(index) = unit.kind {
                kept.hidden_items.insert(index);
            }
        }
        kept
    }

    /// The place of the ellipsis after the visible content. A first unit that stays although
    /// it does not fit may leave no room for it.
    fn anchor(&self, kept: &Kept, cut: &Cut) -> Option<BlockEllipsisAnchor> {
        let (visible_start, visible_end) = kept.visible?;
        let has_room = if self.rtl {
            visible_start > cut.left_edge + INLINE_TRUNCATION_EPSILON
        } else {
            visible_end < cut.right_edge - INLINE_TRUNCATION_EPSILON
        };
        if kept.protected_first && !has_room {
            return None;
        }
        let (x, available) = if self.rtl {
            let x = visible_start - self.ellipsis.width;
            (x, x - cut.left_edge)
        } else {
            (visible_end, cut.right_edge - visible_end)
        };
        Some(BlockEllipsisAnchor {
            line: self.index,
            x,
            y: self.line.y,
            height: self.line.line_height,
            baseline: self.line.y + self.line.baseline,
            available: available.max(0.0),
            style: self.container_style.clone(),
        })
    }

    fn truncate(
        &self,
        mut units: Vec<TruncationUnit>,
        measurer: &mut dyn TextMeasurer,
    ) -> Option<InlineTruncationLine> {
        let cut = self.cut(&units)?;
        self.sort(&mut units);
        let kept = self.keep(&units, &cut, measurer);
        let anchor = self.anchor(&kept, &cut);
        let mut fragments = kept.fragments;
        if let Some(anchor) = &anchor {
            fragments.push(TextLineFragment {
                line: anchor.line,
                text: "…".to_owned(),
                node_id: None,
                x: anchor.x,
                y: anchor.y,
                width: self.ellipsis.width,
                height: anchor.height,
                baseline: anchor.baseline,
                style: anchor.style.clone(),
                list_marker: false,
                right_to_left: false,
                marker_symbol: None,
                turn: None,
                squeeze: None,
                glyphs: Vec::new(),
            });
        }
        if kept.visible.is_some() {
            fragments.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.text.cmp(&b.text)));
        }
        Some(InlineTruncationLine {
            fragments,
            hidden_items: kept.hidden_items,
            anchor,
            clamped: self.clamped,
        })
    }
}

/// The prepared tokens of a box and the lines they make.
struct BrokenText {
    tokens: Vec<InlineToken>,
    lines: Vec<InlineLine>,
}

impl BrokenText {
    fn new(tokens: Vec<InlineToken>, layout: InlineBlockLayout<'_>) -> Self {
        let lines = layout.lines(&tokens);
        Self { tokens, lines }
    }
}

/// How the lines of a box are cut.
#[derive(Clone, Copy)]
struct Truncation {
    /// Every line that is too wide is cut.
    overflow: bool,
    /// The number of lines shown, when the last one ends with an ellipsis.
    clamp: Option<usize>,
}

impl Truncation {
    fn of(records: &[Record], index: usize) -> Option<Self> {
        let record = &records[index];
        let clipping = |value: &Option<String>| {
            matches!(
                value.as_deref(),
                Some("hidden" | "scroll" | "auto" | "clip")
            )
        };
        let overflow = record.inline_truncation
            && (clipping(&record.inline_truncation_overflow_x)
                || clipping(&record.inline_truncation_overflow_y));
        let clamp = record.max_lines.filter(|_| record.block_ellipsis);
        if (!overflow && clamp.is_none()) || record.inline_tokens.is_empty() {
            return None;
        }
        // CSS Display §2.7: an inline flex or grid item is blockified and
        // establishes a container for its own overflowing line.
        let holds_lines = match record.display.as_deref() {
            Some(
                "block" | "flow-root" | "inline-block" | "list-item" | "table-cell"
                | "table-caption",
            ) => true,
            Some("inline") => record_is_flex_or_grid_item(records, index),
            _ => false,
        };
        holds_lines.then_some(Self { overflow, clamp })
    }

    /// The line that ends with an ellipsis because later ones are not shown.
    fn clamped_line(self, record: &Record, lines: &[InlineLine]) -> Option<usize> {
        self.clamp
            .filter(|limit| {
                record.clamp.continues || lines.iter().skip(*limit).any(|line| !line.phantom)
            })
            .and_then(|limit| limit.checked_sub(1))
    }

    /// Moves letters closer or cuts the text inside a line, where the styles ask for it.
    /// Returns whether the text changed.
    fn fit_text(
        self,
        text: &mut BrokenText,
        record: &Record,
        layout: InlineBlockLayout<'_>,
        ellipsis: &truncation::Ellipsis<'_>,
        measurer: &mut dyn TextMeasurer,
    ) -> bool {
        let position = record.truncation_position;
        let tightening = record.clamp.tightening;
        if tightening == Tightening::Never && position == truncation::Position::End {
            return false;
        }
        // The text of the blocks after this one is not in these tokens.
        let last = self
            .clamp
            .filter(|_| !record.clamp.continues)
            .and_then(|limit| limit.checked_sub(1));
        let mut changed = false;
        for tightens in [true, false] {
            let parts =
                truncation::parts(&text.tokens, &text.lines, layout.width, last, self.overflow);
            let tokens = if tightens {
                tightening::tighten(&text.tokens, &parts, tightening)
            } else {
                truncation::truncate(position, &text.tokens, &parts, ellipsis, measurer)
            };
            if let Some(mut tokens) = tokens {
                // The text may begin with the ellipsis now, and the first token has the rule.
                if let Some(first) = tokens.first_mut() {
                    first.fit = text.tokens.first().and_then(|first| first.fit.clone());
                }
                *text = BrokenText::new(tokens, layout);
                changed = true;
            }
        }
        changed
    }

    /// Cuts the lines of a box. `settled` is the scale that its text was fitted with.
    fn cut_lines(
        self,
        text: &mut BrokenText,
        record: &mut Record,
        layout: InlineBlockLayout<'_>,
        settled: Option<f64>,
        measurer: &mut dyn TextMeasurer,
    ) {
        let mut style = record.inline_container_style.clone();
        let mut strut = record.container_strut;
        if let Some(scale) = settled {
            text_fit::scale_font(&mut style.font, scale);
            strut = strut.at(scale);
        }
        let mut ellipsis = truncation::Ellipsis {
            measure: measurer.measure("…", &style, None),
            style: &style,
            strut,
        };
        if !ellipsis.measure.width.is_finite() || ellipsis.measure.width < 0.0 {
            push_unresolved_once(
                &mut record.unresolved,
                "inlineTruncation: ellipsis measurement is not proven",
            );
            return;
        }
        if self.fit_text(text, record, layout, &ellipsis, measurer) {
            record.inline_tokens.clone_from(&text.tokens);
        }
        // At the end of its line it leaves its letter spacing out like a letter.
        if text
            .tokens
            .iter()
            .any(|token| glyph_space::trailing(token) != 0.0)
        {
            ellipsis.measure.width -= style.font.letter_spacing;
        }
        record.inline_truncations = self.lines(text, record, layout, &ellipsis, measurer);
    }

    fn lines(
        self,
        text: &BrokenText,
        record: &Record,
        layout: InlineBlockLayout<'_>,
        ellipsis: &truncation::Ellipsis<'_>,
        measurer: &mut dyn TextMeasurer,
    ) -> BTreeMap<usize, InlineTruncationLine> {
        let items = &record.inline_items;
        let BrokenText { tokens, lines } = text;
        let tokens = text_fit::scaled(tokens, lines);
        let fragments = own_fragments(record, layout);
        let (bounds, item_lines) = inline_item_bounds_and_lines_with_items_and_indent(
            &record.inline_tokens,
            items,
            layout,
        );
        let clamped_line = self.clamped_line(record, lines);
        let shown = record.max_lines.unwrap_or(lines.len());
        let mut truncations = BTreeMap::new();
        for (index, line) in lines.iter().enumerate().take(shown) {
            let clamped = clamped_line == Some(index);
            if !self.overflow && !clamped {
                continue;
            }
            let fragments: Vec<_> = fragments
                .iter()
                .filter(|fragment| fragment.line == index)
                .cloned()
                .collect();
            let units = truncation_units_for_line(index, &fragments, items, &bounds, &item_lines);
            let line = CutLine {
                index,
                line,
                fragments: &fragments,
                // The side a line ends on follows its own paragraph.
                rtl: bidi::paragraph_level(line, &tokens)
                    .map_or(record.inline_rtl, |level| level % 2 == 1),
                ellipsis: ellipsis.measure,
                container_style: ellipsis.style,
                width: layout.width,
                clamped,
            };
            if let Some(truncation) = line.truncate(units, measurer) {
                truncations.insert(index, truncation);
            }
        }
        truncations
    }
}

/// The text on the lines of the box itself, without that of atomic boxes that are laid out on
/// their own.
fn own_fragments(record: &Record, layout: InlineBlockLayout<'_>) -> Vec<TextLineFragment> {
    let laid_out_text_ids = laid_out_inline_text_ids(&record.inline_items);
    inline_text_fragments_with_indent(&record.inline_tokens, layout)
        .into_iter()
        .filter(|fragment| {
            !static_position::is_placeholder(fragment)
                && !atomic_baseline::is_line_mark(fragment)
                && fragment
                    .node_id
                    .as_ref()
                    .is_none_or(|id| !laid_out_text_ids.contains(id))
        })
        .collect()
}

/// The number of lines shown, when the last one runs on past the edge.
fn runs_on(record: &Record) -> Option<usize> {
    let filled = record.truncation_position == truncation::Position::EndFilled;
    let cut = record.block_ellipsis || record.clamp.continues;
    record.max_lines.filter(|_| filled && !cut)
}

pub(in crate::engine) fn prepare_inline_truncations(
    builder: &mut Builder<'_>,
) -> Result<(), LayoutError> {
    let measurer = &mut *builder.measurer;
    for index in 0..builder.records.len() {
        let truncation = Truncation::of(&builder.records, index);
        let record = &mut builder.records[index];
        let runs_on = runs_on(record).filter(|_| !record.inline_tokens.is_empty());
        if truncation.is_none() && runs_on.is_none() {
            continue;
        }
        let layout = builder
            .tree
            .layout(record.taffy)
            .map_err(|error| LayoutError(error.to_string()))?;
        let context = builder.tree.get_node_context(record.taffy);
        let layout = InlineBlockLayout::in_solved_box(record, context, layout);
        let tokens = layout.prepare(&record.inline_tokens).into_owned();
        let mut text = BrokenText::new(tokens, layout);
        let settled = text_fit::settle(&mut text.tokens, &text.lines);
        let ran_on =
            runs_on.is_some_and(|limit| truncation::run_on(&mut text.tokens, &text.lines, limit));
        if ran_on {
            text.lines = layout.lines(&text.tokens);
        }
        if settled.is_some() || ran_on {
            record.inline_tokens.clone_from(&text.tokens);
        }
        if let Some(truncation) = truncation {
            truncation.cut_lines(&mut text, record, layout, settled, measurer);
        }
    }
    Ok(())
}
