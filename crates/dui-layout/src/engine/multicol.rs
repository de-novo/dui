//! Multi-column fragmentation (CSS Multi-column 1 and 2, CSS Fragmentation 3 and 4).
//!
//! Taffy lays the content of a multi-column container out as one column of the used
//! column width. This module cuts that flow into columns:
//!
//! - Break opportunities are between sibling boxes, between the line boxes of a block
//!   container (CSS Fragmentation 3 §4.1 classes A and B), and anywhere inside an empty
//!   block box with a height, which Chrome splits like a sheet. Replaced elements, scroll
//!   containers and boxes with `break-inside: avoid` are monolithic. A `break-inside: avoid`
//!   box taller than a column starts a new column and is split after all.
//! - `break-before`/`break-after: column` force a break. Chrome 159 forces no column break
//!   for `page`, `left`, `right`, `recto`, `verso`, `always` or `all` (measured), so they
//!   are ordinary break opportunities here too.
//! - `avoid` values, `orphans` (`minimumLinesBeforeBreak`) and `widows`
//!   (`minimumLinesAfterBreak`) move a break earlier when an earlier break satisfies them;
//!   when none does the natural break is kept (§4.4 rule 3, measured).
//! - Margins at a break are truncated (§5.2). A box that continues into the next column
//!   fills its column to the end.
//! - Balancing follows the measured Chrome result: the first guess is the content height
//!   divided over the columns, after giving the implicit breaks to the tallest runs between
//!   forced breaks, and the height grows by the least shortage until the content fits.
//! - `column-span: all` children of the container split it into column sets, each balanced
//!   on its own. A spanner's margins do not collapse with the column content.
//! - `columnHeight` and `columnWrap` (Multi-column 2 §3) make rows of columns separated by
//!   the row gap; the last row is balanced under `column-fill: balance`.
//!
//! A fragmented block box keeps one box in the tree whose rectangle is the union of its
//! fragments, like `getBoundingClientRect`, and lists each fragment in `blockFragments`.
//! The gaps between columns that both have content are exported in `gaps` for column rules.
//! Everything outside this subset stays unresolved with its reason.

use super::{
    element_style::replaced_element_tag,
    output::{BoxNode, EdgeSizes},
    style_values::{computed_lengths_px, keyword, number},
    table::BoxArea,
    tree_build::{builder::Builder, record::Record},
    tree_shift::translate_tree,
};
use crate::style::LayoutEnvironment;
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::prelude::{Dimension, LengthPercentage, LengthPercentageAuto, Style};

/// Chrome forces a column break only for `column` (measured in Chrome 159).
fn forces_column_break(value: Option<&str>) -> bool {
    value == Some("column")
}

fn avoids_break(value: Option<&str>) -> bool {
    matches!(value, Some("avoid" | "avoid-column"))
}

/// The fragmentation styles of one box.
#[derive(Clone, Debug, Default)]
pub(super) struct FragmentStyle {
    break_before: Option<String>,
    break_after: Option<String>,
    orphans: usize,
    widows: usize,
    clone: bool,
    column_height: Option<f64>,
    column_height_unresolved: bool,
    column_wrap: Option<String>,
    row_gap: f64,
    /// The inline size the container's own lines are laid out in: the used column width.
    pub(super) line_width: Option<f64>,
}

impl FragmentStyle {
    pub(super) fn of(
        values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
        env: LayoutEnvironment,
        font_size: f64,
    ) -> Self {
        let lines = |property| {
            number(values, property)
                .filter(|value| value.is_finite() && *value >= 1.0)
                .map_or(2, |value| value as usize)
        };
        let column_height =
            computed_lengths_px(values, sm::StyleProperty::ColumnHeight, env, font_size);
        let column_height_unresolved = column_height.is_none()
            && values.get(&sm::StyleProperty::ColumnHeight).is_some_and(
                |value| !matches!(value, sm::StyleValue::Keyword { value } if value == "auto"),
            );
        Self {
            break_before: keyword(values, sm::StyleProperty::BreakBefore).map(str::to_owned),
            break_after: keyword(values, sm::StyleProperty::BreakAfter).map(str::to_owned),
            orphans: lines(sm::StyleProperty::MinimumLinesBeforeBreak),
            widows: lines(sm::StyleProperty::MinimumLinesAfterBreak),
            clone: keyword(values, sm::StyleProperty::BoxDecorationBreak) == Some("clone"),
            column_height,
            column_height_unresolved,
            column_wrap: keyword(values, sm::StyleProperty::ColumnWrap).map(str::to_owned),
            // CSS Box Alignment 3 §8.1: `normal` is 1em in a multi-column container
            // (Chrome 159 measured the same between rows of columns).
            row_gap: computed_lengths_px(values, sm::StyleProperty::RowGap, env, font_size)
                .or_else(|| computed_lengths_px(values, sm::StyleProperty::Gap, env, font_size))
                .unwrap_or(font_size),
            line_width: None,
        }
    }
}

/// The inline size a record's own lines are laid out in, when it is not its content box.
pub(super) fn line_width(record: &Record) -> Option<f64> {
    record.fragmentation.line_width
}

/// What the fragmenter needs to know about one box of the container's subtree.
#[derive(Clone, Debug, Default)]
pub(super) struct NodeFacts {
    margin: EdgeSizes,
    style: FragmentStyle,
    break_inside: Option<String>,
    span_all: bool,
    display: Option<String>,
    float: bool,
    positioned: bool,
    /// `position: absolute` or `fixed`.
    out_of_flow: bool,
    nested_columns: bool,
    scrolls: bool,
    /// The column styles of a multi-column container.
    container: Option<ContainerFacts>,
}

impl NodeFacts {
    fn avoids_break_inside(&self) -> bool {
        avoids_break(self.break_inside.as_deref())
    }

    /// Whether the box is a block container or holds blocks, which columns can split.
    fn flows(&self) -> bool {
        matches!(
            self.display.as_deref(),
            None | Some("block" | "flow-root" | "list-item")
        )
    }

    /// Why a box inside columns cannot be laid out in them.
    fn check_in_columns(&self, node: &BoxNode, replaced: bool) -> Result<(), String> {
        let reason = if self.float || self.positioned {
            POSITIONED
        } else if self.nested_columns {
            "multicol unresolved: nested multi-column layout"
        } else if self.span_all {
            "multicol unresolved: only a child of the multi-column container can span all columns"
        } else if node.block_ellipsis.is_some() || !node.inline_ellipses.is_empty() {
            "multicol unresolved: text overflow ellipses inside columns"
        } else if !self.flows() && !self.avoids_break_inside() && !replaced {
            "multicol unresolved: fragmenting a flex, grid, table or inline-level box is not laid out yet"
        } else {
            return Ok(());
        };
        Err(reason.to_owned())
    }
}

