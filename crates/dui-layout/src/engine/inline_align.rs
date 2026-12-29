//! `vertical-align` of inline boxes, and the height and baseline of the line boxes that hold
//! them (CSS 2.1 §10.8, CSS Inline 3 §3).

use super::{
    inline::{
        items::{InlineItem, InlineLineEntry, InlineSegment, InlineToken},
        line_box::InlineStrut,
    },
    ruby,
    style_values::{keyword, vertical_align_length_offset},
    text_rules::{self, Share},
    text_style::{specified_font_size_of, text_style},
};
use crate::{
    measure::{TextMeasurer, TextStyle},
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;
use std::sync::Arc;

/// Where in the line box a box with `vertical-align: top` or `bottom` sits, or one in the
/// middle of the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LineEdge {
    Top,
    Middle,
    Bottom,
}

/// How a box is aligned with its parent inline box, with the parent's font already resolved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Align {
    /// The box's baseline is this far above the parent's baseline.
    Raised(f64),
    /// The same, for `sub` and `super`: the distance follows the parent's font size, plus
    /// `SCRIPT_GAP` in the same direction.
    Script(f64),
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

const SCRIPT_GAP: f64 = 1.0;

/// Chrome lays lines out in units of 1/64 px and rounds a baseline shift down to them.
pub(super) fn layout_unit(value: f64) -> f64 {
    (value * 64.0).floor() / 64.0
}

/// How far `super` raises a box over the baseline of its parent, or `sub` lowers it, at this
/// font size of the parent. CSS leaves the amount to the user agent; these are Chrome's.
pub(super) fn script_raise(raised: bool, size: f64) -> f64 {
    if raised {
        layout_unit(size / 3.0 + SCRIPT_GAP)
    } else {
        -layout_unit(size / 5.0 + SCRIPT_GAP)
    }
}

impl Align {
    /// The alignment of a box with `style` inside a box with `parent`; `lineless` for an
    /// atomic box without lines of its own, whose central baseline is its middle. An
    /// unproven length returns its reason.
    pub fn of(
        (style, env): (&ComputedStyle, LayoutEnvironment),
        (parent, parent_env): (&ComputedStyle, LayoutEnvironment),
        lineless: bool,
        measurer: &mut dyn TextMeasurer,
    ) -> (Self, Option<String>) {
        let property = sm::StyleProperty::VerticalAlign;
        let font = TextStyle {
            line_height: None,
            ..text_style(parent, parent_env)
        };
        let own = (!lineless).then(|| TextStyle {
            line_height: None,
            ..text_style(style, env)
        });
        let Some(value) = keyword(&style.values, property) else {
            let font_size = specified_font_size_of(style, env, env.root_font_size);
            return match vertical_align_length_offset(style, env, font_size) {
                Ok(offset) => (
                    Self::Raised(offset).on_central(&font, own.as_ref(), measurer),
                    None,
                ),
                Err(reason) => (Self::default(), Some(format!("verticalAlign: {reason}"))),
            };
        };
        let size = font.font.size.max(0.0);
        let align = match value {
            "sub" | "super" => Self::Script(script_raise(value == "super", size)),
            "middle" => {
                // CSS Values 4 §6.1.1: a font without a known x-height uses 0.5em.
                let x_height = measurer.font_metrics(&font).x_height.unwrap_or(size / 2.0);
                Self::Middle((x_height / 2.0 * 64.0).round() / 64.0)
            }
            // The middle of the box on the baseline itself.
            "baseline-middle" => Self::Middle(0.0),
            // The middle of the box at the middle of the parent's ascent and descent.
            "text-middle" => {
                let (ascent, descent) = content_area(&font, measurer);
                Self::Middle((ascent - descent) / 2.0)
            }
            "text-top" => Self::TextTop(content_area(&font, measurer).0),
            "text-bottom" => Self::TextBottom(content_area(&font, measurer).1),
            "top" => Self::Line(LineEdge::Top),
            "line-middle" => Self::Line(LineEdge::Middle),
            "bottom" => Self::Line(LineEdge::Bottom),
            _ => Self::default().on_central(&font, own.as_ref(), measurer),
        };
        (align, None)
    }

