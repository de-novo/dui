//! The scroll position a still frame shows, and sticky boxes at that position.
//!
//! Layout positions stay the unscrolled ones. After layout every scroll container gets the
//! offset it starts at (`scrollOffset`) and every box that scrolling or sticky positioning
//! moves gets the total move (`scrollShift`). [`scrolled`] applies both, so painters and
//! readers see the frame a browser shows before any input.
//!
//! The initial offset follows Chrome 159:
//! - the first box in tree order with `initialScrollTarget: nearest` whose nearest scroll
//!   container is this one is aligned in the snapport by its `scrollSnapAlign`, `start` when
//!   the axis has `none` (CSS Scroll Snap 2 §scroll-initial-target). Its `scrollMargin`
//!   counts only when the container snaps on that axis;
//! - a target with `into-view` moves the content as little as it takes to show the box, or its
//!   start when it is larger than the snapport (SwiftUI `scrollPosition(id:)`, measured on
//!   macOS 26.5);
//! - without a target the content takes `initialScrollPosition`, `start start` in CSS;
//! - `initialScrollOffsetX` and `initialScrollOffsetY` say where the application has scrolled
//!   to. They are stronger than both, and the container does not snap away from there;
//! - the offset is clamped to the scrollable overflow, which ends at the margin box of the
//!   last in-flow child plus the end padding (CSS Overflow 3 §2.2);
//! - a container that snaps on an axis then moves to the nearest snap position
//!   (CSS Scroll Snap 1 §5.1): always for `mandatory`, and for `proximity` when that position
//!   is at most a third of the snapport away. Of two equally near positions the first in
//!   tree order wins.
//!
//! Sticky boxes are then placed at that offset; see [`sticky`].

use super::{
    output::{BoxNode, LayoutError, Size2},
    reasons::push_unresolved_once,
    style_values::keyword,
    tree_build::{builder::Builder, record::Record},
};
use crate::{
    containing_block::PositionedContainer,
    style::{ComputedStyle, LayoutEnvironment, value_length_px},
};
use dui_core::source_model as sm;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use taffy::prelude::{Display, FlexDirection, LengthPercentageAuto, Rect};

mod edge_fade;
mod edge_lines;
pub(in crate::engine) mod growing_boxes;
mod indicators;
mod page;
mod sticky;

pub use edge_fade::EdgeFade;
pub use indicators::{IndicatorRect, ScrollIndicator, ScrollIndicators};

/// An offset in CSS pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ScrollPosition {
    pub x: f64,
    pub y: f64,
}

impl ScrollPosition {
    fn nonzero(self) -> Option<Self> {
        (self.x.abs() > 1e-9 || self.y.abs() > 1e-9).then_some(self)
    }
}

/// Why a scroll container keeps its unscrolled horizontal position.
pub(super) const RTL_SCROLL_UNSUPPORTED: &str =
    "scroll: the initial horizontal offset of a right-to-left scroll container is not computed";
/// Why a reversed flex container keeps its unscrolled position: its content overflows
/// toward the start and needs negative offsets.
pub(super) const REVERSED_SCROLL_UNSUPPORTED: &str =
    "scroll: the initial offset of a reversed flex scroll container is not computed";
/// Why a scroll padding does not take part.
pub(super) const SCROLL_PADDING_UNKNOWN: &str =
    "scroll: a scroll padding could not be resolved against the scrollport";

/// Why a scroll container keeps the start of its content in sight.
pub(super) const SCROLL_OFFSET_UNKNOWN: &str =
    "scroll: an initial scroll offset could not be resolved against the scrollport";
/// Why an inline-level box takes no part in scrolling.
pub(super) const INLINE_SCROLL_UNSUPPORTED: &str = "scroll: snapping, initial targets and \
     sticky positioning of an inline-level box are not computed";
/// Why a sticky box in a part laid out on its own stays where it is.
pub(super) const NESTED_STICKY_UNSUPPORTED: &str =
    "position: sticky inside an inline-level box without a scroll container is not computed";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Align {
    None,
    Start,
    Center,
    End,
}

impl Align {
    fn of(word: &str) -> Self {
        match word {
            "start" => Self::Start,
            "center" => Self::Center,
            "end" => Self::End,
            _ => Self::None,
        }
    }
}

