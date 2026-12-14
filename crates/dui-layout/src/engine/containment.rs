//! Inline size containment has different inline and block intrinsic contributions.
//! Keep a grid in its parent with an empty inline contribution, then measure its
//! contents at the allocated width. Records still point to the original model
//! parent, so detached layout does not create a box in the returned tree.

use super::*;

pub(super) struct Boundary {
    outer: NodeId,
    inner: NodeId,
    block: NodeId,
}

// A nested boundary would require a bottom-up solve. An escaping positioned box
// must keep its original containing block, which a detached layout cannot supply.
fn independent(
    tree: &TaffyTree<LeafContext>,
    node: NodeId,
    candidates: &BTreeSet<u64>,
    positioned: bool,
) -> Result<bool, LayoutError> {
    for child in tree.children(node)? {
        let position = tree.style(child)?.position;
        if candidates.contains(&u64::from(child))
            || position == Position::Fixed
            || (position == Position::Absolute && !positioned)
            || !independent(
                tree,
                child,
                candidates,
                positioned || position.is_positioned(),
            )?
        {
            return Ok(false);
        }
    }
    Ok(true)
}

impl From<taffy::TaffyError> for LayoutError {
    fn from(error: taffy::TaffyError) -> Self {
        Self(error.to_string())
    }
}

impl Builder<'_> {
    pub(super) fn prepare_containment(
        &mut self,
        ids: &BTreeSet<String>,
    ) -> Result<(), LayoutError> {
        if ids.is_empty() {
            return Ok(());
        }
        let candidates: BTreeSet<_> = self
            .records
            .iter()
            .filter(|r| ids.contains(&r.model_id))
            .map(|r| u64::from(r.taffy))
            .collect();
        for record in &self.records {
            let outer = record.taffy;
            if !candidates.contains(&u64::from(outer))
                || record.display.as_deref() != Some("grid")
                || record.width_auto != Some(true)
            {
                continue;
            }
            let Some(parent) = record.parent else {
                continue;
            };
            let parent_style = self.tree.style(parent)?;
            let mut style = self.tree.style(outer)?.clone();
            if !matches!(parent_style.display, Display::Grid | Display::Flex)
                || style.aspect_ratio.is_some()
                || style.position.is_out_of_flow()
                || style.align_self.unwrap_or(parent_style.align_items) == AlignItems::BASELINE
                || !independent(
                    &self.tree,
                    outer,
                    &candidates,
                    style.position.is_positioned(),
                )?
            {
                continue;
            }
            let nested = std::iter::successors(Some(parent), |id| self.tree.parent(*id))
                .any(|id| candidates.contains(&u64::from(id)));
            if nested {
                continue;
            }
            let children = self.tree.children(outer)?;
            if children.is_empty() {
                // A grid containing only text may have been collapsed to a text leaf.
                if style.grid_template_rows.is_empty()
                    && (style.grid_template_columns.is_empty()
                        || style.grid_template_columns == [flex(1.0)])
                    && self
                        .tree
                        .get_node_context(outer)
                        .is_none_or(|ctx| ctx.no_content)
                {
                    self.contained.insert(record.model_id.clone());
                }
                continue;
            }
            let block = self.tree.new_leaf(Style {
                size: Size::length(0.0),
                ..Default::default()
            })?;
            self.tree.set_children(outer, &[block])?;
            let inner = self.tree.new_with_children(style.clone(), &children)?;
            // Keep the original padding, borders, sizing constraints and explicit
            // columns. The one zero-width item represents the complete block size.
            style.grid_template_rows.clear();
            style.grid_auto_rows.clear();
            style.grid_auto_columns.clear();
            style.grid_auto_flow = GridAutoFlow::Row;
            self.tree.set_style(outer, style)?;
            self.boundaries.push(Boundary {
                outer,
                inner,
                block,
            });
            self.contained.insert(record.model_id.clone());
        }
        Ok(())
    }

    pub(super) fn compute_layout(
        &mut self,
        root: NodeId,
        available: Size<AvailableSpace>,
    ) -> Result<(), LayoutError> {
        let tree = &mut self.tree;
        // A change in block size can indirectly affect assigned widths. A bounded
        // fixed point is required before any of these boxes may supply evidence.
        for _ in 0..4 {
            compute_tree_layout(tree, root, available, self.measurer)?;
            let mut changed = false;
            for &Boundary {
                outer,
                inner,
                block,
            } in &self.boundaries
            {
                let layout = *tree.layout(outer)?;
                let mut style = tree.style(inner)?.clone();
                style.box_sizing = BoxSizing::BorderBox;
                style.size.width = Dimension::length(layout.size.width);
                style.size.height = Dimension::auto();
                style.min_size = Size::auto();
                style.max_size = Size::auto();
                style.margin = Rect::zero();
                style.inset = Rect::auto();
                style.padding = layout.padding.map(LengthPercentage::length);
                style.border = layout.border.map(LengthPercentage::length);
                tree.set_style(inner, style)?;
                let inner_available = Size {
                    width: AvailableSpace::Definite(layout.size.width),
                    height: AvailableSpace::MaxContent,
                };
                compute_tree_layout(tree, inner, inner_available, self.measurer)?;
                let natural = tree.layout(inner)?;
                let height = layout_content_height(natural) as f32;
                if !height.is_finite()
                    || !layout.size.width.is_finite()
                    || !layout.size.height.is_finite()
                {
                    return Err(LayoutError("non-finite inline containment size".to_owned()));
                }
                let mut probe = tree.style(block)?.clone();
                if probe.size.height != Dimension::length(height) {
                    probe.size.height = Dimension::length(height);
                    tree.set_style(block, probe)?;
                    changed = true;
                } else if natural.size.height != layout.size.height {
                    // A track, flex allocation or height limit constrained the grid.
                    let mut final_style = tree.style(inner)?.clone();
                    final_style.size.height = Dimension::length(layout.size.height);
                    tree.set_style(inner, final_style)?;
                    compute_tree_layout(tree, inner, inner_available, self.measurer)?;
                }
            }
            if !changed {
                return Ok(());
            }
        }
        Err(LayoutError(
            "inline containment did not converge".to_owned(),
        ))
    }
}
