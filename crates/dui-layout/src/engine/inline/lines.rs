//! Breaks tokens into lines and measures the block they make.

use super::{
    exclusion::{Exclusion, Piece},
    items::{InlineLineEntry, InlineToken},
    line_box::{InlineLine, InlineStrut},
    text_units,
    tokens::{
        advance_from, anywhere_min_width, fit_replaced_tokens, prepare_inline_tokens, unit_end,
    },
};
use crate::engine::{
    atomic_inline::contribution::intrinsic_tokens,
    balance::{self, LineEnds},
    glyph_space, ink_width,
    leaf_context::FloatRect,
    line_clamp::clamped_lines_height,
    pretty, text_fit, text_rules,
};
use std::ops::Range;

/// Width tolerance shared by line breaking and float placement, in CSS pixels.
pub(in crate::engine) const FIT_EPSILON: f64 = 0.01;

/// The start and the width of the room between the floats beside a line.
pub(in crate::engine) fn line_slot<'a>(
    floats: impl IntoIterator<Item = &'a FloatRect>,
    content_width: f64,
    top: f64,
    height: f64,
) -> (f64, f64) {
    if !content_width.is_finite() {
        return (0.0, content_width);
    }
    let bottom = top + height.max(0.0);
    let mut left_edge: f64 = 0.0;
    let mut right_edge = content_width;
    for float in floats {
        let overlaps = float.top < bottom && float.bottom > top;
        if !overlaps {
            continue;
        }
        if float.right <= 0.0 || float.left >= content_width {
            continue;
        }
        // CSS Shapes 1 §3: a float with a wrap shape shortens the line by the shape's
        // farthest edge within the line's own band.
        let (low, high) = match &float.shape {
            None => (float.left, float.right),
            Some(shape) => match shape.extent(top - float.top, bottom - float.top) {
                Some((low, high)) => (float.left + low, float.left + high),
                None => continue,
            },
        };
        if float.left_float {
            left_edge = left_edge.max(high);
        } else {
            right_edge = right_edge.min(low);
        }
    }
    (left_edge, (right_edge - left_edge).max(0.0))
}

/// CSS 2.1 §9.5: when a shortened line box is too small for any content, move its top
/// below float bottom edges until the first token fits (or only an unbreakably wide token
/// remains, which overflows even without floats).
fn shifted_line_slot(
    floats: &[FloatRect],
    content_width: f64,
    mut top: f64,
    height: f64,
    needed_width: f64,
) -> (f64, f64, f64) {
    if floats.is_empty() || !content_width.is_finite() {
        return (top, 0.0, content_width);
    }
    for _ in 0..4096 {
        let (left, width) = line_slot(floats, content_width, top, height);
        if width + FIT_EPSILON >= needed_width || needed_width > content_width + FIT_EPSILON {
            return (top, left, width);
        }
        let bottom = top + height.max(0.0);
        let mut next_bottom = f64::INFINITY;
        for float in floats {
            let vertically_active = float.top < bottom && float.bottom > top;
            let horizontally_relevant = float.right > 0.0 && float.left < content_width;
            if vertically_active && horizontally_relevant && float.bottom > top + 0.01 {
                // Chrome moves a line past a shaped float one pixel at a time, as the
                // room beside a shape changes within the float.
                let next = if float.shape.is_some() {
                    float.bottom.min(top + 1.0)
                } else {
                    float.bottom
                };
                next_bottom = next_bottom.min(next);
            }
        }
        if !next_bottom.is_finite() || next_bottom <= top + 0.01 {
            return (top, left, width);
        }
        top = next_bottom;
    }
    let (left, width) = line_slot(floats, content_width, top, height);
    (top, left, width)
}

fn indented_line_slot(x: f64, limit: f64, indent: f64) -> (f64, f64) {
    (x + indent, (limit - indent).max(0.0))
}