/// The overflow, thickness and insets of a scroll container's indicators.
fn indicator_style(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
) -> indicators::IndicatorStyle {
    use sm::StyleProperty as P;
    let bar = |property| matches!(keyword(values, property), Some("auto" | "scroll"));
    let inset = |property| {
        values
            .get(&property)
            .and_then(|value| value_length_px(value, env, font_size, 0.0))
            .unwrap_or(0.0)
    };
    let rtl = keyword(values, P::WritingDirection) == Some("rtl");
    let (left, right) = if rtl {
        (P::ScrollbarInsetEnd, P::ScrollbarInsetStart)
    } else {
        (P::ScrollbarInsetStart, P::ScrollbarInsetEnd)
    };
    indicators::IndicatorStyle {
        bars: [bar(P::OverflowY), bar(P::OverflowX)],
        always: [P::OverflowY, P::OverflowX].map(|axis| keyword(values, axis) == Some("scroll")),
        across: if super::scrollbar_layout::own_thickness(values, env, font_size).is_some() {
            indicators::Across::Whole
        } else if keyword(values, P::ScrollbarWidth) == Some("thin") {
            indicators::Across::Thin
        } else {
            indicators::Across::Auto
        },
        vertical_left: super::scrollbar_placement::Sides::of(values, rtl).vertical_left,
        rtl,
        insets: [
            inset(P::ScrollbarInsetTop),
            inset(right),
            inset(P::ScrollbarInsetBottom),
            inset(left),
        ],
    }
}

/// A scroll padding or a scroll offset, resolved against the scrollport size of its axis.
#[derive(Clone, Debug)]
struct Inset {
    value: Option<sm::StyleValue>,
    env: LayoutEnvironment,
    font_size: f64,
}

impl Inset {
    /// Negative results are used as zero (CSS Scroll Snap 1 §4.1).
    fn px(&self, basis: f64) -> Option<f64> {
        match &self.value {
            None => Some(0.0),
            Some(value) => {
                value_length_px(value, self.env, self.font_size, basis).map(|px| px.max(0.0))
            }
        }
    }
}

/// How an initial scroll target comes into sight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    /// At the edge its `scrollSnapAlign` names.
    Aligned,
    /// Moved no further than it takes.
    IntoView,
}

impl Target {
    fn of(value: Option<&str>) -> Option<Self> {
        match value {
            Some("nearest") => Some(Self::Aligned),
            Some("into-view") => Some(Self::IntoView),
            _ => None,
        }
    }
}

/// The scroll styles of one element. Only elements with one of them keep it.
#[derive(Clone, Debug)]
pub(super) struct ScrollStyle {
    container: bool,
    /// Snapping per axis: `Some(true)` for `mandatory`.
    snap_x: Option<bool>,
    snap_y: Option<bool>,
    align_block: Align,
    align_inline: Align,
    target: Option<Target>,
    start_x: Align,
    start_y: Align,
    /// Where the application has scrolled to, from the left and from the top.
    placed: [Option<Inset>; 2],
    /// Top, right, bottom, left.
    padding: [Inset; 4],
    margin: [f64; 4],
    rtl: bool,
    /// Whether the overflow on some axis is not `visible`, `clip` included.
    clips: bool,
    /// Whether `scrollSnapType` names an axis, also on a box that is no container.
    snap_type: bool,
    indicators: indicators::IndicatorStyle,
    edge_lines: edge_lines::EdgeLines,
    /// The fade toward the edges the content can scroll past (`scrollEdgeEffect`).
    fade: Option<edge_fade::Fade>,
}

impl ScrollStyle {
    /// Whether the overflow on some axis is not `visible`.
    pub(super) fn clips(&self) -> bool {
        self.clips
    }

