//! Which boxes with `overflow-y: auto` are proven to have no vertical scrollbar.
//!
//! A bar shows only where the contents reach past the end of the box (CSS Overflow 3 §3.1).
//! A box whose height is that of its contents grows with them at every width, so what is in
//! its flow cannot reach past it, whatever the width and the heights inside are. What can:
//!
//! - a box in a parent with a height of its own, a positioned box, one that is moved, and one
//!   whose negative margin takes it out of its parent. Those count by where they are laid out,
//!   and only with a proven geometry;
//! - the text of a line that is lower than its font, and the parts of an inline box. Chrome 159
//!   counts both: 16px Arial in a `line-height` of 0.5 scrolls 12px in a box of 8px.
//!
//! The boxes inside an SVG never count (Chrome 159, also with `overflow: visible`). A box that
//! has a height of its own keeps its open question here, as does one with contents past its end:
//! its bar takes width from the contents, which nothing here lays out again.

use super::{Flat, containers, containing, flatten, scroller};
use crate::{
    engine::{
        container_units::{
            axis::ContainerAxis,
            sizing_proof::{atomic_parent_context_unproven, container_dimension_proven},
        },
        output::BoxNode,
        tree_build::{
            builder::Builder,
            record::{Record, record_geometry_unproven},
        },
    },
    measure::TextStyle,
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    prelude::{Display, FlexDirection, Style, TrackSizingFunction},
    style::{
        ExpandedDimension, ExpandedLengthPercentageAuto as Auto, FlexWrap, GridTemplateComponent,
    },
};

/// Lengths of the solver are `f32`.
const EPSILON: f64 = 0.01;

/// Settles the vertical scrollbar of every box that has none, in the finished layout of a page.
/// With `assume` it takes all that are open as absent.
pub(in crate::engine) fn settle_absent_bars(
    builder: &mut Builder<'_>,
    root: &BoxNode,
    assume: bool,
) {
    if !builder
        .records
        .iter()
        .any(|record| record.vertical_bar_open)
    {
        return;
    }
    if assume {
        for index in 0..builder.records.len() {
            if builder.records[index].vertical_bar_open {
                settle(builder, index);
            }
        }
        return;
    }
    let mut depths: Vec<(TextStyle, f64)> = Vec::new();
    for box_ in fitting_boxes(builder, root) {
        let fits = box_.lines.iter().all(|(baseline, style)| {
            baseline + depth_below(builder, &mut depths, style) <= box_.end + EPSILON
        });
        if fits {
            settle(builder, box_.record);
        }
    }
}

/// The box has no vertical scrollbar.
fn settle(builder: &mut Builder<'_>, index: usize) {
    let record = &mut builder.records[index];
    record.vertical_bar_open = false;
    record.scrollbar_inline_unknowns.clear();
    if let Some(risk) = builder.scrollbar_gutter_risks.get_mut(&record.model_id) {
        risk.inline = false;
    }
}

/// How far the text of a style reaches below its baseline. Another font for a character does
/// not count in Chrome.
fn depth_below(
    builder: &mut Builder<'_>,
    known: &mut Vec<(TextStyle, f64)>,
    style: &TextStyle,
) -> f64 {
    if let Some((_, depth)) = known.iter().find(|(seen, _)| seen == style) {
        return *depth;
    }
    let depth = match builder.measurer.first_available_font_metrics(style) {
        Some((_, descent)) => descent,
        // Without the font nobody knows where its text ends.
        None => f64::INFINITY,
    };
    known.push((style.clone(), depth));
    depth
}

/// A box whose contents fit, apart from its lines of text.
struct FittingBox {
    record: usize,
    /// The end of its padding box.
    end: f64,
    /// The baselines of the text it scrolls.
    lines: Vec<(f64, TextStyle)>,
}