#[cfg(test)]
fn layout_inline_tokens(
    tokens: &[InlineToken],
    width_limit: Option<f64>,
    no_wrap: bool,
    fallback_line_height: f64,
    floats: &[FloatRect],
) -> Vec<InlineLine> {
    break_lines(
        tokens,
        LineSpace {
            width: width_limit,
            no_wrap,
            line_height: fallback_line_height,
            floats,
            first_line_indent: 0.0,
            strut: None,
        },
    )
}

/// The space that lines are broken in.
#[derive(Clone, Copy)]
pub(in crate::engine) struct LineSpace<'a> {
    pub(in crate::engine) width: Option<f64>,
    pub(in crate::engine) no_wrap: bool,
    /// The height of a line without a strut and without taller content.
    pub(in crate::engine) line_height: f64,
    pub(in crate::engine) floats: &'a [FloatRect],
    pub(in crate::engine) first_line_indent: f64,
    pub(in crate::engine) strut: Option<InlineStrut>,
}

impl LineSpace<'_> {
    fn unlimited(self) -> bool {
        self.no_wrap || self.width.is_none_or(|width| !width.is_finite())
    }
}

/// Puts the tokens on lines and gives each line its height.
pub(in crate::engine) fn break_lines(
    tokens: &[InlineToken],
    space: LineSpace<'_>,
) -> Vec<InlineLine> {
    if tokens.is_empty() {
        return Vec::new();
    }
    let fitted = text_fit::in_box(tokens, space.width, |tokens, scale| {
        let strut = space.strut.map(|strut| InlineStrut {
            trim: strut.trim.by(scale, scale),
            ..strut.at(scale)
        });
        break_lines(tokens, LineSpace { strut, ..space })
    });
    if let Some(lines) = fitted {
        return lines;
    }
    let mut lines = LineBreaker::new(tokens, space, None).break_all();
    if !space.unlimited() && space.floats.is_empty() && tokens[0].exclusion.is_none() {
        let again = |ends| LineBreaker::new(tokens, space, Some(ends)).break_all();
        lines = balance::finish(&lines, tokens, again).unwrap_or(lines);
    }
    ink_width::shift(&mut lines, tokens);
    let fitted = text_fit::fit(
        &mut lines,
        tokens,
        space.width,
        space.floats,
        space.line_height,
        space.strut,
    );
    let tokens = fitted.as_deref().unwrap_or(tokens);
    let above = space.strut.map_or(0.0, |strut| strut.above);
    text_rules::make_room_for_marks(&mut lines, tokens, above);
    if let Some(mut strut) = space.strut {
        strut.trim.scale(&lines);
        let (line_spacing, paragraph_spacing) = strut.spacing;
        // Lines around an area are apart from the start.
        if tokens[0].exclusion.is_none() {
            text_rules::space_lines(&mut lines, line_spacing, paragraph_spacing);
            for line in lines.iter_mut().skip(1) {
                line.y += strut.under_first;
            }
        }
        strut.trim.apply(&mut lines);
    }
    lines
}

/// The finished lines and the line that is being filled.
struct LineBreaker<'a> {
    tokens: &'a [InlineToken],
    space: LineSpace<'a>,
    lines: Vec<InlineLine>,
    /// The first line after the last forced break.
    segment_start: usize,
    entries: Vec<InlineLineEntry>,
    /// Collapsible spaces, places and end edges after the last content of the line. The
    /// spaces only count when more content follows on the same line.
    pending: Vec<usize>,
    /// The width of `entries`.
    width: f64,
    x: f64,
    y: f64,
    /// The width the line may have.
    limit: f64,
    /// The first line at the height of this one, when the text flows around an area. `None`
    /// before the first height is tried.
    row: Option<usize>,
    /// The free pieces right of this line at its height, the next one last.
    pieces: Vec<Piece>,
    /// The line keeps the phrases of its text whole. It does unless its first phrase is too
    /// wide for it.
    phrases: bool,
    /// Where lines end instead of at `limit`.
    ends: Option<LineEnds>,
}

