//! The content list of a `::before` or `::after` box (CSS Generated Content 3 §2).
//!
//! Its strings and `url()` images are one run of anonymous inline content. In a flex or grid
//! box that run is one anonymous block item, not one item per piece: Chrome 160 keeps
//! `content: url(dot.png) "x"` on one line under `flex-direction: column`, keeps `"x"` next
//! to the image under `justify-content: space-between`, and does not stretch a lone image
//! to the height of the box.

use super::{
    inline::flow_children::FlowInlineNode,
    tree_build::{builder::Builder, item_context::ItemContext},
};
use crate::style::ComputedStyle;
use dui_core::source_model as sm;
use taffy::NodeId;

impl Builder<'_> {
    /// The children of a generated box whose own items would be its content pieces, built
    /// as one anonymous block. `None` when the box is not a flex or grid container of
    /// generated content.
    pub(super) fn build_generated_content(
        &mut self,
        element: &sm::Element,
        style: &ComputedStyle,
    ) -> Option<Vec<NodeId>> {
        let generated = matches!(
            element.tag.as_str(),
            sm::GENERATED_BEFORE_TAG | sm::GENERATED_AFTER_TAG
        );
        if !generated || self.child_item_context == ItemContext::Flow {
            return None;
        }
        let parts: Vec<FlowInlineNode<'_>> = element
            .visual_children()
            .iter()
            .map(|node| FlowInlineNode {
                node,
                inherited: style.clone(),
            })
            .collect();
        let previous = std::mem::replace(&mut self.child_item_context, ItemContext::Flow);
        let block = self.build_anonymous_block(&parts, style, true, None);
        self.child_item_context = previous;
        Some(block.into_iter().collect())
    }
}
