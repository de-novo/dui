//! Anchored placement (CSS Anchor Positioning 1).
//!
//! In-flow layout runs first with every `anchor()` and `anchor-size()` length as `auto`. Then
//! each absolutely positioned or fixed box with a default anchor or an anchor function is
//! placed against the boxes it names, as Chrome 159 does:
//! - the anchor for a name is the last acceptable box in tree order with that `anchorName`
//!   (§2.4): a descendant of the box's containing block, not the box or inside it, laid out
//!   before it when it is positioned in the same containing block, and inside the
//!   `anchorScope` that limits the name;
//! - `anchor()` resolves to an anchor edge in an inset and `anchor-size()` to an anchor size in
//!   an inset, a size or a margin. Without an anchor the fallback length is used, and without
//!   one the declaration is ignored (§3.2, §4.1);
//! - `placementArea` makes the cells of the 3×3 grid around the default anchor the box's
//!   containing block, shrunk by its insets. `normal` alignment points the box at the anchor:
//!   a start track aligns at its end, an end track at its start, a span of all three tracks
//!   centers on the anchor. An automatic size fits the content into that area (§3.1);
//! - `anchorCenter` centers the box on its default anchor (§3.3.1);
//! - a box whose margin box overflows its area is moved back into its containing block;
//! - `placementFallbacks` are tried in order, or by `placementFallbackOrder` sorted together
//!   with the base placement, and the first whose margin box stays inside its area wins.
//!   Without one the base placement stays (§5). Try tactics apply in their written order.
//!
//! The placed insets and sizes replace the box's own and the tree is laid out again. A box
//! anchored to an anchored box settles in a later round.

use super::*;
use sm::LengthExpressionNode as Node;
use sm::StyleProperty as P;

/// Why an anchored box keeps its in-flow placement.
pub(super) const VERTICAL_WRITING: &str =
    "anchor: anchored placement in a vertical writing mode is not computed";
/// Why a `placementArea` box is placed against tracks of no size.
pub(super) const ANCHOR_OUTSIDE: &str = "placementArea: the default anchor lies outside the \
     containing block, where the area of the measured engine is not known";
/// Why a fallback that swaps the axes is skipped.
pub(super) const FLIP_START_RTL: &str =
    "placementFallbacks: flip-start in right-to-left writing is not computed";
/// Why the boxes of a chain of anchors may still move.
pub(super) const NOT_SETTLED: &str =
    "anchor: boxes anchored to anchored boxes did not settle in three rounds";

/// The properties whose values may read an anchor: insets, sizes and margins.
const ANCHORED: [P; 14] = [
    P::Top,
    P::Right,
    P::Bottom,
    P::Left,
    P::Width,
    P::Height,
    P::MinWidth,
    P::MinHeight,
    P::MaxWidth,
    P::MaxHeight,
    P::MarginTop,
    P::MarginEnd,
    P::MarginBottom,
    P::MarginStart,
];

#[derive(Clone, Debug)]
enum Scope {
    None,
    All,
    Names(Vec<String>),
}

/// The anchor styles of one element. Only elements with one of them keep it.
#[derive(Clone, Debug)]
pub(super) struct AnchorStyle {
    names: Vec<String>,
    scope: Scope,
    placed: Option<Placed>,
}

/// A track span of the `placementArea` grid on one physical axis, from its start.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Track {
    Start,
    Center,
    End,
    SpanStart,
    SpanEnd,
    All,
}

impl Track {
    fn mirrored(self) -> Self {
        match self {
            Self::Start => Self::End,
            Self::End => Self::Start,
            Self::SpanStart => Self::SpanEnd,
            Self::SpanEnd => Self::SpanStart,
            Self::Center | Self::All => self,
        }
    }

    /// The grid lines it spans: 0 and 3 are the containing block edges, 1 and 2 the anchor's.
    fn lines(self) -> (usize, usize) {
        match self {
            Self::Start => (0, 1),
            Self::Center => (1, 2),
            Self::End => (2, 3),
            Self::SpanStart => (0, 2),
            Self::SpanEnd => (1, 3),
            Self::All => (0, 3),
        }
    }