impl<'a> LineBreaker<'a> {
    fn new(tokens: &'a [InlineToken], space: LineSpace<'a>, ends: Option<LineEnds>) -> Self {
        let mut breaker = Self {
            tokens,
            space,
            lines: Vec::new(),
            segment_start: 0,
            entries: Vec::new(),
            pending: Vec::new(),
            width: 0.0,
            x: 0.0,
            y: 0.0,
            limit: 0.0,
            row: None,
            pieces: Vec::new(),
            phrases: true,
            ends,
        };
        breaker.start_line();
        breaker
    }

    fn break_all(mut self) -> Vec<InlineLine> {
        let mut index = 0;
        while index < self.tokens.len() {
            let token = &self.tokens[index];
            if token.hard_break {
                self.break_here(index);
                index += 1;
                continue;
            }
            if token.stays() || token.collapsible_space() {
                self.pending.push(index);
                index += 1;
                continue;
            }
            index = self.add_unit(index);
        }
        if !self.entries.is_empty() {
            self.close(false, false);
        }
        self.finish_segment();
        if self
            .pending
            .iter()
            .any(|index| self.tokens[*index].is_place())
        {
            self.start_line();
            self.close(false, true);
        }
        self.lines
    }

    fn indent(&self) -> f64 {
        if self.lines.is_empty() {
            self.space.first_line_indent
        } else {
            0.0
        }
    }

    /// The area that the text flows around, with the width of the block.
    fn exclusion(&self) -> Option<(&'a Exclusion, f64)> {
        let exclusion = self.tokens[0].exclusion.as_deref()?;
        let width = self.space.width.filter(|_| !self.space.unlimited())?;
        Some((exclusion, width))
    }

    /// The height at which the line after the finished ones starts.
    fn below_row(&self, row: usize) -> f64 {
        let row = &self.lines[row..];
        let bottom = row
            .iter()
            .map(|line| line.y + line.line_height)
            .fold(self.y, f64::max);
        let (line, paragraph) = self.space.strut.map_or((0.0, 0.0), |strut| strut.spacing);
        let ends = row.last().is_some_and(|line| line.last);
        bottom + line + if ends { paragraph } else { 0.0 }
    }

    /// Starts a line in the next free piece beside the area. `false` when the line is below
    /// the area already, so that no other piece is wider.
    fn next_piece(&mut self, area: &Exclusion, width: f64) -> bool {
        let height = self.space.line_height;
        while self.pieces.is_empty() {
            self.y = match self.row {
                None => self.y,
                Some(row) if row < self.lines.len() => self.below_row(row),
                Some(_) => match area.below(self.y) {
                    Some(below) => below,
                    None => return false,
                },
            };
            self.row = Some(self.lines.len());
            self.pieces = area.pieces(width, self.y, self.y + height);
            self.pieces.reverse();
        }
        if let Some((x, limit)) = self.pieces.pop() {
            (self.x, self.limit) = indented_line_slot(x, limit, self.indent());
        }
        true
    }

    /// Starts a line below the last one, beside the floats there.
    fn start_line(&mut self) {
        self.phrases = true;
        if let Some((area, width)) = self.exclusion() {
            self.width = 0.0;
            self.next_piece(area, width);
            return;
        }
        self.y = self
            .lines
            .last()
            .map_or(self.y, |last| last.y + last.line_height);
        self.width = 0.0;
        let (x, limit) = if self.space.unlimited() {
            (0.0, f64::INFINITY)
        } else {
            line_slot(
                self.space.floats,
                self.space.width.unwrap_or(f64::INFINITY),
                self.y,
                self.space.line_height,
            )
        };
        (self.x, self.limit) = indented_line_slot(x, limit, self.indent());
    }