    /// The alignment in a line that aligns on the central baseline (CSS Inline 3 §4.2): a
    /// box raised from the parent's baseline is raised from the parent's central baseline,
    /// the middle of the rounded ascent and descent of its font, and its own central
    /// baseline meets it there: the middle of its own font's, or of an atomic box without
    /// lines (`own` is `None`) the middle of the box.
    fn on_central(
        self,
        parent: &TextStyle,
        own: Option<&TextStyle>,
        measurer: &mut dyn TextMeasurer,
    ) -> Self {
        match self {
            Self::Raised(by) if measurer.central_baseline() => {
                let middle = |font: &TextStyle, measurer: &mut dyn TextMeasurer| {
                    let (ascent, descent) = content_area(font, measurer);
                    (ascent - descent) / 2.0
                };
                let central = middle(parent, measurer) + by;
                match own {
                    Some(own) => Self::Raised(central - middle(own, measurer)),
                    None => Self::Middle(central),
                }
            }
            Self::Raised(_)
            | Self::Script(_)
            | Self::Middle(_)
            | Self::TextTop(_)
            | Self::TextBottom(_)
            | Self::Line(_) => self,
        }
    }

    /// How far above the parent's baseline the baseline of a box with this ascent and
    /// descent is. A box on a line edge has no fixed distance.
    pub fn raise(self, ascent: f64, descent: f64) -> f64 {
        match self {
            Self::Raised(by) | Self::Script(by) => by,
            Self::Middle(middle) => middle - (ascent - descent) / 2.0,
            Self::TextTop(top) => top - ascent,
            Self::TextBottom(bottom) => descent - bottom,
            Self::Line(_) => 0.0,
        }
    }

    fn edge(self) -> Option<LineEdge> {
        match self {
            Self::Line(edge) => Some(edge),
            Self::Raised(_)
            | Self::Script(_)
            | Self::Middle(_)
            | Self::TextTop(_)
            | Self::TextBottom(_) => None,
        }
    }

    /// The alignment on a line whose text has `scale` times its size. Chrome keeps the
    /// x-height and the descent of the parent as they are.
    pub fn at(self, scale: f64) -> Self {
        match self {
            Self::Script(by) => {
                let gap = SCRIPT_GAP * by.signum();
                Self::Script((by - gap) * scale + gap)
            }
            Self::TextTop(top) => Self::TextTop(top * scale),
            Self::Raised(_) | Self::Middle(_) | Self::TextBottom(_) | Self::Line(_) => self,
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

/// The ascent and descent of the first available font as line layout uses them. A measurer
/// with no interface to raw font metrics gives those of a shaped space, or those it measures
/// one with. `font` has no line height.
///
/// The strut of a line and the text of a form control on it both take their metrics from here,
/// so that they stand on one baseline whatever the measurer can tell.
pub(super) fn first_font_extent(font: &TextStyle, measurer: &mut dyn TextMeasurer) -> (f64, f64) {
    measurer
        .first_available_font_metrics(font)
        .unwrap_or_else(|| shaped_space_extent(font, measurer))
}

fn shaped_space_extent(font: &TextStyle, measurer: &mut dyn TextMeasurer) -> (f64, f64) {
    measurer.shaped_font_metrics(" ", font).unwrap_or_else(|| {
        let probe = measurer.measure(" ", font, None);
        (probe.ascent, (probe.height - probe.ascent).max(0.0))
    })
}

/// The line height of one text as its style gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum LineHeight {
    #[default]
    Normal,
    Length(f64),
    /// A number times the font size.
    Times(f64),
}

/// The ascent and descent of the first available font of a text in whole pixels, and the
/// line height around them (CSS 2.1 §10.8.1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Leading {
    font: (f64, f64),
    line_height: LineHeight,
    share: Share,
    /// The ascent and descent with the leading.
    line: (f64, f64),
    /// How far under the baseline nothing else may be.
    under: f64,
}

impl Leading {
    /// The leading of `style`. `relative` is a line height given as a number.
    pub fn of(
        style: &TextStyle,
        relative: bool,
        share: Share,
        measurer: &mut dyn TextMeasurer,
    ) -> Self {
        let natural = TextStyle {
            line_height: None,
            ..style.clone()
        };
        let (ascent, descent) = first_font_extent(&natural, measurer);
        let font = match style.line_height {
            Some(_) => share.around((ascent, descent)),
            None => (ascent.round(), descent.round()),
        };
        let line = match style.line_height {
            Some(height) => text_rules::leading(font.0, font.1, height.max(0.0), share),
            None => shaped_space_extent(&natural, measurer),
        };
        Self::new(font, style.line_height, relative, share, line)
    }

