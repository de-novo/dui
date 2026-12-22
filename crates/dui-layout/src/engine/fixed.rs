//! Fixed boxes whose containing block is an ancestor box rather than the viewport.
//!
//! Taffy places every fixed box against the root. When an ancestor holds fixed boxes (see
//! [`crate::containing_block`]), the box is laid out as an absolutely positioned box of that
//! ancestor: both use its padding box (CSS 2 §10.1). That is exact only when no nearer
//! ancestor holds absolutely positioned boxes alone, so otherwise the box stays unresolved.
//! A box in the top layer is always laid out against the viewport (CSS Position 4 §4).

use super::{
    output::LayoutError,
    tree_build::{builder::Builder, record::Record},
};
use std::collections::BTreeMap;
use taffy::prelude::Position;

/// Why a fixed box keeps its viewport placement although an ancestor contains it.
pub(super) const FIXED_BEHIND_ABSOLUTE: &str = "position: fixed box whose containing block lies \
     outside a nearer containing block of absolutely positioned boxes";

impl Builder<'_> {
    /// Lay out each fixed box with an ancestor containing block as an absolute box there.
    pub(super) fn rehome_fixed_boxes(&mut self) -> Result<(), LayoutError> {
        let index_of: BTreeMap<u64, usize> = self
            .records
            .iter()
            .enumerate()
            .map(|(index, record)| (u64::from(record.taffy), index))
            .collect();
        for index in 0..self.records.len() {
            if self.records[index].top_layer {
                self.lift_to_top_layer(index)?;
                continue;
            }
            if self.records[index].position.as_deref() != Some("fixed") {
                continue;
            }
            let node = self.records[index].taffy;
            let mut nearest_absolute = None;
            let mut holder = None;
            let mut current = self.tree.parent(node);
            while let Some(ancestor) = current {
                if let Some(&found) = index_of.get(&u64::from(ancestor)) {
                    let contains = self.records[found].contains;
                    if contains.absolute && nearest_absolute.is_none() {
                        nearest_absolute = Some(found);
                    }
                    if contains.fixed {
                        holder = Some(found);
                        break;
                    }
                    // A top-layer box is placed against the viewport, and so is a fixed
                    // box in it that it does not hold (CSS Position 4 §4).
                    if self.records[found].top_layer {
                        break;
                    }
                }
                current = self.tree.parent(ancestor);
            }
            let Some(holder) = holder else {
                continue;
            };
            if nearest_absolute != Some(holder) {
                self.records[index]
                    .unresolved
                    .push(FIXED_BEHIND_ABSOLUTE.to_owned());
                continue;
            }
            let mut style = self
                .tree
                .style(node)
                .map_err(|error| LayoutError(error.to_string()))?
                .clone();
            if style.position == Position::Fixed {
                style.position = Position::Absolute;
                self.tree
                    .set_style(node, style)
                    .map_err(|error| LayoutError(error.to_string()))?;
            }
        }
        Ok(())
    }
}

impl Builder<'_> {
    /// CSS Position 4 §4: a top-layer box is laid out against the initial containing block,
    /// whatever its ancestors contain. A position other than `absolute` or `fixed` is used as
    /// `absolute`. Taffy lays fixed boxes out against the root, which is that block.
    fn lift_to_top_layer(&mut self, index: usize) -> Result<(), LayoutError> {
        // Every reader of the record then finds the viewport as its containing block.
        // Positioned now, it holds its absolutely positioned descendants.
        self.records[index].position = Some("fixed".to_owned());
        self.records[index].contains.absolute = true;
        let node = self.records[index].taffy;
        let mut style = self.tree.style(node)?.clone();
        if style.position != Position::Fixed {
            style.position = Position::Fixed;
            self.tree.set_style(node, style)?;
        }
        Ok(())
    }
}

/// Whether taffy lays out this fixed box against an ancestor instead of the viewport.
pub(super) fn rehomed(builder: &Builder<'_>, record: &Record) -> bool {
    record.position.as_deref() == Some("fixed")
        && builder
            .tree
            .style(record.taffy)
            .is_ok_and(|style| style.position == Position::Absolute)
}
