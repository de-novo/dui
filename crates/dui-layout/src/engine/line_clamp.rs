//! A line clamp whose lines are in block children. `max-lines` counts the lines of every
//! block in the same block formatting context (CSS Overflow 4 §max-lines). The block with the
//! last counted line and each block around it end there, while the boxes after them keep
//! their places, as Chrome lays out `-webkit-line-clamp`.

use super::{
    element_style::default_display,
    inline::{
        line_box::InlineLine, lines::layout_inline_tokens_with_indent,
        tokens::prepare_inline_tokens,
    },
    output::LayoutError,
    style_values::{keyword, number},
    tightening,
    tree_build::{
        builder::Builder,
        record::{Record, block_ellipsis},
    },
};
use crate::style::ComputedStyle;
use dui_core::source_model as sm;
use taffy::{
    AvailableSpace, NodeId,
    prelude::{BoxSizing, Dimension, Size},
};

/// How a record takes part in a line clamp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Clamp {
    /// The limit of a box with block children, and whether an ellipsis marks the last line.
    pub children: Option<(usize, bool)>,
    /// Lines of later blocks follow the last line shown here.
    pub continues: bool,
    /// A clip hides the lines after the limit, so they are laid out like the ones before.
    /// Chrome shows them in the padding of the clamped box.
    pub clipped: bool,
    /// Letters move closer before a line is truncated.
    pub tightens: bool,
}

impl Clamp {
    pub fn of_leaf(style: &ComputedStyle) -> Self {
        Self {
            clipped: clips(keyword(&style.values, sm::StyleProperty::OverflowY)),
            tightens: tightening::allowed(style),
            ..Self::default()
        }
    }

    pub fn of_block(style: &ComputedStyle, tag: &str) -> Self {
        let display =
            keyword(&style.values, sm::StyleProperty::Display).unwrap_or(default_display(tag));
        Self {
            children: line_clamp_lines(style, Some(display))
                .map(|lines| (lines, block_ellipsis(style))),
            ..Self::of_leaf(style)
        }
    }
}

fn clips(overflow: Option<&str>) -> bool {
    matches!(overflow, Some("hidden" | "clip" | "auto" | "scroll"))
}

/// A box whose lines a clamp around it does not count.
fn independent(record: &Record) -> bool {
    record.float.as_deref().is_some_and(|side| side != "none")
        || matches!(record.position.as_deref(), Some("absolute" | "fixed"))
        || record.max_lines.is_some()
        || record.clamp.children.is_some()
        || !matches!(
            record.display.as_deref(),
            None | Some("block" | "list-item" | "inline" | "contents")
        )
        || [&record.overflow_x, &record.overflow_y]
            .into_iter()
            .any(|value| value.as_deref().is_some_and(|value| value != "visible"))
}

/// The number of lines of the text in `record`.
fn line_count(builder: &Builder<'_>, record: &Record) -> Result<usize, LayoutError> {
    let layout = builder
        .tree
        .layout(record.taffy)
        .map_err(|error| LayoutError(error.to_string()))?;
    let width = (f64::from(layout.size.width)
        - f64::from(layout.border.left)
        - f64::from(layout.border.right)
        - f64::from(layout.padding.left)
        - f64::from(layout.padding.right))
    .max(0.0);
    let context = builder.tree.get_node_context(record.taffy);
    let floats = context.map_or(&[][..], |context| context.float_rects.as_slice());
    let indent = context
        .and_then(|context| context.text_indent.as_ref())
        .and_then(|indent| indent.px(Some(width), false))
        .unwrap_or(0.0);
    let tokens = prepare_inline_tokens(
        &record.inline_tokens,
        Some(width),
        record.inline_no_wrap,
        floats,
    );
    Ok(layout_inline_tokens_with_indent(
        tokens.as_ref(),
        Some(width),
        record.inline_no_wrap,
        record.container_strut.line_height(),
        floats,
        indent,
        Some(record.container_strut),
    )
    .iter()
    .filter(|line| !line.phantom)
    .count())
}

struct Last {
    record: usize,
    lines: usize,
    continues: bool,
}