    pub(super) fn of(
        style: &ComputedStyle,
        env: LayoutEnvironment,
        font_size: f64,
    ) -> Option<Box<Self>> {
        use sm::StyleProperty as P;
        let values = &style.values;
        let scrolls = |property| {
            matches!(
                keyword(values, property),
                Some("auto" | "scroll" | "hidden")
            )
        };
        let container = scrolls(P::OverflowX) || scrolls(P::OverflowY);
        let (axis, strictness) = keyword(values, P::ScrollSnapType)
            .and_then(|value| value.split_once(' '))
            .unwrap_or(("none", "none"));
        let mandatory = strictness == "mandatory";
        let snap = |on: bool| (container && on).then_some(mandatory);
        let (block, inline) = keyword(values, P::ScrollSnapAlign)
            .and_then(|value| value.split_once(' '))
            .unwrap_or(("none", "none"));
        let target = Target::of(keyword(values, P::InitialScrollTarget));
        let (start_x, start_y) = keyword(values, P::InitialScrollPosition)
            .and_then(|value| value.split_once(' '))
            .unwrap_or(("start", "start"));
        let placed = [P::InitialScrollOffsetX, P::InitialScrollOffsetY].map(|property| {
            let value = values.get(&property).cloned();
            (value.is_some() && keyword(values, property) != Some("auto")).then_some(Inset {
                value,
                env,
                font_size,
            })
        });
        let padding = [
            P::ScrollPaddingTop,
            P::ScrollPaddingRight,
            P::ScrollPaddingBottom,
            P::ScrollPaddingLeft,
        ]
        .map(|property| Inset {
            value: values.get(&property).cloned(),
            env,
            font_size,
        });
        let margin = [
            P::ScrollMarginTop,
            P::ScrollMarginRight,
            P::ScrollMarginBottom,
            P::ScrollMarginLeft,
        ]
        .map(|property| {
            values
                .get(&property)
                .and_then(|value| value_length_px(value, env, font_size, 0.0))
                .unwrap_or(0.0)
        });
        let aligned = block != "none" || inline != "none";
        let margined = margin.iter().any(|edge| *edge != 0.0);
        let clips = container
            || keyword(values, P::OverflowX) == Some("clip")
            || keyword(values, P::OverflowY) == Some("clip");
        let snap_type = axis != "none";
        let fade = edge_fade::style(style, env, font_size).filter(|_| container);
        if !clips && !aligned && target.is_none() && !margined && !snap_type && fade.is_none() {
            return None;
        }
        Some(Box::new(Self {
            container,
            snap_x: snap(matches!(axis, "x" | "inline" | "both")),
            snap_y: snap(matches!(axis, "y" | "block" | "both")),
            align_block: Align::of(block),
            align_inline: Align::of(inline),
            target,
            start_x: Align::of(start_x),
            start_y: Align::of(start_y),
            placed,
            padding,
            margin,
            rtl: keyword(values, P::WritingDirection) == Some("rtl"),
            clips,
            snap_type,
            indicators: indicator_style(values, env, font_size),
            edge_lines: edge_lines::style(values),
            fade,
        }))
    }
}

/// One box of the tree, in tree order, with what the pass needs of its record.
struct Flat<'a> {
    node: &'a BoxNode,
    parent: Option<usize>,
    /// Whether the box has a record of this layout. Boxes of parts laid out on their own,
    /// such as the contents of an inline-block, keep what their own layout gave them.
    recorded: bool,
    position: Option<&'a str>,
    contains: PositionedContainer,
    top_layer: bool,
    display: Option<&'a str>,
    scroll: Option<&'a ScrollStyle>,
    /// Whether the box is a scroll container; see [`containers`].
    container: bool,
    /// A reversed flex direction, horizontal and vertical.
    reversed: (bool, bool),
    margin: Rect<f64>,
    inset: Option<Rect<LengthPercentageAuto>>,
}

#[derive(Clone, Copy, Default)]
struct Area {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Area {
    fn of(node: &BoxNode) -> Self {
        Self {
            left: node.x,
            top: node.y,
            right: node.x + node.width,
            bottom: node.y + node.height,
        }
    }

