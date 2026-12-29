//! The rectangles of inline boxes on the lines they reach.

#[cfg(test)]
use super::line_align::LineAlign;
use super::{
    block_layout::InlineBlockLayout,
    items::{InlineItem, InlineSegment, InlineToken},
    line_box::InlineLine,
};
#[cfg(test)]
use crate::engine::leaf_context::FloatRect;
use crate::engine::{bidi, inline_align, output::InlineBoxFragment, ruby};

pub(in crate::engine) fn inline_item_inside_laid_out_subtree(
    items: &[InlineItem],
    item: usize,
) -> bool {
    let mut container = items.get(item).and_then(|item| item.container);
    while let Some(index) = container {
        let ancestor = &items[index];
        if ancestor.atomic
            && ancestor
                .subtree
                .as_ref()
                .is_some_and(|subtree| subtree.root.is_some())
        {
            return true;
        }
        container = ancestor.container;
    }
    false
}

type InlineItemBounds = Vec<Option<(f64, f64, f64, f64)>>;

#[cfg(test)]
fn inline_item_bounds(
    tokens: &[InlineToken],
    item_count: usize,
    width: f64,
    container_line_height: f64,
    align: Option<&str>,
    no_wrap: bool,
    floats: &[FloatRect],
) -> InlineItemBounds {
    inline_item_bounds_impl(
        tokens,
        None,
        item_count,
        InlineBlockLayout {
            width,
            container_line_height,
            align: LineAlign::same(align),
            no_wrap,
            floats,
            first_line_indent: 0.0,
            strut: None,
        },
        None,
    )
}

pub(in crate::engine) fn inline_item_bounds_with_items_and_indent(
    tokens: &[InlineToken],
    items: &[InlineItem],
    layout: InlineBlockLayout<'_>,
) -> InlineItemBounds {
    inline_item_bounds_impl(tokens, Some(items), items.len(), layout, None)
}

pub(super) fn inline_item_bounds_and_lines_with_items_and_indent(
    tokens: &[InlineToken],
    items: &[InlineItem],
    layout: InlineBlockLayout<'_>,
) -> (InlineItemBounds, Vec<Option<usize>>) {
    let (bounds, rects) = inline_item_bounds_and_rects(tokens, items, layout);
    let lines = rects
        .iter()
        .map(|rects| rects.last().map(|rect| rect.line))
        .collect();
    (bounds, lines)
}

/// Every item's bounds, and the part of the item on each line it is on.
pub(in crate::engine) fn inline_item_bounds_and_rects(
    tokens: &[InlineToken],
    items: &[InlineItem],
    layout: InlineBlockLayout<'_>,
) -> (InlineItemBounds, Vec<Vec<InlineBoxFragment>>) {
    let mut rects = vec![Vec::new(); items.len()];
    let bounds =
        inline_item_bounds_impl(tokens, Some(items), items.len(), layout, Some(&mut rects));
    (bounds, rects)
}

/// Join the pieces of one box on `line`. On a line with text of two directions the pieces
/// that are apart stay apart (CSS 2.1 §8.6, §9.2.1.1).
fn join_line_rects(rects: &mut Vec<InlineBoxFragment>, line: usize, reordered: bool) {
    let start = rects
        .iter()
        .position(|rect| rect.line == line)
        .unwrap_or(rects.len());
    let mut pieces = rects.split_off(start);
    if reordered {
        pieces.sort_by(|a, b| a.x.total_cmp(&b.x));
    }
    for piece in pieces {
        let last = rects[start..].last_mut();
        let Some(last) = last.filter(|last| !reordered || piece.x <= last.x + last.width + 0.01)
        else {
            rects.push(piece);
            continue;
        };
        let right = (last.x + last.width).max(piece.x + piece.width);
        let bottom = (last.y + last.height).max(piece.y + piece.height);
        let line_bottom = last.y + last.height + last.line_below;
        let line_top = last.y - last.line_above;
        last.x = last.x.min(piece.x);
        last.y = last.y.min(piece.y);
        (last.line_above, last.line_below) = (last.y - line_top, line_bottom - bottom);
        last.width = right - last.x;
        last.height = bottom - last.y;
    }
}

/// Notes how far the parts on `line` go past its text: into the spaces that hang after it.
fn note_hanging(rects: &mut [InlineBoxFragment], index: usize, line: &InlineLine) {
    if line.hang <= 0.0 {
        return;
    }
    for rect in rects.iter_mut().filter(|rect| rect.line == index) {
        let past = (rect.x + rect.width - line.x - line.width).max(line.x - rect.x);
        rect.hang = past.clamp(0.0, line.hang.min(rect.width));
    }
}

/// Find the ends an inline box is cut at (CSS Fragmentation 3 `box-decoration-break: slice`):
/// it has its start edge on its first line and its end edge on its last one, each at the
/// outermost part there (CSS 2.1 §8.6). The parts of one line go from left to right.
pub(in crate::engine) fn cut_line_parts(parts: &mut [InlineBoxFragment], rtl: bool) {
    for part in parts.iter_mut() {
        (part.cut_left, part.cut_right) = (true, true);
    }
    let (Some(first), Some(last)) = (
        parts.first().map(|part| part.line),
        parts.last().map(|part| part.line),
    ) else {
        return;
    };
    let (left, right) = if rtl { (last, first) } else { (first, last) };
    if let Some(part) = parts.iter_mut().find(|part| part.line == left) {
        part.cut_left = false;
    }
    if let Some(part) = parts.iter_mut().rfind(|part| part.line == right) {
        part.cut_right = false;
    }
}

