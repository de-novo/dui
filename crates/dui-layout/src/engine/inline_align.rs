//! `vertical-align` of inline boxes, and the height and baseline of the line boxes that hold
//! them (CSS 2.1 §10.8, CSS Inline 3 §3).

use super::{
    ComputedStyle, InlineItem, InlineLineEntry, InlineSegment, InlineStrut, InlineToken,
    LayoutEnvironment, TextMeasurer, TextStyle, keyword, specified_font_size_of, text_rules,
    text_style, vertical_align_length_offset,
};
use dui_core::source_model as sm;
use std::sync::Arc;

/// The edge of the line box a box with `vertical-align: top` or `bottom` sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LineEdge {
    Top,
    Bottom,
}

/// How a box is aligned with its parent inline box, with the parent's font already resolved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Align {
    /// The box's baseline is this far above the parent's baseline.
    Raised(f64),
    /// The middle of the box is this far above the parent's baseline: half its x-height.
    Middle(f64),
    /// The top of the box is at the parent's ascent.
    TextTop(f64),
    /// The bottom of the box is at the parent's descent.
    TextBottom(f64),
    Line(LineEdge),
}

impl Default for Align {
    fn default() -> Self {
        Self::Raised(0.0)
    }
}

/// Chrome lays lines out in units of 1/64 px and rounds a baseline shift down to them.
fn layout_unit(value: f64) -> f64 {
    (value * 64.0).floor() / 64.0
}

impl Align {
    /// The alignment of a box with `style` inside a box with `parent`. An unproven length
    /// returns its reason.
    pub fn of(
        style: &ComputedStyle,
        env: LayoutEnvironment,
        parent: &ComputedStyle,
        parent_env: LayoutEnvironment,
        measurer: &mut dyn TextMeasurer,
    ) -> (Self, Option<String>) {
        let property = sm::StyleProperty::VerticalAlign;
        let Some(value) = keyword(&style.values, property) else {
            let font_size = specified_font_size_of(style, env, env.root_font_size);
            return match vertical_align_length_offset(style, env, font_size) {
                Ok(offset) => (Self::Raised(offset), None),
                Err(reason) => (Self::default(), Some(format!("verticalAlign: {reason}"))),
            };
        };
        let font = TextStyle {
            line_height: None,
            ..text_style(parent, parent_env)
        };
        let size = font.font.size.max(0.0);
        let align = match value {
            // CSS leaves the amount to the user agent; these are Chrome's.
            "sub" => Self::Raised(-layout_unit(size / 5.0 + 1.0)),
            "super" => Self::Raised(layout_unit(size / 3.0 + 1.0)),
            "middle" => {
                // CSS Values 4 §6.1.1: a font without a known x-height uses 0.5em.
                let x_height = measurer.font_metrics(&font).x_height.unwrap_or(size / 2.0);
                Self::Middle((x_height / 2.0 * 64.0).round() / 64.0)
            }
            "text-top" => Self::TextTop(content_area(&font, measurer).0),
            "text-bottom" => Self::TextBottom(content_area(&font, measurer).1),
            "top" => Self::Line(LineEdge::Top),
            "bottom" => Self::Line(LineEdge::Bottom),
            _ => Self::default(),
        };
        (align, None)
    }

    /// How far above the parent's baseline the baseline of a box with this ascent and
    /// descent is. A box on a line edge has no fixed distance.
    pub fn raise(self, ascent: f64, descent: f64) -> f64 {
        match self {
            Self::Raised(by) => by,
            Self::Middle(middle) => middle - (ascent - descent) / 2.0,
            Self::TextTop(top) => top - ascent,
            Self::TextBottom(bottom) => descent - bottom,
            Self::Line(_) => 0.0,
        }
    }

    fn edge(self) -> Option<LineEdge> {
        match self {
            Self::Line(edge) => Some(edge),
            Self::Raised(_) | Self::Middle(_) | Self::TextTop(_) | Self::TextBottom(_) => None,
        }
    }
}

/// The ascent and descent of the first available font, in whole pixels as line layout uses
/// them.
fn content_area(font: &TextStyle, measurer: &mut dyn TextMeasurer) -> (f64, f64) {
    measurer.first_available_font_metrics(font).map_or_else(
        || {
            let probe = measurer.measure(" ", font, None);
            (probe.ascent, (probe.height - probe.ascent).max(0.0))
        },
        |(ascent, descent)| (ascent.round(), descent.round()),
    )
}