    /// The padding box, without scrollbar gutters.
    fn scrollport(node: &BoxNode) -> Self {
        Self {
            left: node.x + node.border.left + node.scrollbar.left,
            top: node.y + node.border.top + node.scrollbar.top,
            right: node.x + node.width - node.border.right - node.scrollbar.right,
            bottom: node.y + node.height - node.border.bottom - node.scrollbar.bottom,
        }
    }
}

fn flatten<'a>(
    node: &'a BoxNode,
    parent: Option<usize>,
    records: &BTreeMap<&str, &'a Record>,
    builder: &Builder<'_>,
    out: &mut Vec<Flat<'a>>,
) {
    let record = records.get(node.id.as_str()).copied();
    let layout = record.and_then(|record| builder.tree.layout(record.taffy).ok());
    let style = record.and_then(|record| builder.tree.style(record.taffy).ok());
    let position = record.and_then(|record| record.position.as_deref());
    let inset = (position == Some("sticky"))
        .then_some(style)
        .flatten()
        .map(|style| style.inset);
    let reversed =
        style
            .filter(|style| style.display == Display::Flex)
            .map_or((false, false), |style| {
                (
                    style.flex_direction == FlexDirection::RowReverse,
                    style.flex_direction == FlexDirection::ColumnReverse,
                )
            });
    let scroll = record.and_then(|record| record.scroll.as_deref());
    let index = out.len();
    out.push(Flat {
        node,
        parent,
        recorded: record.is_some(),
        position,
        contains: node.contains_positioned,
        top_layer: record.is_some_and(|record| record.top_layer),
        display: record.and_then(|record| record.display.as_deref()),
        scroll,
        container: scroll.is_some_and(|scroll| scroll.container),
        reversed,
        margin: layout.map_or(
            Rect {
                left: 0.0,
                right: 0.0,
                top: 0.0,
                bottom: 0.0,
            },
            |layout| Rect {
                left: f64::from(layout.margin.left),
                right: f64::from(layout.margin.right),
                top: f64::from(layout.margin.top),
                bottom: f64::from(layout.margin.bottom),
            },
        ),
        inset,
    });
    for child in &node.children {
        flatten(child, Some(index), records, builder, out);
    }
}