    /// `normal` alignment: toward the anchor.
    fn normal(self) -> Align {
        match self {
            Self::Start | Self::SpanStart => Align::End,
            Self::End | Self::SpanEnd => Align::Start,
            Self::Center => Align::Center,
            Self::All => Align::AnchorCenter,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Align {
    Normal,
    Start,
    Center,
    End,
    Stretch,
    AnchorCenter,
}

impl Align {
    fn of(value: Option<&str>) -> Self {
        match value {
            Some("start" | "baseline") => Self::Start,
            Some("center") => Self::Center,
            Some("end") => Self::End,
            Some("stretch") => Self::Stretch,
            Some("anchorCenter") => Self::AnchorCenter,
            Some(_) | None => Self::Normal,
        }
    }

    fn mirrored(self) -> Self {
        match self {
            Self::Start => Self::End,
            Self::End => Self::Start,
            Self::Normal | Self::Center | Self::Stretch | Self::AnchorCenter => self,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tactic {
    /// Mirror the vertical axis (`flip-block` and `flip-y` in horizontal writing).
    Vertical,
    /// Mirror the horizontal axis (`flip-inline` and `flip-x`).
    Horizontal,
    /// Swap the axes (`flip-start`).
    Swap,
}

#[derive(Clone, Debug)]
enum Try {
    Tactics(Vec<Tactic>),
    Area([Track; 2]),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Order {
    Normal,
    Width,
    Height,
}

#[derive(Clone, Debug)]
struct Placed {
    default: Option<String>,
    /// The vertical, then the horizontal track.
    area: Option<[Track; 2]>,
    fallbacks: Vec<Try>,
    order: Order,
    /// The values among [`ANCHORED`] that read an anchor.
    values: BTreeMap<P, sm::StyleValue>,
    /// The vertical (`alignSelf`), then the horizontal (`justifySelf`) alignment.
    align: [Align; 2],
    env: LayoutEnvironment,
    font_size: f64,
    rtl: bool,
}

fn reads_anchor(value: &sm::StyleValue) -> bool {
    matches!(value, sm::StyleValue::LengthExpression { expression } if expression.contains_anchor())
}

fn names(value: Option<&str>) -> Vec<String> {
    value
        .filter(|value| value.starts_with("--"))
        .map(|value| value.split(", ").map(str::to_owned).collect())
        .unwrap_or_default()
}

/// The physical tracks of a model `placementArea` value.
fn area(value: &str, rtl: bool) -> Option<[Track; 2]> {
    let (row, column) = value.split_once(' ')?;
    let row = match row {
        "top" | "block-start" => Track::Start,
        "center" => Track::Center,
        "bottom" | "block-end" => Track::End,
        "span-top" | "span-block-start" => Track::SpanStart,
        "span-bottom" | "span-block-end" => Track::SpanEnd,
        "span-all" => Track::All,
        _ => return None,
    };
    let inline = |track: Track| if rtl { track.mirrored() } else { track };
    let column = match column {
        "left" => Track::Start,
        "center" => Track::Center,
        "right" => Track::End,
        "span-left" => Track::SpanStart,
        "span-right" => Track::SpanEnd,
        "span-all" => Track::All,
        "inline-start" => inline(Track::Start),
        "inline-end" => inline(Track::End),
        "span-inline-start" => inline(Track::SpanStart),
        "span-inline-end" => inline(Track::SpanEnd),
        _ => return None,
    };
    Some([row, column])
}

fn fallbacks(value: Option<&str>, rtl: bool) -> Vec<Try> {
    let Some(value) = value.filter(|value| *value != "none") else {
        return Vec::new();
    };
    value
        .split(", ")
        .filter_map(|entry| {
            if entry.starts_with("flip-") {
                let tactics = entry
                    .split(' ')
                    .filter_map(|word| match word {
                        "flip-block" | "flip-y" => Some(Tactic::Vertical),
                        "flip-inline" | "flip-x" => Some(Tactic::Horizontal),
                        "flip-start" => Some(Tactic::Swap),
                        _ => None,
                    })
                    .collect();
                Some(Try::Tactics(tactics))
            } else {
                area(entry, rtl).map(Try::Area)
            }
        })
        .collect()
}

impl AnchorStyle {
    pub(super) fn of(
        style: &ComputedStyle,
        env: LayoutEnvironment,
        font_size: f64,
    ) -> Option<Box<Self>> {
        let values = &style.values;
        let names = names(keyword(values, P::AnchorName));
        let scope = match keyword(values, P::AnchorScope) {
            Some("all") => Scope::All,
            Some(value) if value.starts_with("--") => {
                Scope::Names(value.split(", ").map(str::to_owned).collect())
            }
            Some(_) | None => Scope::None,
        };
        let positioned = matches!(keyword(values, P::Position), Some("absolute" | "fixed"));
        let placed = positioned
            .then(|| {
                let rtl = keyword(values, P::WritingDirection) == Some("rtl");
                let default = keyword(values, P::PlacementAnchor)
                    .filter(|value| value.starts_with("--"))
                    .map(str::to_owned);
                let anchored: BTreeMap<P, sm::StyleValue> = ANCHORED
                    .iter()
                    .filter_map(|property| {
                        values
                            .get(property)
                            .filter(|value| reads_anchor(value))
                            .map(|value| (*property, value.clone()))
                    })
                    .collect();
                (default.is_some() || !anchored.is_empty()).then(|| Placed {
                    default,
                    area: keyword(values, P::PlacementArea).and_then(|value| area(value, rtl)),
                    fallbacks: fallbacks(keyword(values, P::PlacementFallbacks), rtl),
                    order: match keyword(values, P::PlacementFallbackOrder) {
                        Some("most-width" | "most-inline-size") => Order::Width,
                        Some("most-height" | "most-block-size") => Order::Height,
                        Some(_) | None => Order::Normal,
                    },
                    values: anchored,
                    align: [
                        Align::of(keyword(values, P::AlignSelf)),
                        Align::of(keyword(values, P::JustifySelf)),
                    ],
                    env,
                    font_size,
                    rtl,
                })
            })
            .flatten();
        if names.is_empty() && matches!(scope, Scope::None) && placed.is_none() {
            return None;
        }
        Some(Box::new(Self {
            names,
            scope,
            placed,
        }))
    }
}

/// A start and an end coordinate on one axis.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    start: f64,
    end: f64,
}

impl Span {
    fn size(self) -> f64 {
        self.end - self.start
    }
}

/// The vertical, then the horizontal span of a box, from the containing block's padding box.
type Bounds = [Span; 2];

/// One box of the laid-out tree, in tree order.
struct Item<'a> {
    node: &'a BoxNode,
    parent: Option<usize>,
    record: Option<usize>,
    /// A fixed box that taffy lays out against an ancestor.
    rehomed: bool,
}

fn flatten<'a>(
    node: &'a BoxNode,
    parent: Option<usize>,
    builder: &Builder<'_>,
    records: &BTreeMap<&str, usize>,
    out: &mut Vec<Item<'a>>,
) {
    let index = out.len();
    let record = records.get(node.id.as_str()).copied();
    out.push(Item {
        node,
        parent,
        record,
        rehomed: record.is_some_and(|record| fixed::rehomed(builder, &builder.records[record])),
    });
    for child in &node.children {
        flatten(child, Some(index), builder, records, out);
    }
}

struct Tree<'a> {
    items: Vec<Item<'a>>,
    records: &'a [Record],
}

impl Tree<'_> {
    fn position(&self, index: usize) -> Option<&str> {
        self.items[index]
            .record
            .and_then(|record| self.records[record].position.as_deref())
    }

    fn out_of_flow(&self, index: usize) -> bool {
        matches!(self.position(index), Some("absolute" | "fixed"))
    }

    /// The box whose padding box contains the box: `None` is the root box.
    fn containing(&self, index: usize) -> Option<usize> {
        let wanted: fn(crate::containing_block::PositionedContainer) -> bool =
            match self.position(index) {
                Some("absolute") => |contains| contains.absolute,
                Some("fixed") => |contains| contains.fixed,
                _ => return self.items[index].parent,
            };
        if self.position(index) == Some("fixed") && !self.items[index].rehomed {
            return None;
        }
        let mut current = self.items[index].parent;
        while let Some(candidate) = current {
            if wanted(self.items[candidate].node.contains_positioned) {
                return Some(candidate);
            }
            current = self.items[candidate].parent;
        }
        None
    }

    fn inside(&self, index: usize, ancestor: usize) -> bool {
        let mut current = self.items[index].parent;
        while let Some(candidate) = current {
            if candidate == ancestor {
                return true;
            }
            current = self.items[candidate].parent;
        }
        false
    }

    /// The page position of the padding box of a containing block.
    fn padding_box(&self, index: Option<usize>) -> (f64, f64, f64, f64) {
        let node = self.items[index.unwrap_or(0)].node;
        (
            node.x + node.border.left,
            node.y + node.border.top,
            (node.width - node.border.left - node.border.right).max(0.0),
            (node.height - node.border.top - node.border.bottom).max(0.0),
        )
    }

    fn anchor(&self, index: usize) -> Option<&AnchorStyle> {
        self.items[index]
            .record
            .and_then(|record| self.records[record].anchor.as_deref())
    }

    /// CSS Anchor Positioning 1 §2.4: whether `candidate` may anchor the box at `index`.
    fn acceptable(&self, candidate: usize, index: usize, name: &str) -> bool {
        if candidate == index || self.inside(candidate, index) {
            return false;
        }
        let holder = self.containing(index);
        if holder.is_some_and(|holder| !self.inside(candidate, holder)) {
            return false;
        }
        // The last containing block on the candidate's chain before the box's own.
        let mut last = candidate;
        loop {
            let next = self.containing(last);
            if next == holder {
                break;
            }
            match next {
                Some(next) => last = next,
                None => break,
            }
        }
        if self.out_of_flow(last) && last > index {
            return false;
        }
        let mut scope = Some(candidate);
        while let Some(current) = scope {
            let limits = self
                .anchor(current)
                .is_some_and(|style| match &style.scope {
                    Scope::None => false,
                    Scope::All => true,
                    Scope::Names(names) => names.iter().any(|scoped| scoped == name),
                });
            if limits {
                return current == index || self.inside(index, current);
            }
            scope = self.items[current].parent;
        }
        true
    }

    fn find(&self, index: usize, name: &str) -> Option<usize> {
        (0..self.items.len()).rev().find(|candidate| {
            self.anchor(*candidate)
                .is_some_and(|style| style.names.iter().any(|own| own == name))
                && self.acceptable(*candidate, index, name)
        })
    }
}

/// A length of the box before placement: the laid-out style's, or a model value that reads
/// an anchor.
#[derive(Clone, Debug)]
enum Val {
    Auto,
    Px(f64),
    Fraction(f64),
    Model(sm::StyleValue),
}

impl Val {
    fn of(value: LengthPercentageAuto) -> Self {
        match value.expand() {
            taffy::style::ExpandedLengthPercentageAuto::Length(px) => Self::Px(f64::from(px)),
            taffy::style::ExpandedLengthPercentageAuto::Percent(fraction) => {
                Self::Fraction(f64::from(fraction))
            }
            taffy::style::ExpandedLengthPercentageAuto::Auto
            | taffy::style::ExpandedLengthPercentageAuto::Calc(_) => Self::Auto,
        }
    }

    fn of_size(value: Dimension) -> Self {
        match value.expand() {
            taffy::style::ExpandedDimension::Length(px) => Self::Px(f64::from(px)),
            taffy::style::ExpandedDimension::Percent(fraction) => {
                Self::Fraction(f64::from(fraction))
            }
            taffy::style::ExpandedDimension::Auto
            | taffy::style::ExpandedDimension::MinContent
            | taffy::style::ExpandedDimension::MaxContent
            | taffy::style::ExpandedDimension::FitContentPx(_)
            | taffy::style::ExpandedDimension::FitContentPercent(_)
            | taffy::style::ExpandedDimension::FitContentCalc(_)
            | taffy::style::ExpandedDimension::FitContent
            | taffy::style::ExpandedDimension::Stretch
            | taffy::style::ExpandedDimension::Content
            | taffy::style::ExpandedDimension::Calc(_) => Self::Auto,
        }
    }

    fn is_auto(&self) -> bool {
        matches!(self, Self::Auto)
    }

    fn map_sides(&mut self, map: &dyn Fn(bool, &str) -> Option<String>) {
        if let Self::Model(sm::StyleValue::LengthExpression { expression }) = self {
            *expression = remap(expression, map);
        }
    }
}

/// The anchor sides of a calculation, mapped by a try tactic. `map` gets whether the node is
/// `anchor-size()` and the side, and returns the new side if it changes.
fn remap(node: &Node, map: &dyn Fn(bool, &str) -> Option<String>) -> Node {
    let all = |nodes: &[Node]| nodes.iter().map(|node| remap(node, map)).collect();
    let one = |node: &Node| Box::new(remap(node, map));
    match node {
        Node::Dimension { .. } | Node::Number { .. } => node.clone(),
        Node::Sum { terms } => Node::Sum { terms: all(terms) },
        Node::Negate { value } => Node::Negate { value: one(value) },
        Node::Product { factors } => Node::Product {
            factors: all(factors),
        },
        Node::Invert { value } => Node::Invert { value: one(value) },
        Node::Min { values } => Node::Min {
            values: all(values),
        },
        Node::Max { values } => Node::Max {
            values: all(values),
        },
        Node::Clamp {
            min,
            preferred,
            max,
        } => Node::Clamp {
            min: one(min),
            preferred: one(preferred),
            max: one(max),
        },
        Node::Anchor {
            size,
            name,
            side,
            fallback,
        } => Node::Anchor {
            size: *size,
            name: name.clone(),
            side: map(*size, side).unwrap_or_else(|| side.clone()),
            fallback: fallback.as_deref().map(one),
        },
    }
}

/// The inputs of one placement option. Arrays run top, right, bottom, left for insets and
/// margins, and width, height for sizes.
#[derive(Clone, Debug)]
struct State {
    inset: [Val; 4],
    size: [Val; 2],
    min: [Val; 2],
    max: [Val; 2],
    margin: [Val; 4],
    /// The vertical, then the horizontal alignment.
    align: [Align; 2],
    area: Option<[Track; 2]>,
}

/// The start and end inset or margin of an axis: 0 is vertical, 1 horizontal.
fn sides(axis: usize) -> (usize, usize) {
    if axis == 0 { (0, 2) } else { (3, 1) }
}

/// The size index of an axis.
fn size_index(axis: usize) -> usize {
    1 - axis
}

impl State {
    fn mirror(&mut self, axis: usize) {
        let (start, end) = sides(axis);
        self.inset.swap(start, end);
        self.margin.swap(start, end);
        self.align[axis] = self.align[axis].mirrored();
        if let Some(area) = &mut self.area {
            area[axis] = area[axis].mirrored();
        }
        let map = |size: bool, side: &str| -> Option<String> {
            if size {
                return None;
            }
            let swapped = match side {
                "top" => "bottom",
                "bottom" => "top",
                "left" => "right",
                "right" => "left",
                "start" => "end",
                "end" => "start",
                "self-start" => "self-end",
                "self-end" => "self-start",
                other => {
                    let percent = other.strip_suffix('%')?.parse::<f64>().ok()?;
                    return Some(format!("{}%", 100.0 - percent));
                }
            };
            Some(swapped.to_owned())
        };
        for index in [start, end] {
            self.inset[index].map_sides(&map);
        }
    }

    fn swap(&mut self) {
        self.inset = [
            self.inset[3].clone(),
            self.inset[2].clone(),
            self.inset[1].clone(),
            self.inset[0].clone(),
        ];
        self.margin = [
            self.margin[3].clone(),
            self.margin[2].clone(),
            self.margin[1].clone(),
            self.margin[0].clone(),
        ];
        self.size.swap(0, 1);
        self.min.swap(0, 1);
        self.max.swap(0, 1);
        self.align.swap(0, 1);
        if let Some(area) = &mut self.area {
            area.swap(0, 1);
        }
        let map = |size: bool, side: &str| -> Option<String> {
            let swapped = match (size, side) {
                (false, "top") => "left",
                (false, "left") => "top",
                (false, "bottom") => "right",
                (false, "right") => "bottom",
                (true, "width") => "height",
                (true, "height") => "width",
                (true, "block") => "inline",
                (true, "inline") => "block",
                (true, "self-block") => "self-inline",
                (true, "self-inline") => "self-block",
                _ => return None,
            };
            Some(swapped.to_owned())
        };
        for value in self
            .inset
            .iter_mut()
            .chain(&mut self.size)
            .chain(&mut self.min)
            .chain(&mut self.max)
            .chain(&mut self.margin)
        {
            value.map_sides(&map);
        }
    }
}

/// Where a value is used, for the anchor sides and sizes it may read.
#[derive(Clone, Copy)]
enum Use {
    /// An inset: top, right, bottom or left.
    Inset(usize),
    /// A size or a margin on an axis.
    Length(usize),
}

impl Use {
    fn axis(self) -> usize {
        match self {
            Self::Inset(side) => usize::from(!side.is_multiple_of(2)),
            Self::Length(axis) => axis,
        }
    }
}

/// What one box is placed against.
struct Frame<'t> {
    tree: &'t Tree<'t>,
    index: usize,
    placed: &'t Placed,
    /// The containing block's padding box size: height, then width.
    size: [f64; 2],
    origin: (f64, f64),
}

impl Frame<'_> {
    fn bounds(&self, name: Option<&str>) -> Option<Bounds> {
        let name = name.or(self.placed.default.as_deref())?;
        let found = self.tree.find(self.index, name)?;
        let node = self.tree.items[found].node;
        Some([
            Span {
                start: node.y - self.origin.1,
                end: node.y + node.height - self.origin.1,
            },
            Span {
                start: node.x - self.origin.0,
                end: node.x + node.width - self.origin.0,
            },
        ])
    }