    /// CSS Text 3 §4.1.3: a preserved pre-wrap sequence breaks after its last space
    /// or tab. Keep the fragments and exclude their hanging advances from alignment
    /// and the width of a soft-wrapped line.
    fn hanging_width(&self) -> f64 {
        let mut hang = 0.0;
        for entry in self.entries.iter().rev() {
            let Some(token) = entry.token.map(|index| &self.tokens[index]) else {
                continue;
            };
            if token.pre_wrap_space() {
                hang += entry.width;
            } else if !token.stays() {
                break;
            }
        }
        hang
    }

    /// Ends the line, at a `soft` break or at the end of its content. See
    /// [`InlineLine::phantom`].
    fn close(&mut self, soft: bool, phantom: bool) {
        // Places and end edges stay where the content before them ends.
        for index in std::mem::take(&mut self.pending) {
            if self.tokens[index].stays() {
                let width = self.tokens[index].width;
                self.entries.push(InlineLineEntry::new(Some(index), width));
                self.width += width;
            }
        }
        glyph_space::end_line(&mut self.entries, &mut self.width, self.tokens, self.limit);
        let hang = if soft || self.width > self.limit {
            self.hanging_width()
        } else {
            0.0
        };
        if self.entries.is_empty() {
            return;
        }
        let entries = std::mem::take(&mut self.entries);
        let mut line = InlineLine {
            last: !soft,
            indent: self.indent(),
            x: self.x,
            y: self.y,
            available_width: self.limit,
            width: (self.width - hang).max(0.0)
                + ink_width::of(ink_width::on_line(&entries, self.tokens)),
            line_height: 0.0,
            baseline: 0.0,
            ink_offset: 0.0,
            groups: Vec::new(),
            phantom,
            hang,
            entries,
            trim_end: 0.0,
            fitted: None,
        };
        line.measure(self.tokens, self.space.line_height, self.space.strut);
        self.lines.push(line);
    }

    /// Puts a token at the end of the line.
    fn place(&mut self, index: usize) {
        let token = &self.tokens[index];
        let mut entry = InlineLineEntry::new(Some(index), token.width_at(self.x + self.width));
        let after_text = self.entries.iter().any(|entry| {
            entry
                .token
                .is_some_and(|index| self.tokens[index].has_text())
        });
        if !after_text {
            let first = self.lines.last().is_none_or(|line| line.last);
            entry.start_change = glyph_space::start_of_line(token, first);
            entry.width += entry.start_change;
        }
        self.width += entry.width;
        self.entries.push(entry);
    }

    /// Ends the line at a forced break.
    fn break_here(&mut self, index: usize) {
        // Leading and consecutive breaks each terminate a line, even
        // if it contains no text. A trailing break starts no extra line.
        let in_item = |token: &InlineToken| token.segments.iter().any(|part| part.item.is_some());
        if self.tokens[index]
            .segments
            .iter()
            .any(|s| s.style.font.glyphs.is_some_and(|g| g.mark.is_some()))
        {
            self.place(index);
        } else if self.entries.is_empty() || in_item(&self.tokens[index]) {
            let mut end = InlineLineEntry::new(None, 0.0);
            end.end = Some(index);
            self.entries.push(end);
        }
        self.close(false, false);
        self.finish_segment();
        self.start_line();
    }

    /// Evens out the lines since the last forced break, for `text-wrap: pretty`.
    fn finish_segment(&mut self) {
        let tokens = self.tokens;
        let LineSpace {
            line_height, strut, ..
        } = self.space;
        let lines = &mut self.lines[self.segment_start..];
        let whole_lines = self.space.floats.is_empty() && tokens[0].exclusion.is_none();
        if !self.space.unlimited() && whole_lines && tokens[0].pretty {
            pretty::finish(lines, tokens, line_height, strut);
        }
        self.segment_start = self.lines.len();
    }

    /// The tokens from `index` that stay together on this line.
    fn unit(&self, index: usize) -> Range<usize> {
        index..unit_end(self.tokens, index, self.phrases)
    }

