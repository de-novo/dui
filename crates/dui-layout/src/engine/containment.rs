//! Inline size containment has different inline and block intrinsic contributions.
//! Keep a grid in its parent with an empty inline contribution, then measure its
//! contents at the allocated width. Records still point to the original model
//! parent, so detached layout does not create a box in the returned tree.

use super::{
    box_style::BoxContainment,
    content_box::layout_content_height,
    inline::line_box::InlineStrut,
    leaf_context::LeafContext,
    output::LayoutError,
    solver::compute_tree_layout,
    tree_build::{builder::Builder, record::record_unresolved},
};
use crate::measure::TextStyle;
use std::collections::BTreeSet;
use taffy::{
    AvailableSpace, NodeId,
    prelude::{
        AlignItems, BoxSizing, Dimension, Display, GridAutoFlow, LengthPercentage, Position, Rect,
        Size, Style, TaffyTree,
    },
    style_helpers::flex,
};

/// Inline-size containment of a box with element children is not laid out.
pub(super) const INLINE_SIZE_UNSUPPORTED: &str =
    "containment: inline-size containment of a box with element children is not laid out";

/// Why the contents of a size-contained box cannot be laid out apart from it.
const ESCAPING: &str = "a positioned descendant is placed outside the box";

/// A length in pixels; percentages and calculations are not known before layout.
fn fixed_length(value: LengthPercentage) -> Option<f64> {
    match value.expand() {
        taffy::style::ExpandedLengthPercentage::Length(px) => Some(f64::from(px)),
        taffy::style::ExpandedLengthPercentage::Percent(_)
        | taffy::style::ExpandedLengthPercentage::Calc(_) => None,
    }
}

pub(super) struct Boundary {
    outer: NodeId,
    inner: NodeId,
    block: NodeId,
}

/// A box sized as if it had no contents. The contents are laid out in the final box.
pub(super) struct SizeBoundary {
    outer: NodeId,
    inner: NodeId,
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

/// The style that gives a detached box exactly the border box of `layout`.
fn fixed_size_style(mut style: Style, layout: &taffy::Layout) -> Style {
    style.box_sizing = BoxSizing::BorderBox;
    style.size = layout.size.map(Dimension::length);
    style.min_size = Size::auto();
    style.max_size = Size::auto();
    style.margin = Rect::zero();
    style.inset = Rect::auto();
    style.padding = layout.padding.map(LengthPercentage::length);
    style.border = layout.border.map(LengthPercentage::length);
    style
}

impl LeafContext {
    fn contained(size: Size<f64>) -> Self {
        Self {
            text: String::new(),
            style: TextStyle::default(),
            container_normal_line_height: None,
            container_strut: InlineStrut {
                ascent: 0.0,
                descent: 0.0,
                leading: None,
                trim: super::text_rules::BoxTrim::default(),
                spacing: (0.0, 0.0),
                under_first: 0.0,
                above: 0.0,
                exact: false,
            },
            intrinsic: None,
            float_rects: Vec::new(),
            replaced_shrink_to_available: false,
            no_wrap: false,
            longest_line: false,
            fills_last_line: false,
            width_unit: None,
            whole_height: false,
            measure_insets: Size {
                width: 0.0,
                height: 0.0,
            },
            inline_tokens: Vec::new(),
            text_indent: None,
            no_content: true,
            max_lines: None,
            min_lines: 0,
            contained_size: Some(size.map(Some)),
            first_baseline: None,
            control_baseline: None,
        }
    }

    /// The known sizes of a leaf with each contained axis at its contained size plus its
    /// padding and border.
    pub(super) fn contained_known(&self, known: Size<Option<f32>>) -> Size<Option<f32>> {
        let Some(size) = self.contained_size else {
            return known;
        };
        Size {
            width: known.width.or(size
                .width
                .map(|width| (width + self.measure_insets.width) as f32)),
            height: known.height.or(size
                .height
                .map(|height| (height + self.measure_insets.height) as f32)),
        }
    }
}

impl BoxContainment {
    /// The contained size of a leaf: every axis of size containment, or the inline axis of
    /// inline-size containment, whose contents are then laid out at that width (CSS
    /// Containment 2 §3.3; Chrome 159 lays `Ag` out in a 0px wide inline-block and keeps its
    /// height).
    pub(super) fn leaf_size(&self) -> Option<Size<Option<f64>>> {
        match (self.size, self.inline) {
            (Some(size), _) => Some(size.map(|axis| Some(axis.unwrap_or(0.0)))),
            (None, Some(width)) => Some(Size {
                width: Some(width),
                height: None,
            }),
            (None, None) => None,
        }
    }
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