#[derive(Clone, Debug, Default)]
struct ContainerFacts {
    count: Option<f64>,
    width: Option<f64>,
    gap: f64,
    fill: Option<String>,
    definite_height: bool,
    /// `maxHeight` is not `none`: the laid-out height may be less than the balanced one.
    max_height: bool,
}

pub(super) type Facts = BTreeMap<String, NodeFacts>;

pub(super) fn node_facts(builder: &Builder<'_>) -> Facts {
    let mut out = BTreeMap::new();
    for record in &builder.records {
        let margin = builder
            .tree
            .layout(record.taffy)
            .map(|layout| EdgeSizes {
                left: f64::from(layout.margin.left),
                top: f64::from(layout.margin.top),
                right: f64::from(layout.margin.right),
                bottom: f64::from(layout.margin.bottom),
            })
            .unwrap_or_default();
        let scrolls = [&record.overflow_x, &record.overflow_y]
            .iter()
            // Chrome 160 keeps `hidden` boxes whole too; `clip` boxes are split.
            .any(|value| matches!(value.as_deref(), Some("auto" | "scroll" | "hidden")));
        out.insert(
            record.model_id.clone(),
            NodeFacts {
                margin,
                style: record.fragmentation.clone(),
                break_inside: record.break_inside.clone(),
                span_all: record.column_span.as_deref() == Some("all"),
                display: record.display.clone(),
                float: record.float.is_some(),
                positioned: record.positioned,
                out_of_flow: matches!(record.position.as_deref(), Some("absolute" | "fixed")),
                nested_columns: record.column_count.is_some() || record.column_width.is_some(),
                scrolls,
                container: (record.column_count.is_some() || record.column_width.is_some()).then(
                    || ContainerFacts {
                        count: record.column_count,
                        width: record.column_width,
                        gap: record.column_gap.unwrap_or(16.0).max(0.0),
                        fill: record.column_fill.clone(),
                        definite_height: record.height_auto == Some(false),
                        max_height: builder
                            .tree
                            .style(record.taffy)
                            .is_ok_and(|style| !style.max_size.height.is_auto()),
                    },
                ),
            },
        );
    }
    out
}

/// The used column geometry of a container.
#[derive(Clone, Debug)]
pub(super) struct Spec {
    pub(super) count: usize,
    pub(super) width: f64,
    pub(super) gap: f64,
    pub(super) row_gap: f64,
    pub(super) balance: bool,
    /// The definite content height of the container, if it has one.
    pub(super) height: Option<f64>,
    pub(super) column_height: Option<f64>,
    pub(super) wrap: bool,
}

impl Spec {
    fn new(
        facts: &NodeFacts,
        container: &ContainerFacts,
        (count, width): (usize, f64),
        height: Option<f64>,
    ) -> Result<Self, String> {
        let style = &facts.style;
        if style.column_height_unresolved {
            return Err("multicol unresolved: columnHeight is not a pixel length".to_owned());
        }
        let column_height = style.column_height;
        if column_height.is_some() && height.is_some() {
            return Err(
                "multicol unresolved: columnHeight together with a definite height is not measured"
                    .to_owned(),
            );
        }
        let balance = !matches!(container.fill.as_deref(), Some("auto"));
        if !balance && height.is_none() && column_height.is_none() {
            return Err(
                "multicol unresolved: column-fill auto without a definite column height".to_owned(),
            );
        }
        // Multi-column 2 §3.2: `auto` wraps when `column-height` is not `auto`.
        let wrap = column_height.is_some() && style.column_wrap.as_deref() != Some("nowrap");
        Ok(Self {
            count: count.max(1),
            width,
            gap: container.gap,
            row_gap: style.row_gap.max(0.0),
            balance,
            height,
            column_height,
            wrap,
        })
    }
}

/// The plan of a laid-out multi-column container. `None` when `node` is not one, or has
/// one column or nothing to fragment.
pub(super) fn layout_container(node: &BoxNode, facts: &Facts) -> Option<Result<Plan, String>> {
    let own = facts.get(&node.id)?;
    let container = own.container.as_ref()?;
    let content_width = (node.width
        - node.border.left
        - node.border.right
        - node.padding.left
        - node.padding.right)
        .max(0.0);
    let content_height = (node.height
        - node.border.top
        - node.border.bottom
        - node.padding.top
        - node.padding.bottom)
        .max(0.0);
    let (count, width) = multicol_column_count_width(
        content_width,
        container.count,
        container.width,
        container.gap,
    )?;
    if count <= 1 || (node.children.is_empty() && node.text_lines.is_empty()) {
        return None;
    }
    // A `maxHeight` that holds the container below its balanced height is a definite column
    // height: Chrome 160 makes more columns of that height instead of overflowing downwards.
    // Without column balancing the columns would fill the unclamped height first, which is
    // not measured, so that case stays unresolved.
    let limited = container.max_height && !matches!(container.fill.as_deref(), Some("auto"));
    let height = (container.definite_height || limited).then_some(content_height);
    Some(Spec::new(own, container, (count, width), height).and_then(|spec| plan(node, facts, spec)))
}

const EPS: f64 = 0.0001;

#[derive(Clone, Debug)]
struct Atom {
    /// Where the content of the atom starts and the room it needs ends, in flow coordinates.
    top: f64,
    bottom: f64,
    /// Where a column that starts with this atom starts: the top of the outermost box that
    /// starts with it, so a break before a box's first line is a break before the box.
    start: f64,
    /// Breakable anywhere (an empty block box with a height).
    slice: bool,
    /// The block container whose line this is, and the line index in it.
    line: Option<(usize, usize)>,
    forced: bool,
    avoid: bool,
    /// The largest top margin of the boxes that start with the atom, which a column that
    /// starts at it after a forced break keeps (CSS Fragmentation 3 §5.2).
    margin_top: f64,
    /// The largest bottom margin of the boxes that end with it: the collapsed margin the
    /// content of a run ending here still takes room for.
    margin_bottom: f64,
    /// The cloned block-start edges (border and padding) of the `boxDecorationBreak: clone`
    /// boxes around the atom: of those that start before it, and of all of them. A column
    /// that starts at the atom, or inside it, starts with them.
    clone_top: f64,
    clone_top_all: f64,
    /// The cloned block-end edges of the clone boxes around it: of those that do not end
    /// with it, and of all of them. A column that ends after it, or inside it, keeps room
    /// for them.
    clone_bottom: f64,
    clone_bottom_all: f64,
    /// A box kept whole only by `breakInside: avoid`, which Chrome 160 splits after all when
    /// it does not fit in an empty column.
    avoid_only: bool,
}

