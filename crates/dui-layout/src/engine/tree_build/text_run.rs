//! Text that stands directly in a flex or grid container.
//!
//! "Each contiguous sequence of child text runs is wrapped in an anonymous block container
//! flex item" (CSS Flexbox 1 §4, and the same for a grid in CSS Grid 1 §6). An application
//! often writes such a sequence as several text nodes, `{first} {last}`, and they are one item
//! with their spaces, not one item per node.

use super::{builder::Builder, item_context::ItemContext};
use crate::{
    engine::{inline::flow_children::FlowInlineNode, model_text::node_text, style_values::keyword},
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use taffy::NodeId;

/// The text nodes at the start of `nodes`, where more than one of them has something to show.
/// A single one is an item by itself.
pub(super) fn leading_text_run<'s, 'n>(
    nodes: &'s [&'n sm::Node],
    inherited: &ComputedStyle,
) -> Option<&'s [&'n sm::Node]> {
    let length = nodes
        .iter()
        .take_while(|node| matches!(node, sm::Node::Text(_)))
        .count();
    let run = &nodes[..length];
    let shown = run.iter().filter(|node| shows_text(node, inherited));
    (shown.count() > 1).then_some(run)
}

fn shows_text(node: &sm::Node, inherited: &ComputedStyle) -> bool {
    let text = node_text(node);
    !text.trim().is_empty() || (!text.is_empty() && keeps_spaces(inherited))
}

/// Whether a text of nothing but spaces still makes a box.
pub(super) fn keeps_spaces(style: &ComputedStyle) -> bool {
    matches!(
        keyword(&style.values, sm::StyleProperty::WhiteSpace),
        Some("pre" | "pre-wrap" | "break-spaces")
    )
}

impl Builder<'_> {
    /// Builds inline content that stands in a flex or grid container as its one anonymous
    /// block item. The lines of such a block are laid out as in any other block.
    pub(in crate::engine) fn build_item_run(
        &mut self,
        nodes: &[&sm::Node],
        inherited: &ComputedStyle,
    ) -> Option<NodeId> {
        let parts: Vec<FlowInlineNode<'_>> = nodes
            .iter()
            .map(|node| FlowInlineNode {
                node,
                inherited: inherited.clone(),
            })
            .collect();
        let previous = std::mem::replace(&mut self.child_item_context, ItemContext::Flow);
        let block = self.build_anonymous_block(&parts, inherited, true, None);
        self.child_item_context = previous;
        // `text-overflow` is for block containers (CSS Overflow 4 §3), and the parent of this
        // block is none.
        let record = self
            .records
            .iter_mut()
            .find(|record| Some(record.taffy) == block);
        if let Some(record) = record {
            record.inline_truncation = false;
        }
        block
    }
}