    /// CSS Anchor Positioning 1 §3.2: the inset at which an anchor edge lies.
    fn edge(&self, side: &str, inset: usize, bounds: Bounds) -> Option<f64> {
        let vertical = inset.is_multiple_of(2);
        let axis = usize::from(!vertical);
        let reversed = !vertical && self.placed.rtl;
        let from_start = |fraction: f64| if reversed { 1.0 - fraction } else { fraction };
        let fraction = match side {
            "top" if vertical => 0.0,
            "bottom" if vertical => 1.0,
            "left" if !vertical => 0.0,
            "right" if !vertical => 1.0,
            "center" => 0.5,
            "start" | "self-start" => from_start(0.0),
            "end" | "self-end" => from_start(1.0),
            "inside" => {
                if inset == 0 || inset == 3 {
                    0.0
                } else {
                    1.0
                }
            }
            "outside" => {
                if inset == 0 || inset == 3 {
                    1.0
                } else {
                    0.0
                }
            }
            other => from_start(other.strip_suffix('%')?.parse::<f64>().ok()? / 100.0),
        };
        let span = bounds[axis];
        let at = span.start + fraction * span.size();
        Some(if inset == 0 || inset == 3 {
            at
        } else {
            self.size[axis] - at
        })
    }

    fn substitute(&self, node: &Node, used: Use) -> Option<Node> {
        let all = |nodes: &[Node]| {
            nodes
                .iter()
                .map(|node| self.substitute(node, used))
                .collect::<Option<Vec<_>>>()
        };
        let one = |node: &Node| self.substitute(node, used).map(Box::new);
        Some(match node {
            Node::Dimension { .. } | Node::Number { .. } => node.clone(),
            Node::Sum { terms } => Node::Sum { terms: all(terms)? },
            Node::Negate { value } => Node::Negate { value: one(value)? },
            Node::Product { factors } => Node::Product {
                factors: all(factors)?,
            },
            Node::Invert { value } => Node::Invert { value: one(value)? },
            Node::Min { values } => Node::Min {
                values: all(values)?,
            },
            Node::Max { values } => Node::Max {
                values: all(values)?,
            },
            Node::Clamp {
                min,
                preferred,
                max,
            } => Node::Clamp {
                min: one(min)?,
                preferred: one(preferred)?,
                max: one(max)?,
            },
            Node::Anchor {
                size,
                name,
                side,
                fallback,
            } => {
                let px = self.bounds(name.as_deref()).and_then(|bounds| {
                    if *size {
                        let axis = match side.as_str() {
                            "" => used.axis(),
                            "width" | "inline" | "self-inline" => 1,
                            _ => 0,
                        };
                        Some(bounds[axis].size())
                    } else {
                        match used {
                            Use::Inset(inset) => self.edge(side, inset, bounds),
                            // `anchor()` is valid only in insets.
                            Use::Length(_) => None,
                        }
                    }
                });
                match px {
                    Some(value) => Node::Dimension {
                        value,
                        unit: sm::LengthUnit::Px,
                    },
                    None => self.substitute(fallback.as_deref()?, used)?,
                }
            }
        })
    }

