//! Static position of block-level out-of-flow boxes met among inline content.
//!
//! CSS 2.1 §10.3.7 and §10.6.4 put an absolutely positioned box with auto insets at the
//! position of its hypothetical box: the first box it would have generated with
//! `position: static`. When the specified display is block-level, that hypothetical box
//! closes the line boxes before it, so the block-axis static position is below them, and
//! the inline-axis static position is the containing block's start edge. The block layout
//! takes static positions from child order, so such a box is held back until the
//! anonymous block of the preceding lines is placed. If further inline content follows
//! in the same run, the hypothetical box would split the run at a point the engine does
//! not lay out separately, so the box keeps its earlier place and says the block-axis
//! static position is not proven.

use taffy::NodeId;

pub(super) const BLOCK_STATIC_POSITION_UNKNOWN: &str =
    "top: the static position of a block-level box between inline content is not proven";

/// Out-of-flow boxes waiting for the anonymous block that holds the lines before them.
#[derive(Default)]
pub(super) struct DeferredOutOfFlow {
    /// Index in the children list where each group would have gone, with its nodes.
    groups: Vec<(usize, Vec<NodeId>)>,
}

impl DeferredOutOfFlow {
    pub(super) fn hold(&mut self, at: usize, nodes: Vec<NodeId>) {
        if !nodes.is_empty() {
            self.groups.push((at, nodes));
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// The anonymous block was placed: the held boxes follow it.
    pub(super) fn release_after(&mut self, children: &mut Vec<NodeId>) {
        for (_, nodes) in self.groups.drain(..) {
            children.extend(nodes);
        }
    }

    /// More inline content follows in the same run: return the held boxes to the places
    /// they had and name the nodes whose block-axis static position stays unproven.
    pub(super) fn restore_in_place(&mut self, children: &mut Vec<NodeId>) -> Vec<NodeId> {
        let mut unproven = Vec::new();
        for (at, nodes) in self.groups.drain(..).rev() {
            let at = at.min(children.len());
            unproven.extend(nodes.iter().copied());
            children.splice(at..at, nodes);
        }
        unproven
    }
}