    /// Adds the tokens from `index` that stay together, on the next line when they do not fit
    /// on this one. Returns the token after them.
    fn add_unit(&mut self, index: usize) -> usize {
        let mut unit = self.unit(index);
        if self.entries.is_empty() {
            let tokens = self.tokens;
            self.pending.retain(|index| tokens[*index].stays());
            if let Some((area, width)) = self.exclusion() {
                while !self.fits(&tokens[unit.clone()]) && self.next_piece(area, width) {}
            }
        }
        self.make_room(&unit);
        if self.entries.is_empty() {
            unit = self.unit(index);
            // A soft wrap can also leave the first unit beside a float.
            if !self.space.unlimited() && self.exclusion().is_none() {
                self.move_below_floats(&unit);
            }
            self.phrases = self.space.unlimited() || self.fits(&self.tokens[unit.clone()]);
            unit = self.unit(index);
        }
        let end = unit.end;
        for index in std::mem::take(&mut self.pending) {
            self.place(index);
        }
        for index in unit {
            self.place(index);
        }
        end
    }

    /// Moves an empty line down until the unit fits beside the floats.
    fn move_below_floats(&mut self, unit: &Range<usize>) {
        let unit = &self.tokens[unit.clone()];
        let height = unit
            .iter()
            .map(|token| token.line_height)
            .fold(self.space.line_height, f64::max);
        let (y, x, limit) = shifted_line_slot(
            self.space.floats,
            self.space.width.unwrap_or(f64::INFINITY),
            self.y,
            height,
            self.indent() + advance_from(unit, self.x),
        );
        self.y = y;
        (self.x, self.limit) = indented_line_slot(x, limit, self.indent());
    }

    /// Whether the line goes on with the unit.
    fn takes(&self, unit: &Range<usize>) -> bool {
        match &self.ends {
            Some(LineEnds::Before(starts)) if starts.contains(&unit.start) => false,
            Some(LineEnds::Width(width)) => {
                self.fits_in(&self.tokens[unit.clone()], width - self.indent())
            }
            Some(LineEnds::Before(_)) | None => self.fits(&self.tokens[unit.clone()]),
        }
    }

    /// Whether the unit fits on the line after the pending spaces.
    fn fits(&self, unit: &[InlineToken]) -> bool {
        self.fits_in(unit, self.limit)
    }

    fn fits_in(&self, unit: &[InlineToken], limit: f64) -> bool {
        let end = self.x + self.width;
        let spaces = self.pending.iter().fold(0.0, |width, index| {
            width + self.tokens[*index].width_at(end + width)
        });
        let width = spaces + advance_from(unit, end + spaces);
        // Preserved spaces at the end of a line hang instead of moving to the next one.
        let slack = unit.last().map_or(0.0, glyph_space::end_slack);
        let keeps: f64 = unit.iter().map(|part| part.keeps).sum();
        let line = ink_width::on_line(&self.entries, self.tokens).chain(unit);
        self.width + width + ink_width::of(line) - slack + keeps <= limit + FIT_EPSILON
    }

    /// Ends lines until the unit fits.
    fn make_room(&mut self, unit: &Range<usize>) {
        let tokens = self.tokens;
        let first = &tokens[unit.start];
        while !(self.entries.is_empty() || first.pre_wrap_space() || self.takes(unit)) {
            let space = self
                .pending
                .iter()
                .copied()
                .find(|index| tokens[*index].collapsible_space());
            let carried = text_rules::end_line_at_hyphen(
                &mut self.entries,
                &mut self.width,
                tokens,
                self.limit,
                space.map(|space| [&tokens[space], first]),
            );
            self.close(true, false);
            self.start_line();
            if carried.is_empty() {
                break;
            }
            // Words moved down from a soft hyphen may need another break.
            for index in carried {
                self.place(index);
            }
            self.pending.extend(space);
        }
    }
}

