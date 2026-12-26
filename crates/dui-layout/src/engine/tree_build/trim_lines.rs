//! CSS Inline 3 §6.2. Trimming is a request at a block boundary, not an
//! inherited style. Walk each boundary independently before measuring the tree.

use super::{builder::Builder, element_box::ElementBox};
use crate::engine::{style_values::keyword, text_rules};
use dui_core::source_model::StyleProperty;
use taffy::{NodeId, Style};

#[derive(Clone, Copy)]
enum Side {
    Start,
    End,
}

impl Side {
    fn blocked(self, style: &Style) -> bool {
        let (padding, border) = match self {
            Self::Start => (style.padding.top, style.border.top),
            Self::End => (style.padding.bottom, style.border.bottom),
        };
        padding.into_raw().value() != 0.0 || border.into_raw().value() != 0.0
    }
}

impl Builder<'_> {
    pub(super) fn trim_block_lines(&mut self, boxed: &ElementBox<'_>, children: &[NodeId]) {
        let Some(trim) = keyword(&boxed.style.values, StyleProperty::TextBoxTrim) else {
            return;
        };
        if !text_rules::trims_its_lines(boxed.display()) {
            return;
        }
        if matches!(trim, "start" | "both") {
            self.trim_boundary(children, Side::Start);
        }
        if matches!(trim, "end" | "both") {
            self.trim_boundary(children, Side::End);
        }
    }

    fn trim_boundary(&mut self, children: &[NodeId], side: Side) {
        let Some(index) = self.boundary_line(children, side) else {
            return;
        };
        let record = &mut self.records[index];
        let trim = &mut record.container_strut.trim;
        let edge = match side {
            Side::Start => &mut trim.start,
            Side::End => &mut trim.end,
        };
        // Children have already applied their own trims. Preserve the other
        // side, the clamp and any baseline offsets on this line.
        if edge.is_some() {
            return;
        }
        let metrics = record
            .text_box_edge
            .measure(&record.inline_container_style, self.measurer);
        *edge = match side {
            Side::Start => metrics.start,
            Side::End => metrics.end,
        };
        if let Some(context) = self.tree.get_node_context_mut(record.taffy) {
            context.container_strut.trim = *trim;
        }
    }

    fn boundary_line(&self, children: &[NodeId], side: Side) -> Option<usize> {
        let mut open = children.to_vec();
        if matches!(side, Side::Start) {
            open.reverse();
        }
        let mut records = self.records.as_slice();
        while let Some(node) = open.pop() {
            let index = records.iter().rposition(|record| record.taffy == node)?;
            let record = &self.records[index];
            if record.display.as_deref() == Some("none")
                || record.float.is_some()
                || matches!(record.position.as_deref(), Some("absolute" | "fixed"))
            {
                continue;
            }
            if !matches!(
                record.display.as_deref(),
                Some("block" | "flow-root" | "list-item")
            ) || side.blocked(self.tree.style(node).ok()?)
            {
                return None;
            }
            if record.inline_tokens.iter().any(|token| !token.is_place()) {
                return Some(index);
            }
            // Descendant records precede their container. Do not rescan
            // already visited ancestors at every level of a deep subtree.
            records = &records[..index];
            let mut nested = self.tree.children(node).ok()?;
            if matches!(side, Side::Start) {
                nested.reverse();
            }
            // An empty in-flow block still owns the boundary. The next
            // sibling cannot contribute a line through that block.
            open = nested;
        }
        None
    }
}