    /// The pixels of a value, `None` for `auto` and for an anchor function that resolves to
    /// nothing.
    fn px(&self, value: &Val, used: Use, basis: f64) -> Option<f64> {
        match value {
            Val::Auto => None,
            Val::Px(px) => Some(*px),
            Val::Fraction(fraction) => Some(fraction * basis),
            Val::Model(sm::StyleValue::LengthExpression { expression }) => {
                let expression = self.substitute(expression, used)?;
                length_expression_px(
                    &expression,
                    self.placed.env,
                    self.placed.font_size,
                    Some(basis),
                    None,
                )
            }
            Val::Model(_) => None,
        }
    }

    fn inset(&self, state: &State, side: usize) -> Option<f64> {
        let axis = usize::from(!side.is_multiple_of(2));
        self.px(&state.inset[side], Use::Inset(side), self.size[axis])
    }

    fn margin(&self, state: &State, side: usize) -> f64 {
        let axis = usize::from(!side.is_multiple_of(2));
        self.px(&state.margin[side], Use::Length(axis), self.size[1])
            .unwrap_or(0.0)
    }
}

/// The used placement of one axis.
#[derive(Clone, Copy, Debug)]
enum Axis {
    /// Placed by the pass: border-box start and size.
    Placed { start: f64, size: f64 },
    /// Placed by the layout from the resolved insets.
    Insets,
}