pub(in crate::engine) fn measure_inline_tokens(
    tokens: &[InlineToken],
    width_limit: Option<f64>,
    min_content: bool,
    no_wrap: bool,
    fallback_line_height: f64,
    floats: &[FloatRect],
) -> (f64, f64) {
    measure_inline_tokens_with_indent(
        tokens,
        width_limit,
        min_content,
        no_wrap,
        fallback_line_height,
        floats,
        InlineMeasureOptions::default(),
    )
}

/// Optional line-shaping inputs beyond the token run and its measure: the first-line
/// indent of the block, the line-clamp limit of the block size, and the container strut.
#[derive(Clone, Copy, Default)]
pub(in crate::engine) struct InlineMeasureOptions {
    pub(in crate::engine) first_line_indent: f64,
    pub(in crate::engine) max_lines: Option<usize>,
    pub(in crate::engine) strut: Option<InlineStrut>,
}

/// Inline sizes always count every line box: Chrome 158 sizes a shrink-to-fit clamped
/// box from all of its content (a 1-line clamp of `aa<br>bbbbbbbbbb` is as wide as the
/// suppressed second line). Only the block size stops at the clamp point.
pub(in crate::engine) fn measure_inline_tokens_with_indent(
    tokens: &[InlineToken],
    width_limit: Option<f64>,
    min_content: bool,
    no_wrap: bool,
    fallback_line_height: f64,
    floats: &[FloatRect],
    options: InlineMeasureOptions,
) -> (f64, f64) {
    let InlineMeasureOptions {
        first_line_indent,
        max_lines,
        strut,
    } = options;
    if tokens.is_empty() {
        return (0.0, 0.0);
    }
    let intrinsic = min_content || width_limit.is_none();
    let counted = intrinsic.then(|| intrinsic_tokens(tokens, min_content && !no_wrap));
    let tokens = counted.as_deref().unwrap_or(tokens);
    if min_content && !no_wrap {
        // Compressible replaced boxes with percentage sizes contribute zero to min-content
        // (CSS Sizing 3 §5.2.2).
        let fitted = fit_replaced_tokens(tokens, Some(0.0));
        let mut width = 0.0f64;
        let mut before = 0.0;
        let mut start = 0;
        while start < fitted.len() {
            let end = unit_end(&fitted, start, true);
            let unit = &fitted[start..end];
            start = end;
            if unit[0].tail {
                before += unit[0].width;
                width = width.max(before);
                continue;
            }
            if unit[0].collapsible_space() || unit[0].is_place() {
                continue;
            }
            // A word that ends at a soft hyphen may end a line with the hyphen.
            let hyphen = unit
                .last()
                .and_then(|token| token.hyphen.as_ref())
                .map_or(0.0, |(_, width)| *width);
            before = advance_from(unit, 0.0) + glyph_space::start_of_line(&unit[0], start == end)
                - unit
                    .last()
                    .and_then(|token| token.segments.last())
                    .map_or(0.0, |segment| segment.glyph.after)
                - unit.last().map_or(0.0, glyph_space::trailing);
            let whole = || before + hyphen + ink_width::of(unit.iter());
            width = width.max(match unit {
                [token] => anywhere_min_width(token).unwrap_or_else(whole),
                _ => whole(),
            });
        }
        return measure_inline_tokens_with_indent(
            tokens,
            Some(width),
            false,
            false,
            fallback_line_height,
            &[],
            options,
        );
    }
    let tokens = prepare_inline_tokens(tokens, width_limit, no_wrap, floats);
    let lines = break_lines(
        &tokens,
        LineSpace {
            width: width_limit,
            no_wrap,
            line_height: fallback_line_height,
            floats,
            first_line_indent,
            strut,
        },
    );
    let shown = text_fit::scaled(&tokens, &lines);
    let width = lines
        .iter()
        .map(|line| text_units::width_of(&shown, line) + line.indent)
        .fold(0.0f64, f64::max);
    (width, clamped_lines_height(&lines, max_lines))
}

