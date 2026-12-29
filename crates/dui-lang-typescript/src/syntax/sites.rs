//! Revisit syntax in a retained parse tree when a file addition, deletion
//! or rename forces a new resolution of imports. Never cache what a
//! reference resolved to or what screens it produced.

use super::File;
use std::{ops::Range, sync::OnceLock};
use tree_sitter::Node;

#[derive(Clone, Default)]
pub(crate) struct Sites(OnceLock<Option<Vec<Range<usize>>>>);

impl Sites {
    pub(crate) fn nodes<'a>(
        &self,
        file: &'a File,
        find: impl FnOnce() -> Vec<Node<'a>>,
    ) -> Vec<Node<'a>> {
        let root = file.tree.root_node();
        let at =
            |range: &Range<usize>| root.named_descendant_for_byte_range(range.start, range.end);
        if let Some(saved) = self.0.get() {
            return saved
                .as_ref()
                .and_then(|ranges| ranges.iter().map(at).collect::<Option<Vec<_>>>())
                .unwrap_or_else(find);
        }

        let nodes = find();
        // A recovered parse can have several nodes with the same range.
        // Only reuse locations that identify the original nodes exactly.
        let ranges = nodes
            .iter()
            .map(|node| {
                let range = node.byte_range();
                (at(&range) == Some(*node)).then_some(range)
            })
            .collect();
        let _ = self.0.set(ranges);
        nodes
    }
}