#[derive(Clone, Copy, Debug)]
struct Placement {
    axes: [Axis; 2],
    /// The inset-modified containing block per axis.
    area: [Span; 2],
    fits: bool,
    outside: bool,
}

/// What the laid-out box already knows: border-box size, and padding plus border per axis.
#[derive(Clone, Copy)]
struct Measured {
    size: [f64; 2],
    insets: [f64; 2],
    border_box: bool,
}

fn place(
    frame: &Frame<'_>,
    state: &State,
    measured: Measured,
    content: &mut dyn FnMut(Option<f64>, f64) -> (f64, f64, f64),
) -> Placement {
    let anchor = frame.placed.default.as_ref().and(frame.bounds(None));
    let mut axes = [Axis::Insets, Axis::Insets];
    let mut area = [Span {
        start: 0.0,
        end: 0.0,
    }; 2];
    let mut fits = true;
    let mut outside = false;
    let mut width_used = Some(measured.size[1]);
    // Horizontal first: an automatic height depends on the used width.
    for axis in [1, 0] {
        let (start_side, end_side) = sides(axis);
        let length = frame.size[axis];
        let start_inset = frame.inset(state, start_side);
        let end_inset = frame.inset(state, end_side);
        let mut imcb = Span {
            start: start_inset.unwrap_or(0.0),
            end: length - end_inset.unwrap_or(0.0),
        };
        let mut align = state.align[axis];
        let track = anchor.and(state.area).map(|area| area[axis]);
        if let (Some(track), Some(bounds)) = (track, anchor) {
            let lines = [0.0, bounds[axis].start, bounds[axis].end, length];
            let (from, to) = track.lines();
            if lines[to] < lines[from] {
                outside = true;
            }
            imcb = Span {
                start: lines[from] + start_inset.unwrap_or(0.0),
                end: lines[to] - end_inset.unwrap_or(0.0),
            };
            if align == Align::Normal {
                align = track.normal();
            }
        }
        if anchor.is_none() && align == Align::AnchorCenter {
            align = Align::Center;
        }
        let margin_start = frame.margin(state, start_side);
        let margin_end = frame.margin(state, end_side);
        let margins = margin_start + margin_end;
        let index = size_index(axis);
        let border_box = |px: f64| {
            if measured.border_box {
                px
            } else {
                px + measured.insets[axis]
            }
        };
        let fixed = frame
            .px(&state.size[index], Use::Length(axis), length)
            .map(border_box);
        let placed = track.is_some() || align == Align::AnchorCenter;
        area[axis] = imcb;
        if !placed {
            let size = fixed.unwrap_or(measured.size[axis]);
            let start = match (start_inset, end_inset) {
                (Some(start), _) => start + margin_start,
                (None, Some(end)) => length - end - margin_end - size,
                (None, None) => continue,
            };
            fits &= start - margin_start >= imcb.start - 0.5
                && start + size + margin_end <= imcb.end + 0.5;
            if axis == 1 {
                width_used = Some(size);
            }
            continue;
        }
        let center = anchor.map_or((imcb.start + imcb.end) / 2.0, |bounds| {
            (bounds[axis].start + bounds[axis].end) / 2.0
        });
        let room = if align == Align::AnchorCenter {
            2.0 * (center - imcb.start).min(imcb.end - center)
        } else {
            imcb.size()
        } - margins;
        let room = room.max(0.0);
        let limit = |values: &[Val; 2]| {
            frame
                .px(&values[index], Use::Length(axis), length)
                .map(border_box)
        };
        let size = match fixed {
            Some(size) => size,
            None if align == Align::Stretch => room,
            None if axis == 1 => {
                let (smallest, largest, _) = content(None, room);
                largest.min(room.max(smallest))
            }
            None => content(width_used, room).2,
        };
        let size = match limit(&state.max) {
            Some(max) => size.min(max),
            None => size,
        };
        let size = match limit(&state.min) {
            Some(min) => size.max(min),
            None => size,
        }
        .max(measured.insets[axis]);
        let outer = size + margins;
        let mut start = match align {
            Align::Start | Align::Stretch | Align::Normal => imcb.start,
            Align::End => imcb.end - outer,
            Align::Center => imcb.start + (imcb.size() - outer) / 2.0,
            Align::AnchorCenter => center - outer / 2.0,
        };
        let overflows = start < imcb.start - 0.5 || start + outer > imcb.end + 0.5;
        fits &= !overflows;
        if overflows {
            // Kept inside the containing block, or at its start when larger.
            let low = imcb.start.min(0.0);
            let high = imcb.end.max(length);
            start = if outer > high - low {
                low
            } else {
                start.clamp(low, high - outer)
            };
        }
        if axis == 1 {
            width_used = Some(size);
        }
        axes[axis] = Axis::Placed {
            start: start + margin_start,
            size,
        };
    }
    Placement {
        axes,
        area,
        fits,
        outside,
    }
}