#[cfg(test)]
mod tests {
    use super::{
        InlineMeasureOptions, layout_inline_tokens, measure_inline_tokens,
        measure_inline_tokens_with_indent,
    };
    use crate::{
        engine::{
            inline::{
                content::inline_content_for,
                text_fragments::inline_text_fragments,
                white_space::{collapse_white_space, wrapping_space},
            },
            table,
            tests::{element, keyword, text, token},
        },
        measure::{TextMeasure, TextMeasurer, TextStyle},
        style::{ComputedStyle, FontUnitMetrics, LayoutEnvironment},
    };
    use dui_core::source_model as sm;

    #[test]
    fn non_breaking_spaces_survive_collapse_and_pretty_respects_hard_breaks() {
        for space in ['\u{00a0}', '\u{202f}', '\u{2007}'] {
            assert!(!wrapping_space(space));
            for mode in ["normal", "pre-line"] {
                assert_eq!(
                    collapse_white_space(&format!("  A{space}{space}B{space}  "), mode),
                    format!("A{space}{space}B{space}")
                );
            }
        }
        let mut tokens = vec![
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
            token(None, 0.0, false),
            token(None, 20.0, false),
        ];
        tokens[5].hard_break = true;
        for t in &mut tokens {
            t.pretty = true;
        }
        let lines = layout_inline_tokens(&tokens, Some(70.0), false, 12.0, &[]);
        assert_eq!(
            lines.iter().map(|l| l.width).collect::<Vec<_>>(),
            vec![66.0, 20.0]
        );
    }