impl Atom {
    fn new(top: f64, bottom: f64, slice: bool, line: Option<(usize, usize)>) -> Self {
        Self {
            top,
            bottom,
            start: top,
            slice,
            line,
            forced: false,
            avoid: false,
            margin_top: 0.0,
            margin_bottom: 0.0,
            clone_top: 0.0,
            clone_top_all: 0.0,
            clone_bottom: 0.0,
            clone_bottom_all: 0.0,
            avoid_only: false,
        }
    }
}

#[derive(Clone, Debug)]
struct LineOwner {
    first: usize,
    last: usize,
    orphans: usize,
    widows: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum SpanKind {
    /// Moved with its whole subtree into one column.
    Whole,
    Block,
}

#[derive(Clone, Debug)]
struct Span {
    top: f64,
    bottom: f64,
    atoms: Option<(usize, usize)>,
    /// A forced break comes between this box and the content before it.
    after_forced: bool,
    kind: SpanKind,
    /// The cloned block-start and block-end edges of the clone boxes around this one.
    outer_clone: (f64, f64),
}

#[derive(Clone, Debug)]
enum Segment {
    Set {
        first: usize,
        end: usize,
        base: f64,
    },
    Spanner {
        id: String,
        top: f64,
        margin: EdgeSizes,
    },
}

#[derive(Default)]
struct Flow {
    atoms: Vec<Atom>,
    owners: Vec<LineOwner>,
    spans: BTreeMap<String, Span>,
    /// Atom index of each line of each line container, keyed by box id and line index.
    lines: BTreeMap<String, BTreeMap<usize, usize>>,
    segments: Vec<Segment>,
    pending_forced: bool,
    pending_avoid: bool,
    /// The height of a column when it is given.
    column: Option<f64>,
    /// The first and last atom of each `breakInside: avoid` box taller than a column: no
    /// break comes inside it while one before it is possible.
    kept: Vec<(usize, usize)>,
}

const POSITIONED: &str =
    "multicol unresolved: floats and positioned boxes inside columns are not laid out yet";

/// Whether `node` or a box inside it is absolutely positioned.
fn has_out_of_flow_box(node: &BoxNode, facts: &Facts) -> bool {
    facts.get(&node.id).is_some_and(|facts| facts.out_of_flow)
        || node
            .children
            .iter()
            .any(|child| has_out_of_flow_box(child, facts))
}

fn content_origin(node: &BoxNode) -> (f64, f64) {
    (
        node.x + node.border.left + node.padding.left,
        node.y + node.border.top + node.padding.top,
    )
}

impl Flow {
    /// The first atom of a kept box that a column starting with atom `first` would cut by a
    /// break just before `at` or, with `inside`, in the middle of it.
    fn cut_box(&self, first: usize, at: usize, inside: bool) -> Option<usize> {
        self.kept
            .iter()
            .filter(|(start, end)| first < *start && *start <= at && at <= *end)
            .map(|(start, _)| *start)
            .filter(|start| inside || *start < at)
            .min()
    }

    /// Whether a box that is split only because it is taller than a column starts in the
    /// atoms `first..end` from flow position `start`. The columns are as tall as they can be
    /// then; one that is already split does not count (Chrome 161).
    fn starts_kept(&self, (first, end): (usize, usize), start: f64) -> bool {
        self.kept
            .iter()
            .any(|&(at, _)| first <= at && at < end && self.atoms[at].start >= start - EPS)
    }

    fn push(&mut self, mut atom: Atom) {
        atom.forced |= std::mem::take(&mut self.pending_forced);
        atom.avoid |= std::mem::take(&mut self.pending_avoid);
        self.atoms.push(atom);
    }

    /// The lines of `node` as atoms. An absolutely positioned box among the boxes of the lines
    /// would not move with its line or its containing block, so it is refused.
    fn push_lines(&mut self, node: &BoxNode, origin_y: f64, facts: &Facts) -> Result<(), String> {
        if node
            .children
            .iter()
            .any(|child| has_out_of_flow_box(child, facts))
        {
            return Err(POSITIONED.to_owned());
        }
        let facts = facts.get(&node.id);
        let mut groups: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        for line in &node.text_lines {
            let top = node.y + line.y - origin_y;
            let bottom = top + line.height;
            groups
                .entry(line.line)
                .and_modify(|(low, high)| {
                    *low = low.min(top);
                    *high = high.max(bottom);
                })
                .or_insert((top, bottom));
        }
        if groups.is_empty() {
            return Ok(());
        }
        let owner = self.owners.len();
        let first = self.atoms.len();
        let style = facts.map(|facts| &facts.style);
        let mut indexes = BTreeMap::new();
        for (position, (line, (top, bottom))) in groups.into_iter().enumerate() {
            indexes.insert(line, self.atoms.len());
            self.push(Atom::new(top, bottom, false, Some((owner, position))));
        }
        self.owners.push(LineOwner {
            first,
            last: self.atoms.len() - 1,
            orphans: style.map_or(2, |style| style.orphans),
            widows: style.map_or(2, |style| style.widows),
        });
        self.lines.insert(node.id.clone(), indexes);
        Ok(())
    }

    /// Adds the breaks asked for before or after a box to the next atom.
    fn ask_break(&mut self, value: Option<&str>) {
        self.pending_forced |= forces_column_break(value);
        self.pending_avoid |= avoids_break(value);
    }

    /// Gives the edges of a box to its first and last atom.
    fn add_box_edges(
        &mut self,
        (first, last): (usize, usize),
        (top, bottom): (f64, f64),
        margin: &EdgeSizes,
    ) {
        let atom = &mut self.atoms[first];
        atom.start = atom.start.min(top);
        atom.margin_top = atom.margin_top.max(margin.top);
        let atom = &mut self.atoms[last];
        atom.bottom = atom.bottom.max(bottom);
        atom.margin_bottom = atom.margin_bottom.max(margin.bottom);
    }