/// One side of an inset or margin rectangle: top, right, bottom, left.
fn side_mut(rect: &mut Rect<LengthPercentageAuto>, side: usize) -> &mut LengthPercentageAuto {
    match side {
        0 => &mut rect.top,
        1 => &mut rect.right,
        2 => &mut rect.bottom,
        _ => &mut rect.left,
    }
}

/// The style that places the box as `placement` and `state` say.
fn styled(
    frame: &Frame<'_>,
    original: &Style,
    state: &State,
    placement: &Placement,
    measured: Measured,
) -> Style {
    let mut style = original.clone();
    let length = |px: f64| LengthPercentageAuto::length(px as f32);
    let as_lpa = |px: Option<f64>| px.map_or_else(LengthPercentageAuto::auto, length);
    for axis in [0, 1] {
        let (start_side, end_side) = sides(axis);
        let index = size_index(axis);
        let margins = [start_side, end_side].map(|side| frame.margin(state, side));
        let content_size = |px: f64| {
            if measured.border_box {
                px
            } else {
                (px - measured.insets[axis]).max(0.0)
            }
        };
        let (size, min, max) = if axis == 0 {
            (
                &mut style.size.height,
                &mut style.min_size.height,
                &mut style.max_size.height,
            )
        } else {
            (
                &mut style.size.width,
                &mut style.min_size.width,
                &mut style.max_size.width,
            )
        };
        match placement.axes[axis] {
            Axis::Placed { start, size: used } => {
                *size = Dimension::length(content_size(used) as f32);
                *min = LengthPercentageAuto::auto();
                *max = LengthPercentageAuto::auto();
                *side_mut(&mut style.inset, start_side) = length(start - margins[0]);
                *side_mut(&mut style.inset, end_side) = LengthPercentageAuto::auto();
                *side_mut(&mut style.margin, start_side) = length(margins[0]);
                *side_mut(&mut style.margin, end_side) = length(margins[1]);
            }
            Axis::Insets => {
                let basis = frame.size[axis];
                let dimension =
                    |value: &Val| -> Option<f64> { frame.px(value, Use::Length(axis), basis) };
                *size = dimension(&state.size[index])
                    .map_or_else(Dimension::auto, |px| Dimension::length(px as f32));
                *min = as_lpa(dimension(&state.min[index]));
                *max = as_lpa(dimension(&state.max[index]));
                for side in [start_side, end_side] {
                    *side_mut(&mut style.inset, side) = as_lpa(frame.inset(state, side));
                }
                for (side, margin) in [start_side, end_side].into_iter().zip(margins) {
                    let keep = state.margin[side].is_auto();
                    if !keep {
                        *side_mut(&mut style.margin, side) = length(margin);
                    }
                }
            }
        }
    }
    style
}