    #[test]
    fn pretty_wrap_moves_whole_words_and_preserves_their_measured_runs() {
        let mut tokens = vec![
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(Some(0), 20.0, false),
            token(None, 6.0, true),
            token(None, 20.0, false),
        ];
        for t in &mut tokens {
            t.pretty = true;
        }
        tokens[4].segments[0].node_id = Some("word".into());
        tokens[4].segments[0].layout_ascent = 20.0;
        tokens[4].line_height = 22.0;
        let lines = layout_inline_tokens(&tokens, Some(70.0), false, 12.0, &[]);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].width, lines[1].width), (43.0, 46.0));
        assert_eq!(
            (lines[0].line_height, lines[1].y, lines[1].line_height),
            (12.0, 12.0, 22.0)
        );
        assert_eq!(
            lines[1]
                .entries
                .iter()
                .filter_map(|e| e.token)
                .collect::<Vec<_>>(),
            vec![4, 5, 6]
        );
        let fragments = inline_text_fragments(&tokens, 70.0, 12.0, None, false, &[]);
        let word = fragments
            .iter()
            .find(|f| f.node_id.as_deref() == Some("word"))
            .expect("word");
        assert_eq!((word.line, word.x, word.y), (1, 0.0, 12.0));
        assert_eq!(
            measure_inline_tokens(&tokens, Some(70.0), false, false, 12.0, &[]),
            (46.0, 34.0)
        );
        assert_eq!(
            layout_inline_tokens(&tokens, Some(70.0), true, 12.0, &[]).len(),
            1
        );

        // The removed line break restores the actual separating space.
        // A wider space can make the candidate overflow.
        tokens[5].width = 32.0;
        let unchanged = layout_inline_tokens(&tokens, Some(70.0), false, 12.0, &[]);
        assert_eq!((unchanged[0].width, unchanged[1].width), (66.0, 20.0));
    }

    #[test]
    fn balance_wrap_equalizes_lines_without_changing_their_count() {
        let mut tokens = vec![
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
        ];
        for t in &mut tokens {
            t.balance = Some(48.0);
        }
        // Greedy wrapping at 70px leaves 66/20; balancing narrows the measure
        // until both lines carry two words each.
        let lines = layout_inline_tokens(&tokens, Some(70.0), false, 12.0, &[]);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].width, lines[1].width), (43.0, 43.0));
        assert_eq!(
            measure_inline_tokens(&tokens, Some(70.0), false, false, 12.0, &[]),
            (43.0, 24.0)
        );
    }

    #[test]
    fn balance_wrap_keeps_greedy_lines_when_a_word_cannot_move() {
        let mut tokens = vec![
            token(None, 60.0, false),
            token(None, 3.0, true),
            token(None, 20.0, false),
        ];
        for t in &mut tokens {
            t.balance = Some(48.0);
        }
        // The first word alone nearly fills the line; no narrower measure keeps
        // two words together, so the greedy 60/20 split is the balanced result.
        let lines = layout_inline_tokens(&tokens, Some(70.0), false, 12.0, &[]);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].width, lines[1].width), (60.0, 20.0));
    }

    #[test]
    fn mixed_inline_tokens_wrap_at_soft_spaces() {
        let tokens = vec![
            token(None, 30.0, false),
            token(None, 5.0, true),
            token(Some(0), 30.0, false),
        ];
        let (width, height) = measure_inline_tokens(&tokens, Some(35.0), false, false, 12.0, &[]);
        assert_eq!(width, 30.0);
        assert_eq!(height, 24.0);
    }

    #[test]
    fn tab_columns_use_the_supplied_space_advance_and_restart_at_each_line() {
        use sm::StyleProperty as P;
        struct Advances;
        impl TextMeasurer for Advances {
            fn measure(&mut self, text: &str, _: &TextStyle, _: Option<f64>) -> TextMeasure {
                assert!(!text.contains('\t'), "a tab is not a font glyph");
                let width = text
                    .chars()
                    .map(|c| match c {
                        ' ' => 3.,
                        '0' => 8.,
                        _ => 5.,
                    })
                    .sum();
                TextMeasure {
                    width,
                    height: 10.,
                    ascent: 8.,
                }
            }
        }
        let env = LayoutEnvironment {
            width: 500.0,
            height: 500.0,
            viewport_gutter: 0.0,
            root_font_size: 16.0,
            font_scale: 1.0,
            zoom: 1.0,
            dark: false,
            font: FontUnitMetrics::default(),
        };
        let mut inherited = ComputedStyle::default();
        inherited.values.insert(P::WhiteSpace, keyword("pre"));
        let cell = element("cell", "td", vec![text("data", "aa\tx\n\tx")]);
        // Without an author value the initial interval is eight space advances.
        assert_eq!(
            table::cell_content(
                &cell,
                &inherited,
                env,
                &mut Advances,
                &crate::engine::atomic_inline::known::KnownLayouts::default()
            ),
            Some((29., 29.))
        );
        inherited
            .values
            .insert(P::TabSize, sm::StyleValue::Number { value: 4. });
        // After two glyphs the next stop is only 2px away (< 0.5ch).
        let (_, tokens) = inline_content_for(
            &cell.children,
            &inherited,
            env,
            &mut Advances,
            &crate::engine::atomic_inline::known::KnownLayouts::default(),
        );
        let lines = layout_inline_tokens(&tokens, None, true, 10., &[]);
        assert_eq!(
            lines.iter().map(|line| line.width).collect::<Vec<_>>(),
            [29., 17.]
        );
    }

    #[test]
    fn fixed_text_indent_contributes_to_max_content_width() {
        let tokens = vec![
            token(None, 20.0, false),
            token(None, 2.0, true),
            token(None, 20.0, false),
        ];
        let (width, height) = measure_inline_tokens_with_indent(
            &tokens,
            None,
            false,
            false,
            12.0,
            &[],
            InlineMeasureOptions {
                first_line_indent: 20.0,
                max_lines: None,
                strut: None,
            },
        );
        assert_eq!((width, height), (62.0, 12.0));
    }
}