    /// The leading of a run with these metrics and this ascent and descent on its line.
    pub fn new(
        font: (f64, f64),
        line_height: Option<f64>,
        relative: bool,
        share: Share,
        line: (f64, f64),
    ) -> Self {
        let line_height = line_height.map(|height| height.max(0.0));
        Self {
            font,
            line_height: match line_height {
                None => LineHeight::Normal,
                Some(height) if relative => LineHeight::Times(height),
                Some(height) => LineHeight::Length(height),
            },
            share,
            line,
            under: 0.0,
        }
    }

    /// Note how far under the baseline the text of a block reaches.
    pub fn with_reach(mut self, style: &TextStyle, measurer: &mut dyn TextMeasurer) -> Self {
        self.under = ruby::em_box(style, measurer).1;
        self
    }

    /// The ascent and descent an inline box adds to its line with no text in it: the strut of
    /// its own font and line height, on a line whose text has `scale` times its size.
    pub fn strut(self, scale: f64) -> (f64, f64) {
        match self.line_height {
            LineHeight::Normal => (self.line.0 * scale, self.line.1 * scale),
            LineHeight::Length(_) | LineHeight::Times(_) => self.text(scale),
        }
    }

    /// The ascent and descent of the text itself on such a line.
    pub fn text(self, scale: f64) -> (f64, f64) {
        if scale == 1.0 {
            return self.line;
        }
        let height = match self.line_height {
            LineHeight::Normal => (self.line.0 + self.line.1) * scale,
            LineHeight::Length(height) => height,
            LineHeight::Times(height) => height * scale,
        };
        let share = match self.line_height {
            LineHeight::Normal => Share::Half,
            LineHeight::Length(_) | LineHeight::Times(_) => self.share,
        };
        text_rules::leading(self.font.0 * scale, self.font.1 * scale, height, share)
    }

    /// The part of a line under everything in it.
    pub fn free_under(self) -> f64 {
        (self.line.1 - self.under).max(0.0)
    }