fn initial_state(original: &Style, placed: &Placed) -> State {
    let model = |property: P, fallback: Val| {
        placed
            .values
            .get(&property)
            .map_or(fallback, |value| Val::Model(value.clone()))
    };
    let (left_margin, right_margin) = if placed.rtl {
        (P::MarginEnd, P::MarginStart)
    } else {
        (P::MarginStart, P::MarginEnd)
    };
    State {
        inset: [
            model(P::Top, Val::of(original.inset.top)),
            model(P::Right, Val::of(original.inset.right)),
            model(P::Bottom, Val::of(original.inset.bottom)),
            model(P::Left, Val::of(original.inset.left)),
        ],
        size: [
            model(P::Width, Val::of_size(original.size.width)),
            model(P::Height, Val::of_size(original.size.height)),
        ],
        min: [
            model(P::MinWidth, Val::of(original.min_size.width)),
            model(P::MinHeight, Val::of(original.min_size.height)),
        ],
        max: [
            model(P::MaxWidth, Val::of(original.max_size.width)),
            model(P::MaxHeight, Val::of(original.max_size.height)),
        ],
        margin: [
            model(P::MarginTop, Val::of(original.margin.top)),
            model(right_margin, Val::of(original.margin.right)),
            model(P::MarginBottom, Val::of(original.margin.bottom)),
            model(left_margin, Val::of(original.margin.left)),
        ],
        align: placed.align,
        area: placed.area,
    }
}

/// The min-content and max-content border-box widths of a box, and its border-box height
/// at `width` (or at the max-content width).
fn measure_content(
    builder: &mut Builder<'_>,
    node: NodeId,
    original: &Style,
    width: Option<f64>,
) -> Result<(f64, f64, f64), LayoutError> {
    let current = builder.tree.style(node)?.clone();
    let mut probe = original.clone();
    probe.position = Position::Relative;
    probe.inset = Rect::auto();
    probe.size = Size::auto();
    probe.min_size = Size::auto();
    probe.max_size = Size::auto();
    builder.tree.set_style(node, probe.clone())?;
    fn measure(
        builder: &mut Builder<'_>,
        node: NodeId,
        width: AvailableSpace,
    ) -> Result<Size<f32>, LayoutError> {
        compute_tree_layout(
            &mut builder.tree,
            node,
            Size {
                width,
                height: AvailableSpace::MaxContent,
            },
            builder.measurer,
        )?;
        Ok(builder.tree.layout(node)?.size)
    }
    let smallest = f64::from(measure(builder, node, AvailableSpace::MinContent)?.width);
    let largest =
        f64::from(measure(builder, node, AvailableSpace::MaxContent)?.width).max(smallest);
    let used = width.unwrap_or(largest);
    probe.box_sizing = BoxSizing::BorderBox;
    probe.size.width = Dimension::length(used as f32);
    builder.tree.set_style(node, probe)?;
    let height = f64::from(measure(builder, node, AvailableSpace::Definite(used as f32))?.height);
    builder.tree.set_style(node, current)?;
    Ok((smallest, largest, height))
}

/// Places every anchored box and lays the tree out again until the placements settle.
pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let anchored: Vec<usize> = (0..builder.records.len())
        .filter(|index| {
            builder.records[*index]
                .anchor
                .as_ref()
                .is_some_and(|style| style.placed.is_some())
        })
        .collect();
    if anchored.is_empty() {
        return Ok(());
    }
    let mut originals = BTreeMap::new();
    for &index in &anchored {
        let record = &builder.records[index];
        let vertical = builder
            .writing_mode_evidence
            .get(&record.model_id)
            .is_some_and(|orientation| *orientation != WritingModeOrientation::Horizontal);
        if vertical {
            builder.records[index]
                .unresolved
                .push(VERTICAL_WRITING.to_owned());
            continue;
        }
        let style = builder.tree.style(builder.records[index].taffy)?.clone();
        originals.insert(index, style);
    }
    for round in 0..4 {
        let (changes, measured) = round_styles(builder, root, &originals)?;
        if changes.is_empty() {
            // Measuring content lays boxes out on their own; the tree needs its layout back.
            if measured {
                builder.compute_layout(root, available)?;
            }
            return Ok(());
        }
        if round == 3 {
            for &index in originals.keys() {
                if !builder.records[index]
                    .unresolved
                    .iter()
                    .any(|known| known == NOT_SETTLED)
                {
                    builder.records[index]
                        .unresolved
                        .push(NOT_SETTLED.to_owned());
                }
            }
            if measured {
                builder.compute_layout(root, available)?;
            }
            return Ok(());
        }
        for (index, style, reasons) in changes {
            let node = builder.records[index].taffy;
            builder.tree.set_style(node, style)?;
            for reason in reasons {
                if !builder.records[index]
                    .unresolved
                    .iter()
                    .any(|known| known == reason)
                {
                    builder.records[index].unresolved.push(reason.to_owned());
                }
            }
        }
        builder.compute_layout(root, available)?;
    }
    Ok(())
}

