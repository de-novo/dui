//! Boxes whose contents do not count in their width.

use super::{Boundary, escaping::independent, scrolls};
use crate::engine::{
    output::LayoutError,
    tree_build::{builder::Builder, record::Record},
};
use std::collections::BTreeSet;
use taffy::{
    NodeId,
    prelude::{AlignItems, Dimension, Display, GridAutoFlow, Size, Style},
    style_helpers::flex,
};

/// Inline-size containment of a box with element children that is not laid out, by the
/// property that asks for it.
pub(in crate::engine) const UNSUPPORTED: [&str; 2] = [
    "containment: inline-size containment of this box with element children is not laid out",
    "containerType: the containment of container-type inline-size is not laid out in this box",
];

impl Builder<'_> {
    /// Take the contents of every inline-size-contained box out of its own width. `ids` names
    /// boxes that count as contained besides those whose style says so.
    pub(in crate::engine) fn prepare_containment(
        &mut self,
        ids: &BTreeSet<String>,
        root: NodeId,
    ) -> Result<(), LayoutError> {
        let styled = std::mem::take(&mut self.inline_contained);
        if ids.is_empty() && styled.is_empty() {
            return Ok(());
        }
        // Parents come before their children, so an outer box is solved before the ones in it.
        for index in 0..self.records.len() {
            let Some(record) = self.records.get(index) else {
                continue;
            };
            let (outer, id) = (record.taffy, record.model_id.clone());
            // The width its contents count as.
            let width = styled.get(&u64::from(outer)).copied();
            let Some(width) = width.or_else(|| ids.contains(&id).then_some(0.0)) else {
                continue;
            };
            if !self.can_detach_inline(record)? {
                continue;
            }
            let evidence = ids.contains(&id) && self.contained_width_is_evidence(record, ids)?;
            if self.tree.children(outer)?.is_empty() {
                if evidence && self.empty_grid(outer)? {
                    self.contained.insert(id);
                }
                continue;
            }
            self.lift_viewport_boxes(outer, root)?;
            self.mark_apart(outer);
            self.detach_inline(outer, width)?;
            if evidence {
                self.contained.insert(id);
            }
            if let Some(record) = self.records.get_mut(index) {
                record
                    .unresolved
                    .retain(|reason| !UNSUPPORTED.contains(&reason.as_str()));
            }
        }
        Ok(())
    }

    /// Whether the contents of the box are laid out apart from it, so that they do not count
    /// in its width.
    pub(in crate::engine) fn detached_inline(&self, node: NodeId) -> bool {
        self.boundaries
            .iter()
            .any(|boundary| boundary.outer == node)
    }

    /// Whether a layout of its own gives the contents of the box the sizes and places they
    /// have in it.
    fn can_detach_inline(&self, record: &Record) -> Result<bool, LayoutError> {
        let grid = match record.display.as_deref() {
            Some("grid") => true,
            Some("block" | "flow-root" | "flex") => false,
            Some(_) | None => return Ok(false),
        };
        let Some(parent) = record.parent else {
            return Ok(false);
        };
        let holds_floats = self
            .records
            .iter()
            .any(|other| other.parent == Some(record.taffy) && other.float.is_some());
        let parent_style = self.tree.style(parent)?;
        let style = self.tree.style(record.taffy)?;
        let detachable = !(grid && record.width_auto != Some(true))
            && record.float.is_none()
            && !holds_floats
            && matches!(
                parent_style.display,
                Display::Grid | Display::Flex | Display::Block | Display::FlowRoot
            )
            && style.aspect_ratio.is_none()
            && !style.position.is_out_of_flow()
            && !scrolls(style)
            && style.align_self.unwrap_or(parent_style.align_items) != AlignItems::BASELINE;
        Ok(detachable && independent(&self.tree, record.taffy, style.position.is_positioned())?)
    }

    /// Whether the width of a detached box may answer an app that reads it: an auto-width
    /// grid that a flex or grid parent sizes, in no other contained box. The width of any
    /// other box still follows boxes whose own proof has to be asked.
    fn contained_width_is_evidence(
        &self,
        record: &Record,
        ids: &BTreeSet<String>,
    ) -> Result<bool, LayoutError> {
        let Some(parent) = record.parent else {
            return Ok(false);
        };
        let holder = |node: &NodeId| self.records.iter().find(|other| other.taffy == *node);
        let nested = std::iter::successors(Some(parent), |node| holder(node)?.parent)
            .filter_map(|node| holder(&node))
            .any(|other| ids.contains(&other.model_id));
        Ok(record.display.as_deref() == Some("grid")
            && record.width_auto == Some(true)
            && matches!(
                self.tree.style(parent)?.display,
                Display::Grid | Display::Flex
            )
            && !nested)
    }

    /// A grid containing only text may have been collapsed to a text leaf.
    fn empty_grid(&self, node: NodeId) -> Result<bool, LayoutError> {
        let style = self.tree.style(node)?;
        Ok(style.display == Display::Grid
            && style.grid_template_rows.is_empty()
            && (style.grid_template_columns.is_empty()
                || style.grid_template_columns == [flex(1.0)])
            && self
                .tree
                .get_node_context(node)
                .is_none_or(|context| context.no_content))
    }

    /// Moves the contents of `outer` into a box of their own and leaves one item of `width`
    /// and their height in it.
    fn detach_inline(&mut self, outer: NodeId, width: f64) -> Result<(), LayoutError> {
        let children = self.tree.children(outer)?;
        let mut style = self.tree.style(outer)?.clone();
        let mut contents = style.clone();
        let block = self.tree.new_leaf(Style {
            size: Size {
                width: Dimension::length(width as f32),
                height: Dimension::length(0.0),
            },
            flex_shrink: 0.0,
            ..Default::default()
        })?;
        self.tree.set_children(outer, &[block])?;
        if style.display == Display::Grid {
            // Keep the original padding, borders, sizing constraints and explicit
            // columns. The one item represents the complete block size.
            style.grid_template_rows.clear();
            style.grid_auto_rows.clear();
            style.grid_auto_columns.clear();
            style.grid_auto_flow = GridAutoFlow::Row;
        } else if style.display == Display::Block {
            // A query container is an independent formatting context: the margins of its
            // contents stay inside.
            style.display = Display::FlowRoot;
            contents.display = Display::FlowRoot;
        }
        let inner = self.tree.new_with_children(contents, &children)?;
        self.tree.set_style(outer, style)?;
        self.boundaries.push(Boundary {
            outer,
            inner,
            block,
        });
        Ok(())
    }
}