/// The box whose content the box moves with: its parent, or for an absolutely positioned
/// or fixed box the box that contains it. `None` is the viewport, which also holds a box in
/// the top layer and every box whose containing block lies outside a top-layer box above it
/// (CSS Position 4 §4).
fn containing(flat: &[Flat<'_>], index: usize) -> Option<usize> {
    if flat[index].top_layer {
        return None;
    }
    let wanted: fn(PositionedContainer) -> bool = match flat[index].position {
        Some("absolute") => |contains| contains.absolute,
        Some("fixed") => |contains| contains.fixed,
        _ => return flat[index].parent,
    };
    let mut current = flat[index].parent;
    while let Some(candidate) = current {
        if wanted(flat[candidate].contains) {
            return Some(candidate);
        }
        if flat[candidate].top_layer {
            return None;
        }
        current = flat[candidate].parent;
    }
    None
}

/// CSS Overflow 3 §3.3: the overflow of the root element applies to the viewport, and so
/// does the body's when the root's is `visible`. Chrome 159 makes body a scroll container
/// of its own only when html's overflow is not `visible` (`clip` too).
fn containers(flat: &mut [Flat<'_>]) {
    let Some(root) = flat.first() else {
        return;
    };
    if root.parent.is_some() || root.node.tag.as_deref() != Some("html") {
        return;
    }
    let root_clips = root.scroll.is_some_and(|scroll| scroll.clips);
    flat[0].container = false;
    for item in flat.iter_mut().skip(1) {
        if item.parent == Some(0) && item.node.tag.as_deref() == Some("body") {
            item.container = item.container && root_clips;
        }
    }
}

fn is_container(flat: &Flat<'_>) -> bool {
    flat.container
}

/// The nearest scroll container whose content the box is part of.
fn scroller(flat: &[Flat<'_>], cb: &[Option<usize>], index: usize) -> Option<usize> {
    let mut current = cb[index];
    while let Some(candidate) = current {
        if is_container(&flat[candidate]) {
            return Some(candidate);
        }
        current = cb[candidate];
    }
    None
}

/// Where scrolling places `area` against the snapport on one axis.
fn aligned(align: Align, start: f64, end: f64, port_start: f64, port_end: f64) -> f64 {
    match align {
        Align::None | Align::Start => start - port_start,
        Align::End => end - port_end,
        Align::Center => (start + end) / 2.0 - (port_start + port_end) / 2.0,
    }
}

#[derive(Clone, Copy)]
struct Axis {
    vertical: bool,
}

impl Axis {
    fn span(&self, area: Area) -> (f64, f64) {
        if self.vertical {
            (area.top, area.bottom)
        } else {
            (area.left, area.right)
        }
    }

    fn snap(&self, scroll: &ScrollStyle) -> Option<bool> {
        if self.vertical {
            scroll.snap_y
        } else {
            scroll.snap_x
        }
    }

    /// The alignment of a snap area: the block axis is vertical in horizontal writing.
    fn align(&self, scroll: &ScrollStyle) -> Align {
        if self.vertical {
            scroll.align_block
        } else {
            scroll.align_inline
        }
    }

    fn start(&self, scroll: &ScrollStyle) -> Align {
        if self.vertical {
            scroll.start_y
        } else {
            scroll.start_x
        }
    }

    fn placed(self, scroll: &ScrollStyle) -> Option<&Inset> {
        scroll.placed[usize::from(self.vertical)].as_ref()
    }
}

/// The snap area of a box: its border box grown by its scroll margins.
fn snap_area(flat: &Flat<'_>, with_margin: bool) -> Area {
    let mut area = Area::of(flat.node);
    if with_margin && let Some(scroll) = flat.scroll {
        area.top -= scroll.margin[0];
        area.right += scroll.margin[1];
        area.bottom += scroll.margin[2];
        area.left -= scroll.margin[3];
    }
    area
}

/// What one scroll container starts at.
#[derive(Clone, Copy, Default)]
struct Start {
    offset: ScrollPosition,
    /// The scrollable overflow, in layout coordinates.
    extent: Area,
    /// How far the content can be scrolled; none on a box that is no scroll container.
    range: Option<ScrollPosition>,
}

/// The initial offset of the scroll container `at` and its scrollable overflow.
fn initial_offset(
    flat: &[Flat<'_>],
    cb: &[Option<usize>],
    at: usize,
    unresolved: &mut Vec<String>,
) -> Start {
    let Some(scroll) = flat[at].scroll else {
        return Start::default();
    };
    let port = Area::scrollport(flat[at].node);
    let contents: Vec<usize> = (at + 1..flat.len())
        .filter(|index| scroller(flat, cb, *index) == Some(at))
        .collect();
    let view = Snapport {
        port,
        snapport: snapport(scroll, port, unresolved),
        extent: scrollable_extent(flat, at, &contents, port),
    };
    let target = contents.iter().copied().find(|index| {
        flat[*index]
            .scroll
            .is_some_and(|scroll| scroll.target.is_some())
    });
    let mut offset = ScrollPosition::default();
    for axis in [Axis { vertical: false }, Axis { vertical: true }] {
        let Some(value) = axis_offset(flat, at, &contents, target, axis, &view, unresolved) else {
            continue;
        };
        if axis.vertical {
            offset.y = value;
        } else {
            offset.x = value;
        }
    }
    let range = |axis: Axis| scroll_limit(axis, view.extent, port);
    Start {
        offset,
        extent: view.extent,
        range: Some(ScrollPosition {
            x: range(Axis { vertical: false }),
            y: range(Axis { vertical: true }),
        }),
    }
}

/// How far the overflow `extent` can be scrolled past the end of the scrollport `port`.
fn scroll_limit(axis: Axis, extent: Area, port: Area) -> f64 {
    (axis.span(extent).1 - axis.span(port).1).max(0.0)
}

/// The areas a scroll container aligns and snaps in.
struct Snapport {
    port: Area,
    /// The scrollport less the scroll padding.
    snapport: Area,
    extent: Area,
}

/// CSS Overflow 3 §2.2: the scrollport grown by the boxes it scrolls; in-flow children add
/// their margins and the end padding. The overflow of right-to-left content is on its left.
fn scrollable_extent(flat: &[Flat<'_>], at: usize, contents: &[usize], port: Area) -> Area {
    let node = flat[at].node;
    let rtl = flat[at].scroll.is_some_and(|scroll| scroll.rtl);
    let mut extent = port;
    for &index in contents {
        let item = &flat[index];
        let mut area = Area::of(item.node);
        let in_flow =
            item.parent == Some(at) && !matches!(item.position, Some("absolute" | "fixed"));
        if in_flow {
            area.right += item.margin.right + node.padding.right;
            area.left -= item.margin.left + node.padding.left;
            area.bottom += item.margin.bottom + node.padding.bottom;
        }
        if rtl {
            extent.left = extent.left.min(area.left);
        } else {
            extent.right = extent.right.max(area.right);
        }
        extent.bottom = extent.bottom.max(area.bottom);
    }
    extent
}

/// CSS Scroll Snap 1 §4.1: the scrollport less `scrollPadding*`. Padding that cannot be
/// resolved counts as zero and is reported.
fn snapport(scroll: &ScrollStyle, port: Area, unresolved: &mut Vec<String>) -> Area {
    let size = (port.right - port.left, port.bottom - port.top);
    let padding = [size.1, size.0, size.1, size.0]
        .iter()
        .zip(&scroll.padding)
        .map(|(basis, inset)| inset.px(*basis))
        .collect::<Option<Vec<f64>>>()
        .unwrap_or_else(|| {
            unresolved.push(SCROLL_PADDING_UNKNOWN.to_owned());
            vec![0.0; 4]
        });
    Area {
        left: port.left + padding[3],
        top: port.top + padding[0],
        right: port.right - padding[1],
        bottom: port.bottom - padding[2],
    }
}

/// The initial offset on one axis, or `None` where it is not computed and stays zero.
fn axis_offset(
    flat: &[Flat<'_>],
    at: usize,
    contents: &[usize],
    target: Option<usize>,
    axis: Axis,
    view: &Snapport,
    unresolved: &mut Vec<String>,
) -> Option<f64> {
    let scroll = flat[at].scroll?;
    let placed = axis.placed(scroll);
    let moved = target.is_some()
        || placed.is_some()
        || axis.snap(scroll).is_some()
        || !matches!(axis.start(scroll), Align::None | Align::Start);
    if !axis.vertical && scroll.rtl {
        if target.is_some() || placed.is_some() || scroll.snap_x.is_some() {
            unresolved.push(RTL_SCROLL_UNSUPPORTED.to_owned());
        }
        return None;
    }
    let reversed = if axis.vertical {
        flat[at].reversed.1
    } else {
        flat[at].reversed.0
    };
    if reversed {
        if moved
            && !unresolved
                .iter()
                .any(|known| known == REVERSED_SCROLL_UNSUPPORTED)
        {
            unresolved.push(REVERSED_SCROLL_UNSUPPORTED.to_owned());
        }
        return None;
    }
    let (port_start, port_end) = axis.span(view.snapport);
    let limit = scroll_limit(axis, view.extent, view.port);
    if let Some(placed) = placed {
        let (start, end) = axis.span(view.port);
        let value = placed.px(end - start);
        if value.is_none() {
            unresolved.push(SCROLL_OFFSET_UNKNOWN.to_owned());
        }
        return value.map(|value| value.min(limit));
    }
    let snaps = axis.snap(scroll);
    let value = match target {
        Some(index) => {
            let item = &flat[index];
            let (start, end) = axis.span(snap_area(item, snaps.is_some()));
            match item.scroll {
                Some(own) if own.target == Some(Target::IntoView) => {
                    (start - port_start).min(end - port_end)
                }
                own => {
                    let align = own.map_or(Align::Start, |own| axis.align(own));
                    aligned(align, start, end, port_start, port_end)
                }
            }
        }
        None => match axis.start(scroll) {
            Align::None | Align::Start => 0.0,
            Align::Center => limit / 2.0,
            Align::End => limit,
        },
    }
    .clamp(0.0, limit);
    Some(match snaps {
        Some(mandatory) => {
            let nearest = nearest_snap(flat, contents, axis, (port_start, port_end), value, limit);
            match nearest {
                Some(best)
                    if mandatory || (best - value).abs() <= (port_end - port_start) / 3.0 =>
                {
                    best
                }
                Some(_) | None => value,
            }
        }
        None => value,
    })
}

/// The snap position nearest to `value`; of two equally near the first in tree order.
fn nearest_snap(
    flat: &[Flat<'_>],
    contents: &[usize],
    axis: Axis,
    (port_start, port_end): (f64, f64),
    value: f64,
    limit: f64,
) -> Option<f64> {
    let mut nearest: Option<f64> = None;
    for &index in contents {
        let Some(own) = flat[index].scroll else {
            continue;
        };
        let align = axis.align(own);
        if align == Align::None {
            continue;
        }
        let (start, end) = axis.span(snap_area(&flat[index], true));
        // CSS Scroll Snap 1 §6.2: an area larger than the snapport snaps at every offset
        // where it covers the snapport.
        let candidate = if end - start >= port_end - port_start {
            value.clamp(start - port_start, end - port_end)
        } else {
            aligned(align, start, end, port_start, port_end)
        }
        .clamp(0.0, limit);
        if nearest.is_none_or(|best| (candidate - value).abs() < (best - value).abs()) {
            nearest = Some(candidate);
        }
    }
    nearest
}

/// Give scroll containers their initial offset and every moved box its shift. `scrolled_to` is
/// where the page is, or `None` for a layout of only a part of the document, such as the
/// contents of an inline-block.
pub(super) fn apply(
    builder: &Builder<'_>,
    root: &mut BoxNode,
    viewport: Size2,
    scrolled_to: Option<ScrollPosition>,
) -> Result<(), LayoutError> {
    let records: BTreeMap<&str, &Record> = builder
        .records
        .iter()
        .rev()
        .map(|record| (record.model_id.as_str(), record))
        .collect();
    let mut flat = Vec::new();
    flatten(root, None, &records, builder, &mut flat);
    let sticky = flat.iter().any(|item| item.position == Some("sticky"));
    let wanted = scrolled_to.unwrap_or_default();
    if !sticky && wanted.nonzero().is_none() && !flat.iter().any(|item| item.scroll.is_some()) {
        return Ok(());
    }
    containers(&mut flat);
    let cb: Vec<Option<usize>> = (0..flat.len())
        .map(|index| containing(&flat, index))
        .collect();
    let mut reasons: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let starts = starts(&flat, &cb, &mut reasons);
    let page = page::Page::of(&flat, &cb, viewport, wanted);
    if scrolled_to.is_some() {
        page::report(&flat, &cb, &mut reasons);
    }
    let frame = sticky::Frame {
        flat: &flat,
        cb: &cb,
        starts: &starts,
        viewport,
        page: &page,
        nested: scrolled_to.is_none(),
    };
    let sticks = frame.sticks(&mut reasons);
    let offsets: Vec<ScrollPosition> = starts.iter().map(|start| start.offset).collect();
    let shown: Vec<Option<ScrollIndicators>> = flat
        .iter()
        .zip(&starts)
        .map(|(item, start)| {
            let style = item.scroll.filter(|_| is_container(item))?.indicators;
            indicators::of(item.node, style, start.offset, start.extent)
        })
        .collect();
    let mut edge_lines: Vec<Vec<IndicatorRect>> = flat
        .iter()
        .zip(&starts)
        .map(|(item, start)| {
            item.scroll
                .filter(|_| is_container(item))
                .map_or_else(Vec::new, |scroll| {
                    edge_lines::of(item.node, scroll.edge_lines, start.offset, start.extent)
                })
        })
        .collect();
    let mut fades = fades(&flat, &starts, &mut reasons);
    // Tree order visits a containing block before the boxes it contains.
    let mut shifts = vec![ScrollPosition::default(); flat.len()];
    for index in 0..flat.len() {
        let (carried, moved) = cb[index].map_or_else(
            || (ScrollPosition::default(), page.at(index)),
            |at| (shifts[at], offsets[at]),
        );
        let base = ScrollPosition {
            x: carried.x - moved.x,
            y: carried.y - moved.y,
        };
        shifts[index] = ScrollPosition {
            x: base.x + sticks[index].x,
            y: base.y + sticks[index].y,
        };
    }
    let recorded: Vec<bool> = flat.iter().map(|item| item.recorded).collect();
    let mut next = 0;
    write(
        root,
        &mut next,
        &mut Moves {
            offsets: &offsets,
            starts: &starts,
            shifts: &shifts,
            recorded: &recorded,
            indicators: &shown,
            fades: &mut fades,
            edge_lines: &mut edge_lines,
        },
        &mut reasons,
    );
    Ok(())
}

/// The start of every scroll container; other boxes get the default.
fn starts(
    flat: &[Flat<'_>],
    cb: &[Option<usize>],
    reasons: &mut BTreeMap<usize, Vec<String>>,
) -> Vec<Start> {
    (0..flat.len())
        .map(|index| {
            if !is_container(&flat[index]) {
                return Start::default();
            }
            let mut unresolved = Vec::new();
            let start = initial_offset(flat, cb, index, &mut unresolved);
            if !unresolved.is_empty() {
                reasons.insert(index, unresolved);
            }
            start
        })
        .collect()
}

struct Moves<'a> {
    offsets: &'a [ScrollPosition],
    starts: &'a [Start],
    shifts: &'a [ScrollPosition],
    recorded: &'a [bool],
    indicators: &'a [Option<ScrollIndicators>],
    fades: &'a mut [Option<Box<EdgeFade>>],
    edge_lines: &'a mut [Vec<IndicatorRect>],
}

/// The edge fade of every scroll container that asks for one.
fn fades(
    flat: &[Flat<'_>],
    starts: &[Start],
    reasons: &mut BTreeMap<usize, Vec<String>>,
) -> Vec<Option<Box<EdgeFade>>> {
    (0..flat.len())
        .map(|index| {
            let item = &flat[index];
            match item.scroll.and_then(|scroll| scroll.fade) {
                Some(_) if !is_container(item) => None,
                Some(edge_fade::Fade::Soft(length)) => {
                    let start = &starts[index];
                    edge_fade::of(item, length, start.offset, start.extent).map(Box::new)
                }
                Some(edge_fade::Fade::Reported(reason)) => {
                    reasons.entry(index).or_default().push(reason.to_owned());
                    None
                }
                None => None,
            }
        })
        .collect()
}

/// A box without a record of this layout keeps its own layout's offset and adds this
/// layout's shift to its own.
fn write(
    node: &mut BoxNode,
    next: &mut usize,
    moves: &mut Moves<'_>,
    reasons: &mut BTreeMap<usize, Vec<String>>,
) {
    let index = *next;
    *next += 1;
    let shift = moves.shifts[index];
    if moves.recorded[index] {
        node.scroll_offset = moves.offsets[index].nonzero();
        node.scroll_range = moves.starts[index].range;
        node.scroll_shift = shift.nonzero();
        node.scroll_indicators = moves.indicators[index].map(Box::new);
        node.edge_fade = moves.fades[index].take();
        node.scroll_edge_lines = std::mem::take(&mut moves.edge_lines[index]);
    } else {
        let own = node.scroll_shift.unwrap_or_default();
        node.scroll_shift = ScrollPosition {
            x: own.x + shift.x,
            y: own.y + shift.y,
        }
        .nonzero();
    }
    if let Some(found) = reasons.remove(&index) {
        for reason in found {
            push_unresolved_once(&mut node.unresolved, &reason);
        }
    }
    for child in &mut node.children {
        write(child, next, moves, reasons);
    }
}

/// The tree as a still frame shows it: every box moved by its `scrollShift`, and the inline
/// content of every scroll container moved by its `scrollOffset`.
pub fn scrolled(root: &BoxNode) -> BoxNode {
    let mut out = root.clone();
    project(&mut out);
    out
}

fn project(node: &mut BoxNode) {
    if let Some(shift) = node.scroll_shift {
        node.x += shift.x;
        node.y += shift.y;
    }
    if let Some(offset) = node.scroll_offset {
        for line in &mut node.text_lines {
            line.x -= offset.x;
            line.y -= offset.y;
            line.baseline -= offset.y;
            if let Some(marker) = &mut line.marker_symbol {
                marker.x -= offset.x;
                marker.y -= offset.y;
            }
        }
        for ellipsis in node
            .inline_ellipses
            .iter_mut()
            .chain(node.block_ellipsis.as_deref_mut())
        {
            ellipsis.x -= offset.x;
            ellipsis.y -= offset.y;
            ellipsis.baseline -= offset.y;
        }
    }
    for child in &mut node.children {
        project(child);
    }
}