    /// Makes room in every atom of a box for the edges that `box-decoration-break: clone`
    /// repeats in each column.
    fn add_cloned_edges(&mut self, (first, last): (usize, usize), edges: (f64, f64)) {
        for (index, atom) in self.atoms[first..=last].iter_mut().enumerate() {
            atom.clone_top_all += edges.0;
            atom.clone_bottom_all += edges.1;
            if index > 0 {
                atom.clone_top += edges.0;
            }
            if first + index < last {
                atom.clone_bottom += edges.1;
            }
        }
    }

    fn visit(
        &mut self,
        node: &BoxNode,
        origin_y: f64,
        facts: &Facts,
        outer_clone: (f64, f64),
    ) -> Result<(), String> {
        let defaults = NodeFacts::default();
        let own = facts.get(&node.id).unwrap_or(&defaults);
        let replaced = node.tag.as_deref().is_some_and(replaced_element_tag);
        own.check_in_columns(node, replaced)?;
        let top = node.y - origin_y;
        let bottom = top + node.height;
        self.ask_break(own.style.break_before.as_deref());
        let after_forced = self.pending_forced;
        let first = self.atoms.len();
        let edges = (
            node.border.top + node.padding.top,
            node.padding.bottom + node.border.bottom,
        );
        let inner_clone = if own.style.clone {
            (outer_clone.0 + edges.0, outer_clone.1 + edges.1)
        } else {
            outer_clone
        };
        let split = own.flows() && self.column.is_some_and(|column| node.height > column + EPS);
        let avoid_inside = own.avoids_break_inside() && !split;
        let kind = if avoid_inside || replaced || own.scrolls {
            let mut atom = Atom::new(top, bottom, false, None);
            atom.avoid_only = avoid_inside && !replaced && !own.scrolls;
            self.push(atom);
            SpanKind::Whole
        } else {
            if node.text_lines.is_empty() {
                for child in &node.children {
                    self.visit(child, origin_y, facts, inner_clone)?;
                }
            } else {
                self.push_lines(node, origin_y, facts)?;
            }
            SpanKind::Block
        };
        let content_bottom = bottom - node.padding.bottom - node.border.bottom;
        if kind == SpanKind::Block
            && self.atoms.len() > first
            && let Some(last) = self.atoms.last().map(|atom| atom.bottom)
            && last < content_bottom - EPS
        {
            // The empty part of a box taller than its content breaks anywhere, and its end
            // edges go with the rest of it (measured in Chrome 159).
            self.push(Atom::new(last, bottom, true, None));
        }
        if self.atoms.len() == first && node.height > EPS {
            self.push(Atom::new(top, bottom, true, None));
        }
        let atoms = (self.atoms.len() > first).then(|| (first, self.atoms.len() - 1));
        if let Some(atoms) = atoms {
            if split && own.avoids_break_inside() && kind == SpanKind::Block {
                self.kept.push(atoms);
            }
            self.add_box_edges(atoms, (top, bottom), &own.margin);
            if own.style.clone && kind == SpanKind::Block {
                self.add_cloned_edges(atoms, edges);
            }
        }
        self.ask_break(own.style.break_after.as_deref());
        if self.spans.contains_key(&node.id) {
            return Err(
                "multicol unresolved: box ids inside the columns are not unique".to_owned(),
            );
        }
        self.spans.insert(
            node.id.clone(),
            Span {
                top,
                bottom,
                atoms,
                after_forced,
                kind,
                outer_clone,
            },
        );
        Ok(())
    }
}

/// Collect the flow of a container's content: its atoms and column sets.
fn collect(container: &BoxNode, facts: &Facts, column: Option<f64>) -> Result<Flow, String> {
    let (_, origin_y) = content_origin(container);
    let mut flow = Flow {
        column,
        ..Flow::default()
    };
    let mut set_first = 0;
    let mut base = 0.0;
    if !container.text_lines.is_empty() {
        flow.push_lines(container, origin_y, facts)?;
        // The container's own lines carry its inline boxes; nothing else is in its flow.
    } else {
        for child in &container.children {
            let child_facts = facts.get(&child.id);
            if child_facts.is_some_and(|facts| facts.span_all) {
                flow.segments.push(Segment::Set {
                    first: set_first,
                    end: flow.atoms.len(),
                    base,
                });
                let margin = child_facts.map(|facts| facts.margin).unwrap_or_default();
                flow.segments.push(Segment::Spanner {
                    id: child.id.clone(),
                    top: child.y - origin_y,
                    margin,
                });
                flow.pending_forced = false;
                flow.pending_avoid = false;
                set_first = flow.atoms.len();
                // The next set starts at the margin edge of its first box, whose top margin
                // stays inside the set (measured in Chrome 159).
                base = f64::NAN;
                continue;
            }
            if base.is_nan() {
                base = child.y - origin_y - collapsed_top_margin(child, facts);
            }
            flow.visit(child, origin_y, facts, (0.0, 0.0))?;
        }
    }
    if base.is_nan() {
        base = flow.atoms.last().map_or(0.0, |atom| atom.bottom);
    }
    flow.segments.push(Segment::Set {
        first: set_first,
        end: flow.atoms.len(),
        base,
    });
    Ok(flow)
}

/// The top margin of `node` with those of its first children that collapse through its top
/// (CSS 2.1 §8.3.1): a child that starts at the top of a box with no top border or padding.
/// Layout has already placed `node` below the collapsed margin.
fn collapsed_top_margin(node: &BoxNode, facts: &Facts) -> f64 {
    let own = facts.get(&node.id).map_or(0.0, |facts| facts.margin.top);
    let through = node.border.top <= EPS && node.padding.top <= EPS && node.text_lines.is_empty();
    match node.children.first() {
        Some(child) if through && (child.y - node.y).abs() <= EPS => {
            own.max(collapsed_top_margin(child, facts))
        }
        Some(_) | None => own,
    }
}

/// One column: the atoms `first..end` from flow position `start`. A split slice is the last
/// atom of one column and the first of the next.
#[derive(Clone, Debug)]
struct Column {
    first: usize,
    end: usize,
    start: f64,
    /// How far below the column top the flow position `start` is: the cloned edges.
    offset: f64,
    /// How much more height would have let the next atom fit in this column.
    shortage: Option<f64>,
    /// The column's only atom does not fit in it.
    overflow: bool,
    /// The break after the column breaks `orphans` or an `avoid`, because no earlier break
    /// keeps them. Balancing stretches the columns then, like Chrome.
    violation: bool,
}

/// Where a column that starts at `atom` starts in the flow. After a forced break the box
/// keeps its own top margin, and the margins that collapse through it from its first
/// children; after an unforced break the margin is truncated (CSS Fragmentation 3 §5.2,
/// measured in Chrome 160).
fn column_start(atom: &Atom) -> f64 {
    if atom.forced {
        atom.start - atom.margin_top
    } else {
        atom.start
    }
}

fn allowed_break(flow: &Flow, column_first: usize, at: usize) -> bool {
    let atom = &flow.atoms[at];
    if atom.avoid {
        return false;
    }
    if let (Some((owner, _)), Some((previous_owner, _))) = (atom.line, flow.atoms[at - 1].line)
        && owner == previous_owner
    {
        let owner = &flow.owners[owner];
        let before = at - column_first.max(owner.first);
        let after = owner.last + 1 - at;
        // Chrome 160 gives up widows, not orphans, when a paragraph has too few lines for
        // both: 3 lines with orphans 2 and widows 2 break 2|1.
        return before >= owner.orphans && (after >= owner.widows || before == owner.orphans);
    }
    true
}

/// Cut `flow.atoms[first..end]` into columns of `height`, starting at flow position `start`.
/// `limit` stops after that many columns; the rest of the atoms are left.
fn fragment(
    flow: &Flow,
    (first, end): (usize, usize),
    start: f64,
    height: f64,
    limit: Option<usize>,
) -> (Vec<Column>, (usize, f64, f64)) {
    fragment_from(flow, (first, end), (start, 0.0), height, limit)
}

/// [`fragment`] from flow position `start` shown `offset` below the first column's top.
fn fragment_from(
    flow: &Flow,
    (first, end): (usize, usize),
    (start, offset): (f64, f64),
    height: f64,
    limit: Option<usize>,
) -> (Vec<Column>, (usize, f64, f64)) {
    let mut columns = Vec::new();
    let mut index = first;
    let mut start = start;
    let mut offset = offset;
    while index < end && limit.is_none_or(|limit| columns.len() < limit) {
        let bottom = start + height - offset;
        let forced = |at: usize| at > index && at < end && flow.atoms[at].forced;
        // `fit` ends the atoms that fit with the room their cloned end edges need.
        let mut next = index;
        let mut fit = index;
        while next < end {
            let atom = &flow.atoms[next];
            if forced(next) || atom.bottom > bottom + EPS {
                break;
            }
            next += 1;
            if atom.bottom + atom.clone_bottom <= bottom + EPS || next == end {
                fit = next;
            }
        }
        if fit < end
            && flow.atoms[fit].slice
            && !forced(fit)
            && flow.cut_box(index, fit, true).is_none()
        {
            let atom = &flow.atoms[fit];
            let split = bottom - atom.clone_bottom_all;
            if atom.top.max(start) < split - EPS && split < atom.bottom - EPS {
                // Break inside the slice: it continues at the top of the next column.
                columns.push(Column {
                    first: index,
                    end: fit + 1,
                    start,
                    offset,
                    shortage: None,
                    overflow: false,
                    violation: false,
                });
                index = fit;
                start = split;
                offset = atom.clone_top_all;
                continue;
            }
        }
        let shortage = (fit < end && !forced(fit))
            .then(|| flow.atoms[fit].bottom + flow.atoms[fit].clone_bottom - bottom)
            .filter(|shortage| *shortage > EPS);
        let overflow = fit == index;
        let mut violation = false;
        if overflow {
            // Nothing fits: the atom overflows its column.
            fit = index + 1;
        } else if let Some(before) = flow.cut_box(index, fit, false).filter(|_| !forced(fit)) {
            fit = before;
        } else if fit < end && !forced(fit) && !allowed_break(flow, index, fit) {
            match (index + 1..fit)
                .rev()
                .find(|at| allowed_break(flow, index, *at))
            {
                Some(better) => fit = better,
                None => violation = true,
            }
        }
        columns.push(Column {
            first: index,
            end: fit,
            start,
            offset,
            shortage,
            overflow,
            violation,
        });
        index = fit;
        if index < end {
            start = column_start(&flow.atoms[index]);
            offset = flow.atoms[index].clone_top;
        }
    }
    (columns, (index, start, offset))
}

/// The column height Chrome balances a column set to (see the module documentation).
fn balanced_height(
    flow: &Flow,
    range: (usize, usize),
    (base, offset): (f64, f64),
    count: usize,
) -> f64 {
    let (first, end) = range;
    if first >= end {
        return 0.0;
    }
    if flow.starts_kept(range, base) {
        return f64::INFINITY;
    }
    // The runs of content between forced breaks.
    let mut runs: Vec<(f64, usize)> = Vec::new();
    // A run ends with the collapsed bottom margin of its last box, which is inside the
    // multi-column container (Chrome 160: 4 lines and a 16px margin balance to 48). It is
    // only part of the first guess; the columns need not fit it.
    let mut run_start = base;
    let run_end = |atom: &Atom| atom.bottom + atom.margin_bottom.max(0.0);
    for index in first..end {
        let atom = &flow.atoms[index];
        if index > first && atom.forced {
            runs.push((run_end(&flow.atoms[index - 1]) - run_start, 0));
            run_start = column_start(atom);
        }
    }
    runs.push((run_end(&flow.atoms[end - 1]) - run_start, 0));
    for _ in runs.len()..count {
        if let Some(run) = runs
            .iter_mut()
            .max_by(|a, b| (a.0 / (a.1 + 1) as f64).total_cmp(&(b.0 / (b.1 + 1) as f64)))
        {
            run.1 += 1;
        }
    }
    let mut height = runs
        .iter()
        .map(|(height, breaks)| height / (breaks + 1) as f64)
        .fold(0.0f64, f64::max);
    if runs.len() > count {
        return height;
    }
    for _ in 0..1000 {
        let (columns, _) = fragment_from(flow, range, (base, offset), height, None);
        if columns.len() <= count
            && !columns
                .iter()
                .any(|column| column.overflow || column.violation)
        {
            return height;
        }
        let Some(stretch) = columns
            .iter()
            .take(count)
            .filter_map(|column| column.shortage)
            .reduce(f64::min)
        else {
            return height;
        };
        height += stretch;
    }
    height
}

/// One laid-out column: where it is and which flow position its top shows.
#[derive(Clone, Debug)]
struct Placed {
    first: usize,
    end: usize,
    start: f64,
    offset: f64,
    /// Offset of the column's content box from the container's content box.
    x: f64,
    y: f64,
    height: f64,
    index_in_row: usize,
}

impl Placed {
    /// Whether the flow position `top` is not below the end of the column.
    fn holds(&self, top: f64) -> bool {
        top - self.start + self.offset <= self.height + EPS
    }
}

/// The layout of a container's columns.
#[derive(Clone, Debug)]
pub(super) struct Plan {
    flow_atoms: Vec<Atom>,
    spans: BTreeMap<String, Span>,
    lines: BTreeMap<String, BTreeMap<usize, usize>>,
    columns: Vec<Placed>,
    /// Where each spanner goes: its id and its new top, relative to the content box.
    spanners: Vec<(String, f64, f64)>,
    /// The rows of columns: top, height and the columns in the row.
    rows: Vec<(f64, f64, Vec<usize>)>,
    /// The last segment is a column set, not a spanner: its rules reach the content bottom.
    ends_with_set: bool,
    pub(super) height: f64,
    spec: Spec,
}

/// Chrome 160 splits a box kept whole by `breakInside: avoid` when it does not fit in an
/// empty column. That is laid out for boxes of blocks taller than the whole container, not
/// for the shorter columns after a spanner or for other boxes.
fn refuse_overflowing_avoid(flow: &Flow, rows: &[(f64, f64, Vec<Column>)]) -> Result<(), String> {
    let overflowing = rows
        .iter()
        .flat_map(|(_, _, columns)| columns)
        .any(|column| column.overflow && flow.atoms[column.first].avoid_only);
    if overflowing {
        return Err(
            "multicol unresolved: this breakInside: avoid box is taller than its column and split by Chrome, which is not laid out yet"
                .to_owned(),
        );
    }
    Ok(())
}

fn place_set(
    flow: &Flow,
    range: (usize, usize),
    base: f64,
    top: f64,
    spec: &Spec,
    plan: &mut Plan,
) -> Result<f64, String> {
    if range.0 >= range.1 {
        return Ok(0.0);
    }
    // A later column set has the height the sets and spanners before it left.
    let row_limit = spec
        .column_height
        .or(spec.height.map(|height| (height - top).max(0.0)));
    // The height of each row, the height its columns are filled to, and its columns.
    let mut rows: Vec<(f64, f64, Vec<Column>)> = Vec::new();
    if spec.wrap {
        let height = row_limit.unwrap_or(f64::INFINITY);
        let mut index = range.0;
        let mut start = (base, 0.0);
        let mut guard = 0;
        while index < range.1 {
            guard += 1;
            if guard > 10_000 {
                return Err("multicol unresolved: too many rows of columns".to_owned());
            }
            let (rest, _) = fragment_from(flow, (index, range.1), start, height, None);
            if rest.len() <= spec.count {
                let filled = if spec.balance {
                    balanced_height(flow, (index, range.1), start, spec.count).min(height)
                } else {
                    height
                };
                let (row, _) = fragment_from(flow, (index, range.1), start, filled, None);
                rows.push((height, filled, row));
                break;
            }
            let (row, (next, next_start, next_offset)) =
                fragment_from(flow, (index, range.1), start, height, Some(spec.count));
            if row.is_empty() {
                break;
            }
            index = next;
            start = (next_start, next_offset);
            rows.push((height, height, row));
        }
    } else {
        let height = match (spec.balance, row_limit) {
            (true, Some(limit)) => balanced_height(flow, range, (base, 0.0), spec.count).min(limit),
            (true, None) => balanced_height(flow, range, (base, 0.0), spec.count),
            (false, Some(limit)) => limit,
            (false, None) => {
                return Err(
                    "multicol unresolved: column-fill auto without a definite column height"
                        .to_owned(),
                );
            }
        };
        let row_height = spec.column_height.unwrap_or(height);
        let (columns, _) = fragment(flow, range, base, height, None);
        rows.push((row_height, row_height, columns));
    }
    refuse_overflowing_avoid(flow, &rows)?;
    let mut y = top;
    let mut total = 0.0;
    for (row_index, (row_height, filled, columns)) in rows.into_iter().enumerate() {
        if row_index > 0 {
            y += spec.row_gap;
            total += spec.row_gap;
        }
        let mut indexes = Vec::new();
        for (index_in_row, column) in columns.into_iter().enumerate() {
            indexes.push(plan.columns.len());
            plan.columns.push(Placed {
                first: column.first,
                end: column.end,
                start: column.start,
                offset: column.offset,
                x: index_in_row as f64 * (spec.width + spec.gap),
                y,
                height: filled,
                index_in_row,
            });
        }
        plan.rows.push((y, row_height, indexes));
        y += row_height;
        total += row_height;
    }
    Ok(total)
}

/// Lay out the columns of `container`, a laid-out box whose children were laid out in one
/// column of `spec.width`.
pub(super) fn plan(container: &BoxNode, facts: &Facts, spec: Spec) -> Result<Plan, String> {
    let flow = collect(container, facts, spec.column_height.or(spec.height))?;
    let mut plan = Plan {
        flow_atoms: Vec::new(),
        spans: BTreeMap::new(),
        lines: BTreeMap::new(),
        columns: Vec::new(),
        spanners: Vec::new(),
        rows: Vec::new(),
        ends_with_set: matches!(flow.segments.last(), Some(Segment::Set { .. })),
        height: 0.0,
        spec: spec.clone(),
    };
    let mut y = 0.0;
    // The bottom margin of the last spanner. It collapses with the top margin of a spanner
    // right after it (Chrome 160: 30px and 12px give 30), never with column content.
    let mut after_spanner: Option<f64> = None;
    for segment in &flow.segments {
        match segment {
            Segment::Set { first, end, base } => {
                if first < end {
                    y += after_spanner.take().unwrap_or(0.0);
                }
                y += place_set(&flow, (*first, *end), *base, y, &spec, &mut plan)?;
            }
            Segment::Spanner { id, top, margin } => {
                let Some(span) = container.children.iter().find(|child| &child.id == id) else {
                    continue;
                };
                let top_margin = margin.top.max(0.0);
                y += after_spanner
                    .take()
                    .map_or(top_margin, |bottom| bottom.max(top_margin));
                plan.spanners.push((id.clone(), *top, y));
                y += span.height;
                after_spanner = Some(margin.bottom.max(0.0));
            }
        }
    }
    y += after_spanner.unwrap_or(0.0);
    if let (Some(height), false) = (spec.height, spec.wrap) {
        let overflow = plan
            .columns
            .iter()
            .any(|column| column.index_in_row >= spec.count);
        if overflow && spec.balance && height <= EPS {
            return Err("multicol unresolved: no room for any column".to_owned());
        }
    }
    plan.height = y;
    plan.flow_atoms = flow.atoms;
    plan.spans = flow.spans;
    plan.lines = flow.lines;
    Ok(plan)
}

impl Plan {
    /// The first and last column of a box. One without height where a column ends is still in
    /// that column when it fits there and no forced break comes before it (measured in
    /// Chrome 159).
    fn columns_of(&self, span: &Span) -> Option<(usize, usize)> {
        match span.atoms {
            Some((first, last)) => {
                let start = self
                    .columns
                    .iter()
                    .position(|column| column.first <= first && first < column.end)?;
                let end = self
                    .columns
                    .iter()
                    .rposition(|column| column.first <= last && last < column.end)?;
                Some((start, end))
            }
            None => {
                let index = self
                    .columns
                    .iter()
                    .rposition(|column| column.start <= span.top + EPS)
                    .or_else(|| (!self.columns.is_empty()).then_some(0))?;
                let column = &self.columns[index];
                let at_break = column.index_in_row > 0
                    && (column.start - span.top).abs() <= EPS
                    && !span.after_forced;
                let index = match index.checked_sub(1) {
                    Some(before) if at_break && self.columns[before].holds(span.top) => before,
                    Some(_) | None => index,
                };
                Some((index, index))
            }
        }
    }

