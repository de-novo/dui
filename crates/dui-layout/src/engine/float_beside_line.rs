//! Places a float that comes after inline content beside the line it is met on, or under that
//! line when it does not fit there (CSS 2.1 §9.5.1).
//!
//! The solver places a float where its block has come to, above the lines that hold its mark.
//! A larger top margin lowers it to its line. The margin is taken off again wherever the box
//! of the float is read ([`lowered`]).

use super::{
    box_tree::absolute_root_box,
    facts::layout_facts,
    float_lines::float_line_constraints,
    inline::{
        block_layout::InlineBlockLayout,
        line_box::InlineLine,
        lines::{FIT_EPSILON, line_slot},
    },
    leaf_context::FloatRect,
    output::LayoutError,
    reasons::push_unresolved_once,
    static_position,
    tree_build::builder::Builder,
};
use taffy::{NodeId, prelude::LengthPercentageAuto};

const UNPROVEN: &str = "float: the place beside earlier floats and lines is not proven";

/// Tolerance for comparing solved float positions, in CSS pixels.
const TOLERANCE: f64 = 0.02;

/// The floats met in one run of inline content, in the order of the document.
pub(super) struct FloatsInLines {
    lines: NodeId,
    floats: Vec<InLine>,
}

struct InLine {
    float: NodeId,
    /// From the top of the lines to the top of the float.
    lowered: f64,
}

impl FloatsInLines {
    pub(super) fn new(lines: NodeId, floats: Vec<NodeId>) -> Self {
        let in_line = |float| InLine {
            float,
            lowered: 0.0,
        };
        Self {
            lines,
            floats: floats.into_iter().map(in_line).collect(),
        }
    }
}

/// What the top margin of the box holds besides its own.
pub(super) fn lowered(builder: &Builder<'_>, node: NodeId) -> f64 {
    (builder.floats_in_lines.iter())
        .flat_map(|run| &run.floats)
        .find(|own| own.float == node)
        .map_or(0.0, |own| own.lowered)
}

/// Lowers each float to its line. Returns whether one moved.
pub(super) fn place(builder: &mut Builder<'_>) -> Result<bool, LayoutError> {
    let mut moved = false;
    for run in 0..builder.floats_in_lines.len() {
        let wanted = wanted_tops(builder, &builder.floats_in_lines[run])?;
        for (index, wanted) in wanted.into_iter().enumerate() {
            let InLine { float, lowered } = builder.floats_in_lines[run].floats[index];
            if (wanted - lowered).abs() < 0.01 {
                continue;
            }
            let error = |error: taffy::TaffyError| LayoutError(error.to_string());
            let own = f64::from(builder.tree.layout(float).map_err(error)?.margin.top) - lowered;
            let mut style = builder.tree.style(float).map_err(error)?.clone();
            style.margin.top = LengthPercentageAuto::length((own + wanted) as f32);
            builder.tree.set_style(float, style).map_err(error)?;
            builder.floats_in_lines[run].floats[index].lowered = wanted;
            moved = true;
        }
    }
    Ok(moved)
}

