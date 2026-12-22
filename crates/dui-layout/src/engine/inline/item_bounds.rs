//! The rectangles of inline boxes on the lines they reach.

use super::{
    items::{InlineItem, InlineToken},
    line_align::LineAlign,
    line_box::InlineStrut,
    lines::layout_inline_tokens_with_indent,
    tokens::prepare_inline_tokens,
};
use crate::engine::{
    bidi, inline_align, leaf_context::FloatRect, output::InlineBoxFragment, ruby, text_fit,
};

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

pub(in crate::engine) struct InlineBlockLayout<'a> {
    pub(in crate::engine) width: f64,
    pub(in crate::engine) container_line_height: f64,
    pub(in crate::engine) align: LineAlign,
    pub(in crate::engine) no_wrap: bool,
    pub(in crate::engine) floats: &'a [FloatRect],
    pub(in crate::engine) first_line_indent: f64,
    pub(in crate::engine) strut: Option<InlineStrut>,
}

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
        last.x = last.x.min(piece.x);
        last.y = last.y.min(piece.y);
        last.width = right - last.x;
        last.height = bottom - last.y;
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
    mut item_rects: Option<&mut Vec<Vec<InlineBoxFragment>>>,
) -> InlineItemBounds {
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
    let mut bounds = vec![None::<(f64, f64, f64, f64)>; item_count];
    for (line_index, line) in lines.iter().enumerate() {
        let line_y = line.y;
        let mut cursor = line.x;
        let visual = bidi::visual_positions(line, tokens);
        for (entry_index, entry) in line.entries.iter().enumerate() {
            if let Some(token_index) = entry.token {
                let token = &tokens[token_index];
                let mut segment_x = cursor;
                // The border box of an atomic box, which the boxes in it are centred in while
                // they have no layout of their own.
                let atomic_box = token
                    .atomic
                    .and_then(|index| {
                        token
                            .segments
                            .iter()
                            .find(|segment| segment.item == Some(index))
                    })
                    .and_then(|segment| {
                        let baseline =
                            inline_align::segment_baseline(line.baseline, &line.groups, segment);
                        Some((line_y + baseline - segment.place.top?, segment.height))
                    });
                for (segment_index, segment) in token.segments.iter().enumerate() {
                    if let Some(visual) = &visual {
                        segment_x = visual[entry_index][segment_index];
                    }
                    // An inline box also covers the inline boxes nested in it.
                    let outside = ruby::is_outside(token, segment, entry);
                    let covers =
                        |item: &usize| !outside || items.is_none_or(|items| !items[*item].ruby);
                    let mut covering = segment.item.filter(covers);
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
                        // CSS2 §10.6.1: a non-replaced inline box's border box is its
                        // first-available-font content area — the independently rounded
                        // ascent and descent — plus its vertical padding and border, around
                        // its own baseline. Fallback glyph faces and the line height never
                        // count toward it.
                        let inline_content_area = items
                            .map(|items| &items[item])
                            .filter(|entry| !entry.atomic)
                            .and_then(|entry| entry.content_area.map(|area| (entry, area)));
                        let (segment_y, bottom) =
                            if let Some((inline, (content_ascent, content_descent))) =
                                inline_content_area
                            {
                                let fitted = line.fitted.as_ref();
                                let scale = fitted.map_or(1.0, |fitted| fitted.scale);
                                let (content_ascent, content_descent) =
                                    (content_ascent * scale, content_descent * scale);
                                let (group, rise) = fitted
                                    .and_then(|fitted| fitted.places.get(item))
                                    .map_or((inline.group, inline.rise), |place| {
                                        (place.group, place.rise)
                                    });
                                let baseline =
                                    inline_align::baseline_in(line.baseline, &line.groups, group)
                                        - rise;
                                let top =
                                    line_y + baseline - content_ascent - inline.vertical_start;
                                (
                                    top,
                                    top + content_ascent + content_descent + inline.vertical_extras,
                                )
                            } else {
                                let (top, height) =
                                    atomic_box.unwrap_or((line_y, line.line_height));
                                let segment_y = top + (height - segment.height) / 2.0;
                                let (above, below) = items
                                    .map(|items| &items[item])
                                    .filter(|item| !item.atomic && item.replaced.is_none())
                                    .map_or((0.0, 0.0), |item| {
                                        (item.vertical_start, item.vertical_end)
                                    });
                                (segment_y - above, segment_y + segment.height + below)
                            };
                        if let Some(fixed_width) = items.and_then(|items| {
                            items[item].border_box_width.filter(|_| items[item].atomic)
                        }) {
                            bounds[item] = Some(match bounds[item] {
                                Some((x, y, right, old_bottom)) => {
                                    (x, y.min(segment_y), right, old_bottom.max(bottom))
                                }
                                None => (segment_x, segment_y, segment_x + fixed_width, bottom),
                            });
                            if let Some(rects) = item_rects.as_deref_mut() {
                                rects[item].push(InlineBoxFragment {
                                    line: line_index,
                                    x: segment_x,
                                    y: segment_y,
                                    width: fixed_width,
                                    height: bottom - segment_y,
                                    cut_left: false,
                                    cut_right: false,
                                });
                            }
                        } else {
                            // The box around an atomic box covers its margins too.
                            let around_atomic = token.atomic.is_some_and(|atomic| atomic != item);
                            let right = if around_atomic && visual.is_none() {
                                cursor + entry.width
                            } else {
                                segment_x + token.segment_width(segment, entry)
                            };
                            if let Some(rects) = item_rects.as_deref_mut() {
                                rects[item].push(InlineBoxFragment {
                                    line: line_index,
                                    x: segment_x,
                                    y: segment_y,
                                    width: right - segment_x,
                                    height: bottom - segment_y,
                                    cut_left: false,
                                    cut_right: false,
                                });
                            }
                            bounds[item] = Some(match bounds[item] {
                                Some((x, y, old_right, old_bottom)) => (
                                    x.min(segment_x),
                                    y.min(segment_y),
                                    old_right.max(right),
                                    old_bottom.max(bottom),
                                ),
                                None => (segment_x, segment_y, right, bottom),
                            });
                        }
                    }
                    segment_x += token.segment_width(segment, entry);
                }
            }
            cursor += entry.width;
        }
        if visual.is_none()
            && let Some(rects) = item_rects.as_deref_mut()
        {
            rects
                .iter_mut()
                .for_each(|rects| join_line_rects(rects, line_index, false));
        }
        if visual.is_some()
            && let Some(rects) = item_rects.as_deref_mut()
        {
            rects
                .iter_mut()
                .for_each(|rects| join_line_rects(rects, line_index, true));
        }
    }
    // A nested atomic box whose height was resolved from a percentage keeps that border-box
    // height. In a cross-start flex line it starts at the container's content edge;
    // otherwise it stays centred on its own line content, as other nested boxes are.
    if let Some(items) = items {
        for index in 0..items.len().min(bounds.len()) {
            let item = &items[index];
            let Some((height, cross_start)) = item.resolved_percent_height else {
                continue;
            };
            let Some((x, y, right, bottom)) = bounds[index] else {
                continue;
            };
            let container_top = item
                .container
                .filter(|_| cross_start)
                .and_then(|container| {
                    bounds[container].map(|(_, top, _, _)| top + items[container].vertical_start)
                });
            let top = match container_top {
                Some(top) => top + item.margin_top,
                None => (y + bottom - height) / 2.0,
            };
            bounds[index] = Some((x, top, right, top + height));
        }
    }
    bounds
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