    /// How far content in `column` moves from where the one-column flow put it.
    fn delta(&self, column: usize) -> (f64, f64) {
        let placed = &self.columns[column];
        (placed.x, placed.y + placed.offset - placed.start)
    }

    fn line_column(&self, id: &str, line: usize) -> Option<usize> {
        let atom = *self.lines.get(id)?.get(&line)?;
        self.columns
            .iter()
            .position(|column| column.first <= atom && atom < column.end)
    }

    /// The gaps between adjacent columns that both have content, for column rules. The
    /// rules of the last row of a final column set run to `bottom`, the content height of the
    /// laid-out container, as in Chrome 160 when a definite or minimum height leaves room
    /// below the balanced columns; a set followed by a spanner keeps its own height.
    fn gaps(&self, origin: (f64, f64), bottom: f64) -> Vec<GapSegment> {
        let mut out = Vec::new();
        let last = self
            .rows
            .len()
            .checked_sub(1)
            .filter(|_| self.ends_with_set);
        for (index, (top, height, columns)) in self.rows.iter().enumerate() {
            let height = if Some(index) == last {
                height.max(bottom - top)
            } else {
                *height
            };
            for pair in columns.windows(2) {
                let left = &self.columns[pair[0]];
                out.push(GapSegment {
                    axis: GapAxis::Column,
                    x: origin.0 + left.x + self.spec.width,
                    y: origin.1 + top,
                    width: self.spec.gap,
                    height,
                    cells: Vec::new(),
                });
            }
        }
        out
    }
}

use crate::{GapAxis, GapSegment};

/// Move the content of `container` into its columns.
pub(super) fn apply(container: &mut BoxNode, plan: &Plan) {
    let origin_x = container.x + container.border.left + container.padding.left;
    let origin_y = container.y + container.border.top + container.padding.top;
    let origin = (origin_x, origin_y);
    let bottom = container.height
        - container.border.top
        - container.border.bottom
        - container.padding.top
        - container.padding.bottom;
    container.gaps = plan.gaps(origin, bottom);
    if !container.text_lines.is_empty() {
        move_lines(container, plan, origin, (0.0, 0.0));
        return;
    }
    for child in &mut container.children {
        if let Some((_, from, to)) = plan.spanners.iter().find(|(id, _, _)| id == &child.id) {
            translate_tree(child, 0.0, to - from);
            continue;
        }
        apply_box(child, plan, origin);
    }
}

/// Move the lines of a line container, and the inline boxes on them, into their columns.
/// `shift` is how far the container itself moved.
fn move_lines(node: &mut BoxNode, plan: &Plan, origin: (f64, f64), shift: (f64, f64)) {
    let id = node.id.clone();
    for line in &mut node.text_lines {
        let Some(column) = plan.line_column(&id, line.line) else {
            continue;
        };
        let (dx, dy) = plan.delta(column);
        let (dx, dy) = (dx - shift.0, dy - shift.1);
        line.x += dx;
        line.y += dy;
        line.baseline += dy;
        if let Some(marker) = &mut line.marker_symbol {
            marker.x += dx;
            marker.y += dy;
        }
    }
    let line_tops: Vec<(usize, f64, f64)> = plan
        .lines
        .get(&id)
        .map(|lines| {
            lines
                .iter()
                .map(|(line, atom)| {
                    let atom = &plan.flow_atoms[*atom];
                    (*line, atom.top, atom.bottom)
                })
                .collect()
        })
        .unwrap_or_default();
    for child in &mut node.children {
        if child.inline_fragments.is_empty() {
            // An atomic inline: it moves with the line its middle is on.
            let middle = child.y + child.height / 2.0 - origin.1;
            let line = line_tops
                .iter()
                .find(|(_, top, bottom)| *top <= middle && middle <= *bottom)
                .or_else(|| line_tops.first())
                .map(|(line, _, _)| *line);
            if let Some(column) = line.and_then(|line| plan.line_column(&id, line)) {
                let (dx, dy) = plan.delta(column);
                translate_tree(child, dx, dy);
            }
            continue;
        }
        let (x, y) = (child.x, child.y);
        let mut rects: Vec<(f64, f64, f64, f64)> = Vec::new();
        for fragment in &mut child.inline_fragments {
            let (dx, dy) = plan
                .line_column(&id, fragment.line)
                .map_or((0.0, 0.0), |column| plan.delta(column));
            rects.push((
                x + fragment.x + dx,
                y + fragment.y + dy,
                fragment.width,
                fragment.height,
            ));
        }
        let left = rects.iter().map(|r| r.0).fold(f64::INFINITY, f64::min);
        let top = rects.iter().map(|r| r.1).fold(f64::INFINITY, f64::min);
        let right = rects
            .iter()
            .map(|r| r.0 + r.2)
            .fold(f64::NEG_INFINITY, f64::max);
        let bottom = rects
            .iter()
            .map(|r| r.1 + r.3)
            .fold(f64::NEG_INFINITY, f64::max);
        if left.is_finite() && top.is_finite() {
            for (fragment, rect) in child.inline_fragments.iter_mut().zip(&rects) {
                fragment.x = rect.0 - left;
                fragment.y = rect.1 - top;
            }
            child.x = left;
            child.y = top;
            child.width = right - left;
            child.height = bottom - top;
        }
    }
}

fn apply_box(node: &mut BoxNode, plan: &Plan, origin: (f64, f64)) {
    let Some(span) = plan.spans.get(&node.id) else {
        return;
    };
    let Some((first, last)) = plan.columns_of(span) else {
        return;
    };
    if first == last || span.kind == SpanKind::Whole {
        let (dx, dy) = plan.delta(first);
        translate_tree(node, dx, dy);
        return;
    }
    let mut fragments = Vec::new();
    for (column, placed) in plan.columns.iter().enumerate().take(last + 1).skip(first) {
        let top = if column == first {
            span.top - placed.start + placed.offset
        } else {
            span.outer_clone.0
        };
        let bottom = if column == last {
            span.bottom - placed.start + placed.offset
        } else {
            placed.height - span.outer_clone.1
        };
        fragments.push(BoxArea {
            x: node.x + placed.x,
            y: origin.1 + placed.y + top,
            width: node.width,
            height: (bottom - top).max(0.0),
        });
    }
    let left = fragments.iter().map(|f| f.x).fold(f64::INFINITY, f64::min);
    let top = fragments.iter().map(|f| f.y).fold(f64::INFINITY, f64::min);
    let right = fragments
        .iter()
        .map(|f| f.x + f.width)
        .fold(f64::NEG_INFINITY, f64::max);
    let bottom = fragments
        .iter()
        .map(|f| f.y + f.height)
        .fold(f64::NEG_INFINITY, f64::max);
    let shift = (left - node.x, top - node.y);
    // Lines are relative to the box: move them by their column, less the box's own move.
    if !node.text_lines.is_empty() {
        move_lines(node, plan, origin, shift);
    }
    node.x = left;
    node.y = top;
    node.width = right - left;
    node.height = bottom - top;
    node.block_fragments = fragments
        .into_iter()
        .map(|fragment| BoxArea {
            x: fragment.x - left,
            y: fragment.y - top,
            ..fragment
        })
        .collect();
    if node.text_lines.is_empty() {
        for child in &mut node.children {
            apply_box(child, plan, origin);
        }
    }
}

/// Resolve what an in-flow child of a multi-column container resolves against its
/// containing block, the column, instead of the container (CSS Multi-column 1 §2):
/// percentage widths, margins and paddings, and auto margins of a box with a definite
/// width. An automatic width becomes the column width less the margins and edges.
/// Chrome 160 gives `width: 50%` in a 155px column 77.5px, and centres a 55px box with
/// `margin: 0 auto` at x 50. `Err` names a percentage inside `calc()`.
pub(super) fn fit_child_to_column(
    style: &mut Style,
    column: f32,
    width_auto: bool,
    border_box: bool,
) -> Result<(), String> {
    use taffy::CompactLength;
    let unresolved = || "multicol unresolved: a calc() percentage inside the columns".to_owned();
    let resolve = |raw: CompactLength| -> Result<Option<f32>, String> {
        match raw.tag() {
            CompactLength::PERCENT_TAG => Ok(Some(raw.value() * column)),
            CompactLength::LENGTH_TAG | CompactLength::AUTO_TAG => Ok(None),
            _ if raw.is_plain_calc() => Err(unresolved()),
            _ => Ok(None),
        }
    };
    if let Some(px) = resolve(style.size.width.into_raw())? {
        style.size.width = Dimension::length(px);
    }
    for side in [
        &mut style.min_size.width,
        &mut style.max_size.width,
        &mut style.margin.left,
        &mut style.margin.right,
        &mut style.margin.top,
        &mut style.margin.bottom,
    ] {
        if let Some(px) = resolve(side.into_raw())? {
            *side = LengthPercentageAuto::length(px);
        }
    }
    for side in [
        &mut style.padding.left,
        &mut style.padding.right,
        &mut style.padding.top,
        &mut style.padding.bottom,
    ] {
        if let Some(px) = resolve(side.into_raw())? {
            *side = LengthPercentage::length(px);
        }
    }
    let length = |raw: CompactLength| (raw.tag() == CompactLength::LENGTH_TAG).then(|| raw.value());
    let edges = [
        style.padding.left.into_raw(),
        style.padding.right.into_raw(),
        style.border.left.into_raw(),
        style.border.right.into_raw(),
    ]
    .into_iter()
    .map(|raw| length(raw).unwrap_or(0.0))
    .sum::<f32>();
    let margin = |raw: CompactLength| length(raw).unwrap_or(0.0);
    let (left, right) = (style.margin.left.into_raw(), style.margin.right.into_raw());
    if width_auto {
        let inside = column - margin(left) - margin(right) - if border_box { 0.0 } else { edges };
        style.size.width = Dimension::length(inside.max(0.0));
        return Ok(());
    }
    let Some(width) = length(style.size.width.into_raw()) else {
        return Ok(());
    };
    let outer = width + if border_box { 0.0 } else { edges };
    match (left.is_auto(), right.is_auto()) {
        (true, true) => {
            let each = ((column - outer) / 2.0).max(0.0);
            style.margin.left = LengthPercentageAuto::length(each);
            style.margin.right = LengthPercentageAuto::length(each);
        }
        (true, false) => {
            style.margin.left =
                LengthPercentageAuto::length((column - outer - margin(right)).max(0.0));
        }
        (false, true) => style.margin.right = LengthPercentageAuto::length(0.0),
        (false, false) => {}
    }
    Ok(())
}

pub(super) fn multicol_column_count_width(
    available_width: f64,
    count: Option<f64>,
    width: Option<f64>,
    gap: f64,
) -> Option<(usize, f64)> {
    if count.is_none() && width.is_none() {
        return None;
    }
    let denominator = (width.unwrap_or(0.0) + gap).max(0.0);
    let fit = if denominator <= 0.0 {
        1usize
    } else {
        (((available_width + gap) / denominator).floor() as isize).max(1) as usize
    };
    let count = match (count, width) {
        (Some(count), Some(_)) => (count.round() as usize).max(1).min(fit),
        (Some(count), None) => (count.round() as usize).max(1),
        (None, Some(_)) => fit,
        (None, None) => return None,
    };
    let width = (((available_width + gap) / count as f64) - gap).max(0.0);
    Some((count, width))
}