/// The distance of each float of a run from the top of its lines.
fn wanted_tops(builder: &Builder<'_>, run: &FloatsInLines) -> Result<Vec<f64>, LayoutError> {
    let record = |node| builder.records.iter().find(|record| record.taffy == node);
    let Some(block) = record(run.lines) else {
        return Ok(Vec::new());
    };
    let error = |error: taffy::TaffyError| LayoutError(error.to_string());
    let context = builder.tree.get_node_context(run.lines);
    let layout = builder.tree.layout(run.lines).map_err(error)?;
    let space = InlineBlockLayout::in_solved_box(block, context, layout);
    let tokens = space.prepare(&block.inline_tokens);
    let lines = space.lines(&tokens);
    let ids: Vec<&str> = (run.floats.iter())
        .map(|own| record(own.float).map_or("", |record| record.model_id.as_str()))
        .collect();
    // The line with the mark of a float, and the width of the content before the mark. The
    // spaces at the end of that content hang.
    let find = |id: &str| -> Option<(&InlineLine, f64)> {
        lines.iter().find_map(|line| {
            let (mut used, mut spaces) = (0.0, 0.0);
            for entry in &line.entries {
                let Some(token) = entry.token.map(|index| &tokens[index]) else {
                    continue;
                };
                let holds =
                    |part| static_position::is_place(part) && part.node_id.as_deref() == Some(id);
                if token.segments.iter().any(holds) {
                    return Some((line, used));
                }
                if token.collapsible_space() {
                    spaces += entry.width;
                } else if token.stays() {
                    used += entry.width;
                } else {
                    used += std::mem::take(&mut spaces) + entry.width;
                }
            }
            None
        })
    };
    let mut lowest: f64 = 0.0;
    let mut tops = Vec::new();
    for (index, own) in run.floats.iter().enumerate() {
        if let Some((line, used)) = find(ids[index]) {
            let layout = builder.tree.layout(own.float).map_err(error)?;
            let width = f64::from(layout.size.width + layout.margin.left + layout.margin.right);
            let before = (space.floats.iter()).filter(|rect| !ids[index..].contains(&&*rect.id));
            let (_, room) = line_slot(before, space.width, line.y, line.line_height);
            let fits = line.indent + used + width <= room + FIT_EPSILON;
            let top = line.y + if fits { 0.0 } else { line.line_height };
            // A float is never above one before it.
            lowest = lowest.max(top);
        }
        tops.push(lowest);
    }
    Ok(tops)
}

/// The solver knows a lowered float from the top of its lines on, so an earlier float beside
/// those lines can push it aside or down. Such a place stays unknown, like every place that
/// is not `settled`.
pub(super) fn report_unproven(
    builder: &mut Builder<'_>,
    root: NodeId,
    settled: bool,
) -> Result<(), LayoutError> {
    let floats = || builder.floats_in_lines.iter().flat_map(|run| &run.floats);
    if floats().all(|own| settled && own.lowered == 0.0) {
        return Ok(());
    }
    let page = absolute_root_box(builder, root)?;
    // Check solved margin boxes here. Wrap shapes only narrow inline content.
    let beside = float_line_constraints(&page, &layout_facts(builder), &Default::default());
    let id = |node| {
        (builder.records.iter())
            .find(|record| record.taffy == node)
            .map(|record| record.model_id.as_str())
    };
    let near = |a: f64, b: f64| (a - b).abs() < TOLERANCE;
    let mut unproven = Vec::new();
    for run in &builder.floats_in_lines {
        let layout = builder
            .tree
            .layout(run.lines)
            .map_err(|error| LayoutError(error.to_string()))?;
        let rects = id(run.lines).and_then(|id| beside.get(id));
        let rects = rects.map_or(&[][..], Vec::as_slice);
        for own in (run.floats.iter()).filter(|own| !settled || own.lowered > 0.0) {
            let proven = settled
                && rects
                    .iter()
                    .find(|rect| id(own.float) == Some(rect.id.as_str()))
                    .is_some_and(|rect| {
                        near(rect.top, own.lowered)
                            && at_the_edge(rect, rects, f64::from(layout.size.width))
                    });
            if !proven {
                unproven.push(own.float);
            }
        }
    }
    for record in &mut builder.records {
        if unproven.contains(&record.taffy) {
            push_unresolved_once(&mut record.unresolved, UNPROVEN);
        }
    }
    Ok(())
}

/// Whether a float touches its side of a block of this width, or an earlier float there.
fn at_the_edge(float: &FloatRect, all: &[FloatRect], width: f64) -> bool {
    let start = |rect: &FloatRect| {
        if rect.left_float {
            rect.left
        } else {
            rect.right
        }
    };
    let end = |rect: &FloatRect| {
        if rect.left_float {
            rect.right
        } else {
            rect.left
        }
    };
    let edge = if float.left_float { 0.0 } else { width };
    let beside = |other: &&FloatRect| {
        other.id != float.id
            && other.left_float == float.left_float
            && other.top < float.bottom
            && other.bottom > float.top
    };
    std::iter::once(edge)
        .chain(all.iter().filter(beside).map(end))
        .any(|x| (start(float) - x).abs() < TOLERANCE)
}
