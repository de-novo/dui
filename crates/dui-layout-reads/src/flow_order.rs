//! What an inline box of unknown size can move in ordinary block flow.

use super::{context::Context, elements::horizontal_axis, style_values::style_value};
use dui_core::source_model as sm;
use sm::StyleProperty as P;

fn block_box(display: &str) -> bool {
    matches!(display, "block" | "flow-root" | "list-item")
}

fn inline_level(display: &str) -> bool {
    matches!(
        display,
        "inline" | "inline-block" | "inline-flex" | "inline-grid"
    )
}

impl Context<'_> {
    /// Whether the box and all boxes around it are blocks in normal flow whose width comes from
    /// outside and whose contents start at the top. Then nothing in it moves what stands before.
    fn ordinary_flow(&self, id: &str) -> bool {
        let mut current = Some(id);
        while let Some(id) = current {
            let Some(entry) = self.elements.get(id) else {
                return false;
            };
            let from_the_top = match style_value(entry.element, P::AlignContent) {
                None => true,
                Some(sm::StyleValue::Keyword { value }) => {
                    matches!(
                        value.as_str(),
                        "normal" | "start" | "flex-start" | "stretch"
                    )
                }
                Some(_) => false,
            };
            if !self.display_value(id).is_some_and(block_box)
                || !matches!(self.position(id), "static" | "relative")
                || self.may_float(id)
                || !from_the_top
                || [P::ColumnCount, P::ColumnWidth]
                    .into_iter()
                    .any(|p| style_value(entry.element, p).is_some())
                || !horizontal_axis(&self.elements, id)
            {
                return false;
            }
            current = entry.parent.as_deref();
        }
        true
    }

    fn block_in_flow(&self, id: &str) -> bool {
        self.display_value(id).is_some_and(block_box) && self.in_flow(id) && !self.may_float(id)
    }

    /// Whether `inline` cannot affect `block`, a sibling: the lines around a block are outside
    /// it (CSS 2.1 §9.2.1.1), so they change no width, and they move only blocks after them.
    pub(super) fn inline_leaves_block(
        &self,
        parent: &str,
        inline: &str,
        block: &str,
        width_only: bool,
    ) -> bool {
        let index = |id: &str| {
            self.children
                .get(parent)?
                .iter()
                .position(|child| child == id)
        };
        self.display_value(inline).is_some_and(inline_level)
            && self.in_flow(inline)
            && !self.may_float(inline)
            && self.block_in_flow(block)
            && self.ordinary_flow(parent)
            && (width_only
                || index(block)
                    .zip(index(inline))
                    .is_some_and(|(block, inline)| block < inline))
    }

    /// Whether only the width of a field is unknown, and it is alone on its line. The line is as
    /// high with any width, so nothing outside the field moves. A float beside the line could
    /// push a wide field down.
    pub(super) fn only_own_width_unknown(&self, id: &str) -> bool {
        let Some(entry) = self.elements.get(id) else {
            return false;
        };
        let Some(parent) = entry.parent.as_deref() else {
            return false;
        };
        let siblings = self.children.get(parent).map_or(&[][..], Vec::as_slice);
        let Some(at) = siblings.iter().position(|child| child == id) else {
            return false;
        };
        let beside = [at.checked_sub(1), at.checked_add(1)];
        entry.element.tag == "input"
            && self.control_width_only_unknown(id)
            && self.boxes.get(id).is_some_and(|node| node.height > 0.0)
            && self.display_value(id).is_some_and(inline_level)
            && self.position(id) == "static"
            && !self.elements[parent].has_text
            && beside
                .into_iter()
                .flatten()
                .filter_map(|index| siblings.get(index))
                .all(|sibling| self.block_in_flow(sibling))
            && self.ordinary_flow(parent)
            && !self.elements.keys().any(|other| self.may_float(other))
    }
}