    /// Take the contents of every size-contained container out of its own sizing
    /// (CSS Containment 2 §containment-size). A case the detached layout cannot reproduce
    /// keeps ordinary layout and says so.
    pub(super) fn prepare_size_containment(&mut self, root: NodeId) -> Result<(), LayoutError> {
        for (node, size) in std::mem::take(&mut self.size_contained) {
            let outer = NodeId::from(node);
            let mut style = self.tree.style(outer)?.clone();
            if !style.size.width.is_auto() && !style.size.height.is_auto() {
                continue;
            }
            // Explicit tracks size an empty grid. A given size replaces them.
            let tracks = style.display == Display::Grid
                && !(style.grid_template_rows.is_empty() && style.grid_template_columns.is_empty());
            let partly_given = size.width.is_some() != size.height.is_some();
            let children = self.tree.children(outer)?;
            let reason = if outer == root {
                Some("the outermost box of a layout pass has no parent to size it")
            } else if tracks && partly_given {
                Some("the tracks of a grid size one axis and a given size the other")
            } else if !independent(
                &self.tree,
                outer,
                &BTreeSet::new(),
                style.position.is_positioned(),
            )? {
                Some(ESCAPING)
            } else {
                None
            };
            if let Some(reason) = reason {
                if reason == ESCAPING && self.hold_height(outer, &style, size.height)? {
                    continue;
                }
                if let Some(record) = self.records.iter_mut().find(|r| r.taffy == outer) {
                    record_unresolved(record, &format!("containment: {reason}"));
                }
                continue;
            }
            self.tree.set_children(outer, &[])?;
            let inner = self.tree.new_with_children(style.clone(), &children)?;
            if tracks && size.width.is_none() {
                let empty = self.tree.new_leaf(Style {
                    size: Size::length(0.0),
                    ..Default::default()
                })?;
                self.tree.set_children(outer, &[empty])?;
            } else {
                let size = size.map(|axis| axis.unwrap_or(0.0));
                style.display = Display::Block;
                self.tree.set_style(outer, style)?;
                self.tree
                    .set_node_context(outer, Some(LeafContext::contained(size)))?;
            }
            self.size_boundaries.push(SizeBoundary { outer, inner });
        }
        // A box is final only after the box that holds it.
        let depth = |node: NodeId| {
            std::iter::successors(Some(node), |node| {
                self.records
                    .iter()
                    .find(|record| record.taffy == *node)
                    .and_then(|record| record.parent)
            })
            .count()
        };
        let mut boundaries = std::mem::take(&mut self.size_boundaries);
        boundaries.sort_by_key(|boundary| depth(boundary.outer));
        self.size_boundaries = boundaries;
        Ok(())
    }

    /// Size a contained in-flow block in place when its contents cannot be laid out apart
    /// because a positioned descendant has its containing block outside it. Its width comes
    /// from its container, so only the height depends on the contents: it becomes the
    /// contained height plus padding and border, and the contents overflow (Chrome 159).
    fn hold_height(
        &mut self,
        node: NodeId,
        style: &Style,
        contained: Option<f64>,
    ) -> Result<bool, LayoutError> {
        let in_flow_block = self.records.iter().any(|record| {
            record.taffy == node
                && record.float.is_none()
                && matches!(
                    record.display.as_deref(),
                    Some("block" | "flow-root" | "list-item")
                )
        }) && !matches!(style.position, Position::Absolute | Position::Fixed)
            && style.size.height.is_auto();
        let parent_is_block = self
            .tree
            .parent(node)
            .and_then(|parent| self.tree.style(parent).ok())
            .is_some_and(|parent| matches!(parent.display, Display::Block | Display::FlowRoot));
        if !in_flow_block || !parent_is_block {
            return Ok(false);
        }
        let edges = match style.box_sizing {
            BoxSizing::ContentBox => Some(0.0),
            BoxSizing::BorderBox => [
                style.padding.top,
                style.padding.bottom,
                style.border.top,
                style.border.bottom,
            ]
            .into_iter()
            .map(fixed_length)
            .sum::<Option<f64>>(),
        };
        let Some(edges) = edges else {
            return Ok(false);
        };
        let mut held = style.clone();
        held.size.height = Dimension::length((contained.unwrap_or(0.0) + edges) as f32);
        self.tree.set_style(node, held)?;
        Ok(true)
    }

    pub(super) fn compute_layout(
        &mut self,
        root: NodeId,
        available: Size<AvailableSpace>,
    ) -> Result<(), LayoutError> {
        self.compute_outer_layout(root, available)?;
        for &SizeBoundary { outer, inner } in &self.size_boundaries {
            let layout = *self.tree.layout(outer)?;
            let style = fixed_size_style(self.tree.style(inner)?.clone(), &layout);
            self.tree.set_style(inner, style)?;
            let available = layout.size.map(AvailableSpace::Definite);
            compute_tree_layout(&mut self.tree, inner, available, self.measurer)?;
        }
        Ok(())
    }

    fn compute_outer_layout(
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
                let mut style = fixed_size_style(tree.style(inner)?.clone(), &layout);
                style.size.height = Dimension::auto();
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