fn fitting_boxes(builder: &Builder<'_>, root: &BoxNode) -> Vec<FittingBox> {
    let mut by_id = BTreeMap::new();
    let mut by_node = BTreeMap::new();
    for (index, record) in builder.records.iter().enumerate() {
        by_id.entry(record.model_id.as_str()).or_insert(index);
        by_node.insert(u64::from(record.taffy), index);
    }
    let records: BTreeMap<&str, &Record> = by_id
        .iter()
        .map(|(id, index)| (*id, &builder.records[*index]))
        .collect();
    let mut flat = Vec::new();
    flatten(root, None, &records, builder, &mut flat);
    containers(&mut flat);
    let mut page = Page {
        builder,
        by_node,
        at: flat
            .iter()
            .map(|item| by_id.get(item.node.id.as_str()).copied())
            .collect(),
        grows: vec![None; builder.records.len()],
    };
    let scrollers: Vec<Option<usize>> = {
        let around: Vec<_> = (0..flat.len()).map(|at| containing(&flat, at)).collect();
        (0..flat.len())
            .map(|at| scroller(&flat, &around, at))
            .collect()
    };
    let inside_replaced = inside_replaced(&flat);
    let open: Vec<(usize, usize)> = page
        .at
        .iter()
        .enumerate()
        .filter_map(|(at, record)| Some((at, (*record)?)))
        .filter(|(at, record)| flat[*at].container && builder.records[*record].vertical_bar_open)
        .collect();
    open.into_iter()
        .filter_map(|(at, record)| {
            if !page.grows(record) {
                return None;
            }
            let node = flat[at].node;
            let mut box_ = FittingBox {
                record,
                end: node.y + node.height - node.border.bottom - node.scrollbar.bottom,
                lines: Vec::new(),
            };
            box_.take_lines(node);
            // Parents come before what is in them.
            let mut held = vec![false; flat.len()];
            held[at] = true;
            for index in at + 1..flat.len() {
                if scrollers[index] != Some(at) || inside_replaced[index] {
                    continue;
                }
                held[index] = page.held(&flat, index, &held);
                if !held[index] && !page.ends_before(&flat, index, box_.end) {
                    return None;
                }
                if !flat[index].container {
                    if page
                        .record(index)
                        .is_some_and(|record| record.max_lines.is_some())
                    {
                        return None;
                    }
                    box_.take_lines(flat[index].node);
                }
            }
            Some(box_)
        })
        .collect()
}

impl FittingBox {
    fn take_lines(&mut self, node: &BoxNode) {
        self.lines.extend(
            node.text_lines
                .iter()
                .filter(|line| !line.holds_boxes())
                .map(|line| (node.y + line.baseline, line.style.clone())),
        );
    }
}