/// The ascent and descent an inline box adds to its line with no text in it: the strut of its
/// own font and line height (CSS 2.1 §10.8.1).
pub(super) fn strut_of(
    style: &TextStyle,
    leading_share: Option<f64>,
    measurer: &mut dyn TextMeasurer,
) -> (f64, f64) {
    let natural = TextStyle {
        line_height: None,
        ..style.clone()
    };
    let shaped = |measurer: &mut dyn TextMeasurer| {
        measurer
            .shaped_font_metrics(" ", &natural)
            .unwrap_or_else(|| {
                let probe = measurer.measure(" ", &natural, None);
                (probe.ascent, (probe.height - probe.ascent).max(0.0))
            })
    };
    let Some(line_height) = style.line_height else {
        return shaped(measurer);
    };
    let (ascent, descent) = measurer
        .first_available_font_metrics(&natural)
        .unwrap_or_else(|| shaped(measurer));
    text_rules::leading(
        ascent.round(),
        descent.round(),
        line_height.max(0.0),
        leading_share,
    )
}

/// A box on a line edge and everything aligned inside it: the "aligned subtree" of CSS 2.1
/// §10.8.1. The number is the item of that box.
pub(super) type Group = Option<(usize, LineEdge)>;

/// An ascent and descent from the baseline of `group`, or from the line's baseline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Extent {
    group: Group,
    ascent: f64,
    descent: f64,
}

/// Where a segment sits across its line.
#[derive(Clone, Debug, Default)]
pub(super) struct Placement {
    /// How far the segment's baseline is above the baseline of `group`.
    pub rise: f64,
    pub group: Group,
    /// The struts of the inline boxes around the segment.
    pub around: Option<Arc<[Extent]>>,
    /// For a box laid out as one object: its border-box top above its own baseline.
    pub top: Option<f64>,
    /// How far the text of such a box is above its baseline.
    pub lift: f64,
    /// The segment has no height of its own: the edge of an inline box or the place of an
    /// out-of-flow box.
    pub flat: bool,
    /// The text has emphasis marks (see `text_rules::Marks`).
    pub marks: Option<text_rules::Marks>,
}

/// The margin box of an atomic inline above and below its baseline.
fn margin_box(item: &InlineItem) -> (f64, f64) {
    let (ascent, descent) = border_box(item);
    (ascent + item.margin_top, descent + item.margin_bottom)
}

/// The border box of an atomic inline above and below its baseline.
pub(super) fn border_box(item: &InlineItem) -> (f64, f64) {
    if let (Some((_, height)), Some(replaced)) = (item.intrinsic, item.replaced) {
        let height = item
            .border_box_height
            .unwrap_or(height + item.vertical_extras);
        let below = replaced.baseline.below(height, item.margin_bottom);
        return (height - below, below);
    }
    (
        item.vertical_start + item.inline_content_ascent,
        item.vertical_end + item.inline_content_descent,
    )
}

/// Resolve the vertical alignment of every inline box and place the segments of `tokens` by
/// it. It is run again when an atomic box got a new size.
pub(super) fn resolve(items: &mut [InlineItem], tokens: &mut [InlineToken]) {
    let count = items.len();
    // A box is aligned by the bounds of everything in it that is aligned with it. Items are
    // in document order, so a nested box comes after the box around it.
    let mut bounds: Vec<(f64, f64)> = items
        .iter()
        .map(|item| {
            if item.atomic {
                margin_box(item)
            } else {
                item.strut
            }
        })
        .collect();
    let mut raised = vec![0.0; count];
    for index in (0..count).rev() {
        let (ascent, descent) = bounds[index];
        raised[index] = items[index].align.raise(ascent, descent);
        let parent = items[index].parent.filter(|parent| !items[*parent].atomic);
        if let Some(parent) = parent.filter(|_| items[index].align.edge().is_none()) {
            let up = raised[index];
            let outer = &mut bounds[parent];
            *outer = (outer.0.max(ascent + up), outer.1.max(descent - up));
        }
    }
    for index in 0..count {
        let parent = items[index].parent.filter(|parent| !items[*parent].atomic);
        let (rise, group) = match items[index].align.edge() {
            Some(edge) => (0.0, Some((index, edge))),
            None => parent.map_or((raised[index], None), |parent| {
                (items[parent].rise + raised[index], items[parent].group)
            }),
        };
        let outer = parent.and_then(|parent| items[parent].around.clone());
        let item = &mut items[index];
        (item.rise, item.group) = (rise, group);
        item.around = if item.atomic {
            outer
        } else {
            let own = Extent {
                group,
                ascent: item.strut.0 + rise,
                descent: item.strut.1 - rise,
            };
            Some(
                outer
                    .iter()
                    .flat_map(|outer| outer.iter().copied())
                    .chain([own])
                    .collect(),
            )
        };
    }
    for token in tokens {
        let atomic = token.atomic;
        if let (Some(replaced), Some(index)) = (&mut token.replaced, atomic) {
            replaced.align = items[index].align;
            replaced.parent_rise = items[index].rise - raised[index];
        }
        for segment in &mut token.segments {
            let Some(item) = atomic.or(segment.item).map(|index| &items[index]) else {
                continue;
            };
            segment.place.rise = item.rise;
            segment.place.group = item.group;
            segment.place.around.clone_from(&item.around);
        }
    }
}