fn inline_item_bounds_impl(
    tokens: &[InlineToken],
    items: Option<&[InlineItem]>,
    item_count: usize,
    layout: InlineBlockLayout<'_>,
    rects: Option<&mut Vec<Vec<InlineBoxFragment>>>,
) -> InlineItemBounds {
    let tokens = layout.prepare(tokens);
    let (tokens, lines) = layout.aligned_lines(&tokens);
    let mut collected = ItemRects {
        items,
        bounds: vec![None; item_count],
        rects,
    };
    for (index, line) in lines.iter().enumerate() {
        collected.add_line(index, line, &tokens);
    }
    collected.place_percentage_heights();
    collected.bounds
}

/// The rectangles of the items on the lines so far.
struct ItemRects<'a> {
    items: Option<&'a [InlineItem]>,
    bounds: InlineItemBounds,
    /// The parts of each item, when the caller wants them.
    rects: Option<&'a mut Vec<Vec<InlineBoxFragment>>>,
}

/// A segment on its line.
struct PlacedSegment<'a> {
    line_index: usize,
    line: &'a InlineLine,
    token: &'a InlineToken,
    segment: &'a InlineSegment,
    x: f64,
    width: f64,
    /// The top and height of the border box of an atomic box, which the boxes in it are
    /// centred in while they have no layout of their own.
    atomic_box: Option<(f64, f64)>,
    /// The right margin edge of an atomic box, for the boxes around it.
    margin_right: Option<f64>,
}

/// The top and height of the border box of the atomic box that `token` holds.
fn atomic_border_box(line: &InlineLine, token: &InlineToken) -> Option<(f64, f64)> {
    let index = token.atomic?;
    let segment = token
        .segments
        .iter()
        .find(|segment| segment.item == Some(index))?;
    let baseline = inline_align::segment_baseline(line.baseline, &line.groups, segment);
    Some((line.y + baseline - segment.place.top?, segment.height))
}

impl ItemRects<'_> {
    fn add_line(&mut self, line_index: usize, line: &InlineLine, tokens: &[InlineToken]) {
        let mut cursor = line.x;
        let visual = bidi::visual_positions(line, tokens);
        for (entry_index, entry) in line.entries.iter().enumerate() {
            if let Some(token) = entry.token.map(|index| &tokens[index]) {
                let mut x = cursor;
                let atomic_box = atomic_border_box(line, token);
                for (segment_index, segment) in token.segments.iter().enumerate() {
                    if let Some(visual) = &visual {
                        x = visual[entry_index][segment_index];
                    }
                    let width = token.segment_width(segment, entry);
                    let placed = PlacedSegment {
                        line_index,
                        line,
                        token,
                        segment,
                        x,
                        width,
                        atomic_box,
                        margin_right: visual.is_none().then_some(cursor + entry.width),
                    };
                    self.cover_segment(&placed, ruby::is_outside(token, segment, entry));
                    x += width;
                }
            }
            cursor += entry.width;
        }
        if let Some(rects) = self.rects.as_deref_mut() {
            for rects in rects {
                join_line_rects(rects, line_index, visual.is_some());
                note_hanging(rects, line_index, line);
            }
        }
    }

    /// Adds the segment to its item and to the inline boxes that item is nested in.
    /// `outside` is text that hangs out of its ruby.
    fn cover_segment(&mut self, placed: &PlacedSegment<'_>, outside: bool) {
        let items = self.items;
        let covers = |item: &usize| !outside || items.is_none_or(|items| !items[*item].ruby);
        let mut covering = placed.segment.item.filter(covers);
        while let Some(item) = covering {
            covering = items.and_then(|items| {
                items[item].parent.filter(|parent| {
                    // An annotation is not part of the ruby's own box.
                    let inside = items[*parent].annotation.is_some();
                    !items[*parent].atomic
                        && (inside || items[item].annotation.is_none())
                        && covers(parent)
                })
            });
            self.cover(item, placed);
        }
    }

    fn cover(&mut self, index: usize, placed: &PlacedSegment<'_>) {
        let item = self.items.map(|items| &items[index]);
        let (y, bottom) = placed.vertical_range(index, item);
        let fixed_width = item
            .filter(|item| item.atomic)
            .and_then(|item| item.border_box_width);
        let around_atomic = placed.token.atomic.is_some_and(|atomic| atomic != index);
        // The box around an atomic box covers its margins too.
        let right = placed
            .margin_right
            .filter(|_| around_atomic)
            .unwrap_or(placed.x + placed.width);
        if let Some(rects) = self.rects.as_deref_mut() {
            rects[index].push(InlineBoxFragment {
                line: placed.line_index,
                x: placed.x,
                y,
                width: fixed_width.unwrap_or(right - placed.x),
                height: bottom - y,
                cut_left: false,
                cut_right: false,
                cut_top: false,
                cut_bottom: false,
                line_above: y - placed.line.y,
                line_below: placed.line.y + placed.line.line_height - bottom,
                hang: 0.0,
            });
        }
        self.bounds[index] = Some(match (self.bounds[index], fixed_width) {
            (Some((x, old_y, old_right, old_bottom)), Some(_)) => {
                (x, old_y.min(y), old_right, old_bottom.max(bottom))
            }
            (None, Some(width)) => (placed.x, y, placed.x + width, bottom),
            (Some((x, old_y, old_right, old_bottom)), None) => (
                x.min(placed.x),
                old_y.min(y),
                old_right.max(right),
                old_bottom.max(bottom),
            ),
            (None, None) => (placed.x, y, right, bottom),
        });
    }

    /// A nested atomic box whose height was resolved from a percentage keeps that border-box
    /// height. In a cross-start flex line it starts at the container's content edge;
    /// otherwise it stays centred on its own line content, as other nested boxes are.
    fn place_percentage_heights(&mut self) {
        let Some(items) = self.items else { return };
        for index in 0..items.len().min(self.bounds.len()) {
            let item = &items[index];
            let Some((height, cross_start)) = item.resolved_percent_height else {
                continue;
            };
            let Some((x, y, right, bottom)) = self.bounds[index] else {
                continue;
            };
            let container_top = item
                .container
                .filter(|_| cross_start)
                .and_then(|container| {
                    self.bounds[container]
                        .map(|(_, top, _, _)| top + items[container].vertical_start)
                });
            let top = match container_top {
                Some(top) => top + item.margin_top,
                None => (y + bottom - height) / 2.0,
            };
            self.bounds[index] = Some((x, top, right, top + height));
        }
    }
}