/// Whether each box is part of an element that shows its contents in a picture of its own.
fn inside_replaced(flat: &[Flat<'_>]) -> Vec<bool> {
    let mut inside: Vec<bool> = Vec::with_capacity(flat.len());
    for item in flat {
        let is = item.parent.is_some_and(|parent| {
            inside[parent]
                || matches!(
                    flat[parent].node.tag.as_deref(),
                    Some("svg" | "select" | "input" | "textarea")
                )
        });
        inside.push(is);
    }
    inside
}

struct Page<'a, 'b> {
    builder: &'a Builder<'b>,
    by_node: BTreeMap<u64, usize>,
    /// The record of each box of the tree.
    at: Vec<Option<usize>>,
    grows: Vec<Option<bool>>,
}

impl Page<'_, '_> {
    fn record(&self, at: usize) -> Option<&Record> {
        Some(&self.builder.records[self.at[at]?])
    }

    /// Whether the box ends in the flow of a parent that is as high as its contents and is held
    /// itself, so that it cannot end past the outermost of them.
    fn held(&mut self, flat: &[Flat<'_>], at: usize, held: &[bool]) -> bool {
        let (Some(index), Some(parent)) = (self.at[at], flat[at].parent) else {
            return false;
        };
        let record = &self.builder.records[index];
        let Ok(style) = self.builder.tree.style(record.taffy) else {
            return false;
        };
        let unmoved = match record.position.as_deref() {
            None | Some("static") => true,
            Some("relative") => {
                matches!(style.inset.top.expand(), Auto::Auto)
                    && matches!(style.inset.bottom.expand(), Auto::Auto)
            }
            Some(_) => false,
        };
        let in_flow = record.float.is_none()
            && !record.transformed
            && flat[at].node.placed_transform.is_none()
            && flat[at].margin.bottom >= 0.0
            && !known_open(record, &[sm::StyleProperty::MarginBottom]);
        let columns =
            |record: &Record| record.column_count.is_some() || record.column_width.is_some();
        unmoved
            && in_flow
            && held[parent]
            && !self.record(parent).is_none_or(columns)
            && self.at[parent].is_some_and(|parent| self.grows(parent))
    }

    /// Whether the box is laid out inside the first `end` pixels, with a proven geometry.
    fn ends_before(&self, flat: &[Flat<'_>], at: usize, end: f64) -> bool {
        let node = flat[at].node;
        let proven = match self.record(at) {
            Some(record) => !record_geometry_unproven(record) && !record.transformed,
            None => node.unresolved.is_empty(),
        };
        let below = node
            .inline_fragments
            .iter()
            .map(|part| node.y + part.y + part.height)
            .fold(node.y + node.height, f64::max);
        let margin = match flat[at].position {
            Some("absolute" | "fixed") => 0.0,
            _ => flat[at].margin.bottom.max(0.0),
        };
        proven && node.placed_transform.is_none() && below + margin <= end + EPSILON
    }

    /// Whether the height of a box is never less than its contents take.
    fn grows(&mut self, index: usize) -> bool {
        if let Some(known) = self.grows[index] {
            return known;
        }
        let answer = self.height_follows_contents(index);
        self.grows[index] = Some(answer);
        answer
    }

    fn height_follows_contents(&mut self, index: usize) -> bool {
        let record = &self.builder.records[index];
        let Ok(style) = self.builder.tree.style(record.taffy) else {
            return false;
        };
        let free = record.height_auto == Some(true)
            && container_dimension_proven(record, ContainerAxis::Block)
            && matches!(style.max_size.height.expand(), Auto::Auto)
            && style.aspect_ratio.is_none()
            && record.max_lines.is_none();
        if !free {
            return false;
        }
        if matches!(record.position.as_deref(), Some("absolute" | "fixed")) {
            return matches!(style.inset.top.expand(), Auto::Auto)
                || matches!(style.inset.bottom.expand(), Auto::Auto);
        }
        let Some(parent) = record.parent else {
            return true;
        };
        let Some(parent) = self.by_node.get(&u64::from(parent)).copied() else {
            return false;
        };
        let around = &self.builder.records[parent];
        let Ok(line) = self.builder.tree.style(around.taffy) else {
            return false;
        };
        let table = around
            .display
            .as_deref()
            .is_some_and(|display| display.starts_with("table"));
        let keeps = match line.display {
            // The height of a block is its own.
            Display::Block | Display::FlowRoot => return true,
            _ if atomic_parent_context_unproven(around) => false,
            Display::Flex => self.item_keeps_contents((record, style), (parent, line)),
            Display::Grid => table || rows_from_contents(line),
            _ => false,
        };
        keeps && self.grows(parent)
    }

    /// Whether a flex container that is as high as its contents gives an item the room of its
    /// contents. Across a line it always does. Along a column an item starts from its contents,
    /// or from a percentage: that is nothing once the column is stretched (CSS Flexbox §9.8),
    /// and the item gets all free space back only where no other item grows.
    fn item_keeps_contents(
        &self,
        (item, style): (&Record, &Style),
        (parent, line): (usize, &Style),
    ) -> bool {
        if matches!(
            line.flex_direction,
            FlexDirection::Row | FlexDirection::RowReverse
        ) {
            return true;
        }
        if line.flex_wrap != FlexWrap::NoWrap {
            return false;
        }
        match style.flex_basis.expand() {
            ExpandedDimension::Auto => true,
            ExpandedDimension::Percent(_) => {
                style.flex_grow >= 1.0
                    && self
                        .builder
                        .tree
                        .children(self.builder.records[parent].taffy)
                        .is_ok_and(|items| {
                            items
                                .into_iter()
                                .filter(|other| *other != item.taffy)
                                .all(|other| {
                                    self.builder.tree.style(other).is_ok_and(|other| {
                                        other.position == taffy::Position::Absolute
                                            || other.flex_grow == 0.0
                                    })
                                })
                        })
            }
            _ => false,
        }
    }
}

/// Whether every row of a grid is as high as what is in it.
fn rows_from_contents(grid: &Style) -> bool {
    let from_contents = |track: &TrackSizingFunction| {
        let most = track.max_sizing_function();
        most.is_auto() || most.is_min_content() || most.is_max_content()
    };
    grid.grid_auto_rows.iter().all(from_contents)
        && grid.grid_template_rows.iter().all(|row| match row {
            GridTemplateComponent::Single(track) => from_contents(track),
            GridTemplateComponent::Repeat(_) => false,
        })
}

fn known_open(record: &Record, properties: &[sm::StyleProperty]) -> bool {
    record.unresolved.iter().any(|entry| {
        crate::unresolved_entry_property(entry)
            .is_some_and(|property| properties.contains(&property))
    })
}