type Change = (usize, Style, Vec<&'static str>);

/// What the laid-out box already knows, read before any content is measured.
fn measured(
    builder: &Builder<'_>,
    index: usize,
    original: &Style,
) -> Result<Measured, LayoutError> {
    let layout = builder.tree.layout(builder.records[index].taffy)?;
    let padding = layout.padding;
    let border = layout.border;
    Ok(Measured {
        size: [f64::from(layout.size.height), f64::from(layout.size.width)],
        insets: [
            f64::from(padding.top + padding.bottom + border.top + border.bottom),
            f64::from(padding.left + padding.right + border.left + border.right),
        ],
        border_box: original.box_sizing == BoxSizing::BorderBox,
    })
}

/// The style of each anchored box placed against the current geometry.
fn round_styles(
    builder: &mut Builder<'_>,
    root: NodeId,
    originals: &BTreeMap<usize, Style>,
) -> Result<(Vec<Change>, bool), LayoutError> {
    let root_box = absolute_root_box(builder, root)?;
    let mut measures = BTreeMap::new();
    for (&index, original) in originals {
        measures.insert(index, measured(builder, index, original)?);
    }
    // Content sizes depend on the used width, so placing repeats until every size it asks
    // for is measured.
    let mut known: BTreeMap<(usize, u64), (f64, f64, f64)> = BTreeMap::new();
    for _ in 0..4 {
        let (wanted, changes) = plan(builder, &root_box, originals, &measures, &known)?;
        if wanted.is_empty() {
            let mut out = Vec::new();
            for (index, style, reasons) in changes {
                let same = *builder.tree.style(builder.records[index].taffy)? == style;
                let reasons: Vec<&'static str> = reasons
                    .into_iter()
                    .filter(|reason| {
                        !builder.records[index]
                            .unresolved
                            .iter()
                            .any(|known| known == reason)
                    })
                    .collect();
                if !same || !reasons.is_empty() {
                    out.push((index, style, reasons));
                }
            }
            return Ok((out, !known.is_empty()));
        }
        for (index, width) in wanted {
            let key = (index, width.map_or(u64::MAX, f64::to_bits));
            if known.contains_key(&key) {
                continue;
            }
            let Some(original) = originals.get(&index) else {
                continue;
            };
            let node = builder.records[index].taffy;
            known.insert(key, measure_content(builder, node, original, width)?);
        }
    }
    Ok((Vec::new(), !known.is_empty()))
}

type Wanted = Vec<(usize, Option<f64>)>;

fn plan(
    builder: &Builder<'_>,
    root_box: &BoxNode,
    originals: &BTreeMap<usize, Style>,
    measures: &BTreeMap<usize, Measured>,
    known: &BTreeMap<(usize, u64), (f64, f64, f64)>,
) -> Result<(Wanted, Vec<Change>), LayoutError> {
    let records: BTreeMap<&str, usize> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (record.model_id.as_str(), index))
        .collect();
    let mut items = Vec::new();
    flatten(root_box, None, builder, &records, &mut items);
    let tree = Tree {
        items,
        records: &builder.records,
    };
    let mut wanted = Vec::new();
    let mut changes = Vec::new();
    for (&index, original) in originals {
        let (Some(&measured), Some(item)) = (
            measures.get(&index),
            tree.items
                .iter()
                .position(|item| item.record == Some(index)),
        ) else {
            continue;
        };
        let Some(placed) = builder.records[index]
            .anchor
            .as_ref()
            .and_then(|style| style.placed.as_ref())
        else {
            continue;
        };
        let (x, y, width, height) = tree.padding_box(tree.containing(item));
        let frame = Frame {
            tree: &tree,
            index: item,
            placed,
            size: [height, width],
            origin: (x, y),
        };
        let mut content = |width: Option<f64>, _room: f64| {
            let key = (index, width.map_or(u64::MAX, f64::to_bits));
            known.get(&key).copied().unwrap_or_else(|| {
                wanted.push((index, width));
                (0.0, 0.0, 0.0)
            })
        };
        let base = initial_state(original, placed);
        let mut reasons = Vec::new();
        let mut options = vec![base.clone()];
        for fallback in &placed.fallbacks {
            let mut state = base.clone();
            match fallback {
                Try::Area(area) => state.area = Some(*area),
                Try::Tactics(tactics) => {
                    if placed.rtl && tactics.contains(&Tactic::Swap) {
                        reasons.push(FLIP_START_RTL);
                        continue;
                    }
                    for tactic in tactics {
                        match tactic {
                            Tactic::Vertical => state.mirror(0),
                            Tactic::Horizontal => state.mirror(1),
                            Tactic::Swap => state.swap(),
                        }
                    }
                }
            }
            options.push(state);
        }
        let mut tried: Vec<(State, Placement)> = options
            .into_iter()
            .map(|state| {
                let placement = place(&frame, &state, measured, &mut content);
                (state, placement)
            })
            .collect();
        if placed.order != Order::Normal {
            // Chrome 159 sorts the base placement together with the fallbacks.
            let axis = usize::from(placed.order == Order::Width);
            tried.sort_by(|a, b| b.1.area[axis].size().total_cmp(&a.1.area[axis].size()));
        }
        let (state, placement) = match tried.iter().position(|(_, placement)| placement.fits) {
            Some(position) => tried.swap_remove(position),
            None => {
                let placement = place(&frame, &base, measured, &mut content);
                (base, placement)
            }
        };
        if placement.outside {
            reasons.push(ANCHOR_OUTSIDE);
        }
        changes.push((
            index,
            styled(&frame, original, &state, &placement, measured),
            reasons,
        ));
    }
    Ok((wanted, changes))
}