impl PlacedSegment<'_> {
    /// The top and bottom of the part of an item that the segment is in.
    fn vertical_range(&self, index: usize, item: Option<&InlineItem>) -> (f64, f64) {
        if self.line.phantom
            && let Some(inline) = item.filter(|item| !item.atomic)
        {
            // Chrome 159 gives a box on such a line no height.
            let top = self.line.y - inline.rise;
            return (top, top);
        }
        if let Some(inline) = item.filter(|item| !item.atomic)
            && let Some(area) = inline.content_area
        {
            return self.content_area_range(index, inline, area);
        }
        let (top, height) = self
            .atomic_box
            .unwrap_or((self.line.y, self.line.line_height));
        let y = top + (height - self.segment.height) / 2.0;
        let (above, below) = item
            .filter(|item| !item.atomic && item.replaced.is_none())
            .map_or((0.0, 0.0), |item| (item.vertical_start, item.vertical_end));
        (y - above, y + self.segment.height + below)
    }

    /// CSS2 §10.6.1: a non-replaced inline box's border box is its first-available-font
    /// content area — the independently rounded ascent and descent — plus its vertical
    /// padding and border, around its own baseline. Fallback glyph faces and the line height
    /// never count toward it.
    fn content_area_range(
        &self,
        index: usize,
        inline: &InlineItem,
        (ascent, descent): (f64, f64),
    ) -> (f64, f64) {
        let fitted = self.line.fitted.as_ref();
        let scale = fitted.map_or(1.0, |fitted| fitted.scale);
        let (ascent, descent) = (ascent * scale, descent * scale);
        let (group, rise) = fitted
            .and_then(|fitted| fitted.places.get(index))
            .map_or((inline.group, inline.rise), |place| {
                (place.group, place.rise)
            });
        let baseline =
            inline_align::baseline_in(self.line.baseline, &self.line.groups, group) - rise;
        let top = self.line.y + baseline - ascent - inline.vertical_start;
        (top, top + ascent + descent + inline.vertical_extras)
    }
}

#[cfg(test)]
mod tests {
    use super::inline_item_bounds;
    use crate::engine::tests::token;

    #[test]
    fn inline_space_inside_an_inline_element_contributes_to_its_bounds() {
        let tokens = vec![
            token(Some(1), 10.0, false),
            token(Some(0), 4.0, true),
            token(Some(0), 5.0, false),
            token(Some(0), 4.0, true),
            token(Some(2), 10.0, false),
        ];
        let bounds = inline_item_bounds(&tokens, 3, 200.0, 12.0, None, false, &[]);
        let (x, _, right, _) = bounds[0].expect("separator bounds");
        assert_eq!(right - x, 13.0);
    }

    #[test]
    fn hard_break_tokens_start_new_inline_lines() {
        let mut newline = token(None, 0.0, true);
        newline.hard_break = true;
        let tokens = vec![
            token(Some(0), 10.0, false),
            newline,
            token(Some(1), 10.0, false),
        ];
        let bounds = inline_item_bounds(&tokens, 2, 200.0, 12.0, None, false, &[]);
        let first_y = bounds[0].expect("first").1;
        let second_y = bounds[1].expect("second").1;
        assert_eq!(second_y - first_y, 12.0);
    }
}