    /// The line height of the text style on such a line.
    pub fn line_height(self, scale: f64) -> Option<f64> {
        match self.line_height {
            LineHeight::Normal => None,
            LineHeight::Length(height) => Some(height),
            LineHeight::Times(height) => Some(height * scale),
        }
    }
}

/// Whether the line height of a style is a number, which follows the font size.
pub(super) fn relative_line_height(style: &ComputedStyle) -> bool {
    matches!(
        style.values.get(&sm::StyleProperty::LineHeight),
        Some(sm::StyleValue::Number { .. })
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
    /// Which edge of which inline box the segment is.
    pub side: Option<super::bidi::Side>,
    /// The text has emphasis marks (see `text_rules::Marks`).
    pub marks: Option<text_rules::Marks>,
    /// The font metrics and line height behind the segment's ascent and descent.
    pub leading: Leading,
}

/// The margin box of an atomic inline above and below its baseline.
pub(super) fn margin_box(item: &InlineItem) -> (f64, f64) {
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

/// What decides the place of an inline box across its line.
#[derive(Clone, Copy, Debug)]
pub(super) struct Aligned {
    /// The inline box around it. An atomic box has a layout of its own and is not one.
    pub parent: Option<usize>,
    pub align: Align,
    /// The strut of a plain box, or the margin box of an atomic one.
    pub size: (f64, f64),
    pub atomic: bool,
    pub annotation: bool,
}

/// The place of an inline box across its line.
#[derive(Clone, Debug)]
pub(super) struct Place {
    pub rise: f64,
    /// How far it is above the box around it.
    raised: f64,
    pub group: Group,
    pub around: Option<Arc<[Extent]>>,
}

/// Resolve the vertical alignment of inline boxes in document order.
pub(super) fn place(boxes: &[Aligned]) -> Vec<Place> {
    // A box is aligned by the bounds of everything in it that is aligned with it. A nested
    // box comes after the box around it.
    let mut bounds: Vec<(f64, f64)> = boxes.iter().map(|part| part.size).collect();
    let mut raised = vec![0.0; boxes.len()];
    for (index, part) in boxes.iter().enumerate().rev() {
        let (ascent, descent) = bounds[index];
        raised[index] = part.align.raise(ascent, descent);
        if let Some(parent) = part
            .parent
            .filter(|_| part.align.edge().is_none() && !part.annotation)
        {
            let up = raised[index];
            let outer = &mut bounds[parent];
            *outer = (outer.0.max(ascent + up), outer.1.max(descent - up));
        }
    }
    let mut places: Vec<Place> = Vec::with_capacity(boxes.len());
    for (index, part) in boxes.iter().enumerate() {
        let outer = part.parent.and_then(|parent| places.get(parent));
        let (rise, group) = match part.align.edge() {
            Some(edge) => (0.0, Some((index, edge))),
            None => outer.map_or((raised[index], None), |outer| {
                (outer.rise + raised[index], outer.group)
            }),
        };
        let outer = outer.and_then(|outer| outer.around.clone());
        let around = if part.annotation {
            // Annotations do not make their line higher on their own.
            None
        } else if part.atomic {
            outer
        } else {
            let own = Extent {
                group,
                ascent: part.size.0 + rise,
                descent: part.size.1 - rise,
            };
            Some(
                outer
                    .iter()
                    .flat_map(|outer| outer.iter().copied())
                    .chain([own])
                    .collect(),
            )
        };
        places.push(Place {
            rise,
            raised: raised[index],
            group,
            around,
        });
    }
    places
}

/// Resolve the vertical alignment of every inline box and place the segments of `tokens` by
/// it. It is run again when an atomic box got a new size.
pub(super) fn resolve(items: &mut [InlineItem], tokens: &mut [InlineToken]) {
    let boxes: Vec<Aligned> = items
        .iter()
        .map(|item| Aligned {
            parent: item.parent.filter(|parent| !items[*parent].atomic),
            align: item.align,
            size: if item.atomic {
                margin_box(item)
            } else {
                item.leading.strut(1.0)
            },
            atomic: item.atomic,
            annotation: item.annotation.is_some(),
        })
        .collect();
    let places = place(&boxes);
    for (item, place) in items.iter_mut().zip(&places) {
        (item.rise, item.group) = (place.rise, place.group);
        item.around.clone_from(&place.around);
    }
    super::text_fit::place_again(items, tokens);
    for token in tokens {
        let atomic = token.atomic;
        if let (Some(replaced), Some(index)) = (&mut token.replaced, atomic) {
            replaced.align = items[index].align;
            replaced.parent_rise = items[index].rise - places[index].raised;
        }
        for segment in &mut token.segments {
            let Some(item) = atomic.or(segment.item).map(|index| &items[index]) else {
                continue;
            };
            segment.place.rise = item.rise;
            segment.place.group = item.group;
            segment.place.around.clone_from(&item.around);
            if let Some(annotation) = item.annotation {
                segment.place.flat = true;
                segment.place.marks =
                    (!segment.text.is_empty()).then(|| annotation.marks(item.rise));
            }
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
            LineEdge::Middle => {
                let more = (height - line.ascent - line.descent).max(0.0) / 2.0;
                line.ascent += more;
                line.descent += more;
            }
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
                    LineEdge::Middle => (height - descent + ascent) / 2.0,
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
