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
//! - without a target the content takes `initialScrollPosition`, `start start` in CSS;
//! - the offset is clamped to the scrollable overflow, which ends at the margin box of the
//!   last in-flow child plus the end padding (CSS Overflow 3 §2.2);
//! - a container that snaps on an axis then moves to the nearest snap position
//!   (CSS Scroll Snap 1 §5.1): always for `mandatory`, and for `proximity` when that position
//!   is at most a third of the snapport away. Of two equally near positions the first in
//!   tree order wins.
//!
//! Sticky boxes are then kept inside the scrollport of their nearest scroll container, or the
//! viewport, by their insets, but not past their containing block (CSS Position 3 §3.4). The
//! containing block of a direct child of the scroll container is the scrollable overflow.

use super::*;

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

#[derive(Clone, Copy, Debug)]
enum Inset {
    Px(f64),
    Fraction(f64),
}

impl Inset {
    fn px(self, basis: f64) -> f64 {
        match self {
            Self::Px(px) => px,
            Self::Fraction(fraction) => fraction * basis,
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
    target: bool,
    start_x: Align,
    start_y: Align,
    /// Top, right, bottom, left.
    padding: [Inset; 4],
    margin: [f64; 4],
    rtl: bool,
}

impl ScrollStyle {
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
        let target = keyword(values, P::InitialScrollTarget) == Some("nearest");
        let (start_x, start_y) = keyword(values, P::InitialScrollPosition)
            .and_then(|value| value.split_once(' '))
            .unwrap_or(("start", "start"));
        let padding = [
            P::ScrollPaddingTop,
            P::ScrollPaddingRight,
            P::ScrollPaddingBottom,
            P::ScrollPaddingLeft,
        ]
        .map(|property| match values.get(&property) {
            Some(sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Percent,
            }) => Inset::Fraction(value / 100.0),
            Some(value) => Inset::Px(value_length_px(value, env, font_size, 0.0).unwrap_or(0.0)),
            None => Inset::Px(0.0),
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
        if !container && !aligned && !target && !margined {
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
            padding,
            margin,
            rtl: keyword(values, P::WritingDirection) == Some("rtl"),
        }))
    }
}