/// Find the box with the last line shown, when more lines follow it.
fn last_line(
    builder: &Builder<'_>,
    container: usize,
    limit: usize,
) -> Result<Option<Last>, LayoutError> {
    let mut left = limit;
    let mut last: Option<Last> = None;
    let mut open = vec![container];
    while let Some(index) = open.pop() {
        let record = &builder.records[index];
        if index != container && independent(record) {
            continue;
        }
        if !record.inline_tokens.is_empty() {
            let count = line_count(builder, record)?;
            if count == 0 {
                continue;
            }
            if let Some(last) = &mut last {
                last.continues = true;
                break;
            }
            if count >= left {
                last = Some(Last {
                    record: index,
                    lines: left,
                    continues: false,
                });
                if count > left {
                    break;
                }
            }
            left = left.saturating_sub(count);
            continue;
        }
        let children = (0..builder.records.len())
            .rev()
            .filter(|child| builder.records[*child].parent == Some(record.taffy));
        open.extend(children);
    }
    Ok(last.filter(|last| {
        last.continues
            || line_count(builder, &builder.records[last.record])
                .is_ok_and(|count| count > last.lines)
    }))
}

/// Clamp the boxes with block children and lay the tree out again.
pub(super) fn apply(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    let error = |error: taffy::TaffyError| LayoutError(error.to_string());
    for container in 0..builder.records.len() {
        let Some((limit, ellipsis)) = builder.records[container].clamp.children else {
            continue;
        };
        let Some(last) = last_line(builder, container, limit)? else {
            continue;
        };
        let clipped = builder.records[container].clamp.clipped;
        let record = &mut builder.records[last.record];
        record.max_lines = Some(last.lines);
        record.block_ellipsis = ellipsis;
        record.clamp.continues = last.continues;
        record.clamp.clipped = clipped;
        let mut child = record.taffy;
        let mut parent = record.parent;
        if let Some(context) = builder.tree.get_node_context_mut(child) {
            context.max_lines = Some(last.lines);
            context.container_strut.trim.limit = Some(last.lines);
        }
        builder.tree.mark_dirty(child).map_err(error)?;
        builder.compute_layout(root, available)?;
        let end = builder.records[container].taffy;
        while let Some(node) = parent {
            let mut style = builder.tree.style(node).map_err(error)?.clone();
            if style.size.height.is_auto() {
                let inner = *builder.tree.layout(child).map_err(error)?;
                let outer = *builder.tree.layout(node).map_err(error)?;
                let end = inner.location.y + inner.size.height;
                let content = end - outer.border.top - outer.padding.top;
                style.size.height =
                    Dimension::length(if style.box_sizing == BoxSizing::BorderBox {
                        end + outer.border.bottom + outer.padding.bottom
                    } else {
                        content.max(0.0)
                    });
                builder.tree.set_style(node, style).map_err(error)?;
                builder.compute_layout(root, available)?;
            }
            if node == end {
                break;
            }
            child = node;
            parent = builder
                .records
                .iter()
                .find(|record| record.taffy == node)
                .and_then(|record| record.parent);
        }
    }
    Ok(())
}

/// A clamped leaf whose text was not tokenized into line boxes.
pub(super) const LINE_CLAMP_UNTOKENIZED: &str =
    "maxLines: the clamped text has no measured line boxes";

/// The line limit of a line-clamp container. `max-lines` applies to block containers
/// only (CSS Overflow 4 §max-lines, §continue), so flex, grid and table boxes ignore it.
pub(super) fn line_clamp_lines(style: &ComputedStyle, display: Option<&str>) -> Option<usize> {
    if matches!(
        display,
        Some(
            "flex"
                | "inline-flex"
                | "grid"
                | "inline-grid"
                | "table"
                | "inline-table"
                | "table-row"
                | "table-row-group"
                | "table-header-group"
                | "table-footer-group"
                | "contents"
                | "none"
                | "inline"
        )
    ) {
        return None;
    }
    let lines = number(&style.values, sm::StyleProperty::MaxLines)?;
    (lines.is_finite() && lines >= 1.0 && lines.fract() == 0.0).then_some(lines as usize)
}

/// The automatic block size of an inline formatting context whose line boxes after the
/// `max_lines`th are suppressed: content after the clamp point does not count
/// (CSS Overflow 4 §line-clamp-containers). With `max_lines` or fewer line boxes there
/// is no clamp point and nothing changes.
pub(super) fn clamped_lines_height(lines: &[InlineLine], max_lines: Option<usize>) -> f64 {
    let shown = max_lines.map_or(lines.len(), |limit| limit.min(lines.len()));
    lines[..shown]
        .iter()
        .map(|line| line.y + line.line_height - line.trim_end)
        .fold(0.0f64, f64::max)
}