/// Size the token of an atomic inline box and place it by its baseline.
pub(super) fn set_atomic_box(token: &mut InlineToken, item: &InlineItem, index: usize) {
    let (top, bottom) = border_box(item);
    let (ascent, descent) = margin_box(item);
    let height = top + bottom;
    let margin_height = (ascent + descent).max(0.0);
    for segment in &mut token.segments {
        if segment.item == Some(index) {
            segment.height = height;
        }
        segment.layout_ascent = ascent;
        segment.layout_descent = descent;
        segment.place.top = Some(top);
        segment.place.lift = item.text_lift;
        segment.place.marks = None;
    }
    token.line_height = margin_height;
}

/// The height and baseline of one line box.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct LineBox {
    pub ascent: f64,
    pub descent: f64,
    /// The baseline of each box on a line edge, from the top of the line.
    pub groups: Vec<(usize, f64)>,
}

/// CSS 2.1 §10.8: a line box covers the block's strut, every inline box on the line and its
/// contents. Boxes on a line edge are left out first; then the line grows to hold them.
pub(super) fn line_box(
    entries: &[InlineLineEntry],
    tokens: &[InlineToken],
    strut: InlineStrut,
) -> LineBox {
    let mut line = LineBox {
        ascent: strut.ascent,
        descent: strut.descent,
        groups: Vec::new(),
    };
    let mut edges: Vec<(usize, LineEdge, f64, f64)> = Vec::new();
    let mut add = |line: &mut LineBox, extent: Extent| match extent.group {
        None => {
            line.ascent = line.ascent.max(extent.ascent);
            line.descent = line.descent.max(extent.descent);
        }
        Some((item, edge)) => {
            if let Some(known) = edges.iter_mut().find(|known| known.0 == item) {
                known.2 = known.2.max(extent.ascent);
                known.3 = known.3.max(extent.descent);
            } else {
                edges.push((item, edge, extent.ascent, extent.descent));
            }
        }
    };
    let mut last_around: Option<&Arc<[Extent]>> = None;
    for index in entries.iter().filter_map(|entry| entry.token.or(entry.end)) {
        for segment in &tokens[index].segments {
            let place = &segment.place;
            if let Some(around) = &place.around
                && last_around.is_none_or(|last| !Arc::ptr_eq(last, around))
            {
                last_around = Some(around);
                around.iter().for_each(|extent| add(&mut line, *extent));
            }
            if place.flat {
                continue;
            }
            // An outside list marker raises the line, but its descent hangs out of it.
            let outside_marker = segment.list_marker && segment.width.abs() <= 0.001;
            let descent = if outside_marker {
                f64::NEG_INFINITY
            } else {
                segment.layout_descent - place.rise
            };
            add(
                &mut line,
                Extent {
                    group: place.group,
                    ascent: segment.layout_ascent + place.rise,
                    descent,
                },
            );
        }
    }
    // The tallest one decides on which side the line grows; the others then fit.
    let mut order: Vec<&(usize, LineEdge, f64, f64)> = edges.iter().collect();
    order.sort_by(|a, b| (b.2 + b.3).total_cmp(&(a.2 + a.3)));
    for (_, edge, ascent, descent) in order {
        let height = ascent + descent;
        match edge {
            LineEdge::Top => line.descent = line.descent.max(height - line.ascent),
            LineEdge::Bottom => line.ascent = line.ascent.max(height - line.descent),
        }
    }
    let height = line.ascent + line.descent;
    line.groups = edges
        .iter()
        .map(|(item, edge, ascent, descent)| {
            (
                *item,
                match edge {
                    LineEdge::Top => *ascent,
                    LineEdge::Bottom => height - descent,
                },
            )
        })
        .collect();
    line
}

/// The baseline of `segment` from the top of its line.
pub(super) fn segment_baseline(
    baseline: f64,
    groups: &[(usize, f64)],
    segment: &InlineSegment,
) -> f64 {
    baseline_in(baseline, groups, segment.place.group) - segment.place.rise
}

/// The baseline of `group` from the top of its line.
pub(super) fn baseline_in(baseline: f64, groups: &[(usize, f64)], group: Group) -> f64 {
    group
        .and_then(|(item, _)| groups.iter().find(|(known, _)| *known == item))
        .map_or(baseline, |(_, at)| *at)
}