/// One box of the tree, in tree order, with what the pass needs of its record.
struct Flat<'a> {
    node: &'a BoxNode,
    parent: Option<usize>,
    position: Option<&'a str>,
    contains: PositionedContainer,
    scroll: Option<&'a ScrollStyle>,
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
    let position = record.and_then(|record| record.position.as_deref());
    let inset = (position == Some("sticky"))
        .then(|| record.and_then(|record| builder.tree.style(record.taffy).ok()))
        .flatten()
        .map(|style| style.inset);
    let index = out.len();
    out.push(Flat {
        node,
        parent,
        position,
        contains: node.contains_positioned,
        scroll: record.and_then(|record| record.scroll.as_deref()),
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
/// or fixed box the box that contains it. `None` is the viewport.
fn containing(flat: &[Flat<'_>], index: usize) -> Option<usize> {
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
        current = flat[candidate].parent;
    }
    None
}

fn is_container(flat: &Flat<'_>) -> bool {
    flat.scroll.is_some_and(|scroll| scroll.container)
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

/// The initial offset of the scroll container `at` and its scrollable overflow.
fn initial_offset(
    flat: &[Flat<'_>],
    cb: &[Option<usize>],
    at: usize,
) -> (ScrollPosition, Area, Vec<String>) {
    let mut unresolved = Vec::new();
    let Some(scroll) = flat[at].scroll else {
        return (ScrollPosition::default(), Area::default(), unresolved);
    };
    let node = flat[at].node;
    let port = Area::scrollport(node);
    let contents: Vec<usize> = (at + 1..flat.len())
        .filter(|index| scroller(flat, cb, *index) == Some(at))
        .collect();
    // CSS Overflow 3 §2.2: in-flow children add their margins and the end padding.
    let mut extent = port;
    for &index in &contents {
        let item = &flat[index];
        let mut area = Area::of(item.node);
        let in_flow =
            item.parent == Some(at) && !matches!(item.position, Some("absolute" | "fixed"));
        if in_flow {
            area.right += item.margin.right + node.padding.right;
            area.bottom += item.margin.bottom + node.padding.bottom;
        }
        extent.right = extent.right.max(area.right);
        extent.bottom = extent.bottom.max(area.bottom);
    }
    let size = (port.right - port.left, port.bottom - port.top);
    let padding = [
        scroll.padding[0].px(size.1),
        scroll.padding[1].px(size.0),
        scroll.padding[2].px(size.1),
        scroll.padding[3].px(size.0),
    ];
    let snapport = Area {
        left: port.left + padding[3],
        top: port.top + padding[0],
        right: port.right - padding[1],
        bottom: port.bottom - padding[2],
    };
    let target = contents
        .iter()
        .copied()
        .find(|index| flat[*index].scroll.is_some_and(|scroll| scroll.target));
    let mut offset = ScrollPosition::default();
    for axis in [Axis { vertical: false }, Axis { vertical: true }] {
        if !axis.vertical && scroll.rtl {
            if target.is_some() || scroll.snap_x.is_some() {
                unresolved.push(RTL_SCROLL_UNSUPPORTED.to_owned());
            }
            continue;
        }
        let (port_start, port_end) = axis.span(snapport);
        let limit = (axis.span(extent).1 - axis.span(port).1).max(0.0);
        let snaps = axis.snap(scroll);
        let mut value = match target {
            Some(index) => {
                let item = &flat[index];
                let (start, end) = axis.span(snap_area(item, snaps.is_some()));
                let align = item.scroll.map_or(Align::Start, |own| axis.align(own));
                aligned(align, start, end, port_start, port_end)
            }
            None => match axis.start(scroll) {
                Align::None | Align::Start => 0.0,
                Align::Center => limit / 2.0,
                Align::End => limit,
            },
        };
        value = value.clamp(0.0, limit);
        if let Some(mandatory) = snaps {
            let mut nearest: Option<f64> = None;
            for &index in &contents {
                let Some(own) = flat[index].scroll else {
                    continue;
                };
                let align = axis.align(own);
                if align == Align::None {
                    continue;
                }
                let (start, end) = axis.span(snap_area(&flat[index], true));
                let candidate = aligned(align, start, end, port_start, port_end).clamp(0.0, limit);
                if nearest.is_none_or(|best| (candidate - value).abs() < (best - value).abs()) {
                    nearest = Some(candidate);
                }
            }
            if let Some(best) = nearest
                && (mandatory || (best - value).abs() <= (port_end - port_start) / 3.0)
            {
                value = best;
            }
        }
        if axis.vertical {
            offset.y = value;
        } else {
            offset.x = value;
        }
    }
    (offset, extent, unresolved)
}

/// How far a sticky box moves on one axis: toward `start + near` or `end - far` of the view,
/// but not out of `[limit_start, limit_end]`.
fn stick(
    start: f64,
    end: f64,
    view: (f64, f64),
    near: Option<f64>,
    far: Option<f64>,
    limit: (f64, f64),
) -> f64 {
    let mut delta: f64 = 0.0;
    if let Some(far) = far
        && end > view.1 - far
    {
        delta = (view.1 - far - end).max(limit.0 - start).min(0.0);
    }
    if let Some(near) = near
        && start + delta < view.0 + near
    {
        delta = (view.0 + near - start).min(limit.1 - end).max(0.0);
    }
    delta
}

fn inset_px(value: LengthPercentageAuto, basis: f64) -> Option<f64> {
    use taffy::style::ExpandedLengthPercentageAuto as Lpa;
    match value.expand() {
        Lpa::Length(px) => Some(f64::from(px)),
        Lpa::Percent(fraction) => Some(f64::from(fraction) * basis),
        Lpa::Auto | Lpa::Calc(_) => None,
    }
}

/// Give scroll containers their initial offset and every moved box its shift.
pub(super) fn apply(
    builder: &Builder<'_>,
    root: &mut BoxNode,
    viewport: Size2,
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
    if !sticky && !flat.iter().any(|item| item.scroll.is_some()) {
        return Ok(());
    }
    let cb: Vec<Option<usize>> = (0..flat.len())
        .map(|index| containing(&flat, index))
        .collect();
    let mut offsets = vec![ScrollPosition::default(); flat.len()];
    let mut extents = vec![Area::default(); flat.len()];
    let mut reasons: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for index in 0..flat.len() {
        if is_container(&flat[index]) {
            let (offset, extent, unresolved) = initial_offset(&flat, &cb, index);
            offsets[index] = offset;
            extents[index] = extent;
            if !unresolved.is_empty() {
                reasons.insert(index, unresolved);
            }
        }
    }
    let mut sticks = vec![ScrollPosition::default(); flat.len()];
    for index in 0..flat.len() {
        let Some(inset) = flat[index].inset else {
            continue;
        };
        let Some(parent) = flat[index].parent else {
            continue;
        };
        let holder = scroller(&flat, &cb, index);
        let view = match holder {
            Some(at) => {
                let port = Area::scrollport(flat[at].node);
                Area {
                    left: port.left + offsets[at].x,
                    top: port.top + offsets[at].y,
                    right: port.right + offsets[at].x,
                    bottom: port.bottom + offsets[at].y,
                }
            }
            None => Area {
                left: 0.0,
                top: 0.0,
                right: viewport.width,
                bottom: viewport.height,
            },
        };
        let parent_node = flat[parent].node;
        let mut limit = if holder == Some(parent) {
            let extent = extents[parent];
            Area {
                left: Area::scrollport(parent_node).left + parent_node.padding.left,
                top: Area::scrollport(parent_node).top + parent_node.padding.top,
                right: extent.right - parent_node.padding.right,
                bottom: extent.bottom - parent_node.padding.bottom,
            }
        } else {
            Area {
                left: parent_node.x + parent_node.border.left + parent_node.padding.left,
                top: parent_node.y + parent_node.border.top + parent_node.padding.top,
                right: parent_node.x + parent_node.width
                    - parent_node.border.right
                    - parent_node.padding.right,
                bottom: parent_node.y + parent_node.height
                    - parent_node.border.bottom
                    - parent_node.padding.bottom,
            }
        };
        // The margin box stays inside the containing block.
        let margin = flat[index].margin;
        limit.left += margin.left;
        limit.top += margin.top;
        limit.right -= margin.right;
        limit.bottom -= margin.bottom;
        let own = Area::of(flat[index].node);
        let width = view.right - view.left;
        let height = view.bottom - view.top;
        sticks[index] = ScrollPosition {
            x: stick(
                own.left,
                own.right,
                (view.left, view.right),
                inset_px(inset.left, width),
                inset_px(inset.right, width),
                (limit.left, limit.right),
            ),
            y: stick(
                own.top,
                own.bottom,
                (view.top, view.bottom),
                inset_px(inset.top, height),
                inset_px(inset.bottom, height),
                (limit.top, limit.bottom),
            ),
        };
    }
    // Tree order visits a containing block before the boxes it contains.
    let mut shifts = vec![ScrollPosition::default(); flat.len()];
    for index in 0..flat.len() {
        let base = cb[index].map_or(ScrollPosition::default(), |at| ScrollPosition {
            x: shifts[at].x - offsets[at].x,
            y: shifts[at].y - offsets[at].y,
        });
        shifts[index] = ScrollPosition {
            x: base.x + sticks[index].x,
            y: base.y + sticks[index].y,
        };
    }
    let mut next = 0;
    write(root, &mut next, &offsets, &shifts, &mut reasons);
    Ok(())
}

fn write(
    node: &mut BoxNode,
    next: &mut usize,
    offsets: &[ScrollPosition],
    shifts: &[ScrollPosition],
    reasons: &mut BTreeMap<usize, Vec<String>>,
) {
    let index = *next;
    *next += 1;
    node.scroll_offset = offsets[index].nonzero();
    node.scroll_shift = shifts[index].nonzero();
    if let Some(found) = reasons.remove(&index) {
        node.unresolved.extend(found);
    }
    for child in &mut node.children {
        write(child, next, offsets, shifts, reasons);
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
            if let Some(marker) = &mut line.marker_symbol {
                marker.x -= offset.x;
                marker.y -= offset.y;
            }
        }
        for ellipsis in node
            .inline_ellipses
            .iter_mut()
            .chain(&mut node.block_ellipsis)
        {
            ellipsis.x -= offset.x;
            ellipsis.y -= offset.y;
        }
    }
    for child in &mut node.children {
        project(child);
    }
}
