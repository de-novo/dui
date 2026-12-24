//! Size containment, and the layout of contents that are apart from their box.
//!
//! Inline size containment has different inline and block intrinsic contributions.
//! Keep a box in its parent with an empty inline contribution, then measure its
//! contents at the allocated width. Records still point to the original model
//! parent, so detached layout does not create a box in the returned tree.

mod inline_size;

pub(super) use inline_size::UNSUPPORTED as INLINE_SIZE_UNSUPPORTED;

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
use taffy::{
    AvailableSpace, NodeId,
    prelude::{
        BoxSizing, Dimension, Display, LengthPercentage, Position, Rect, Size, Style, TaffyTree,
    },
};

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

/// Whether a box out of the flow has the same size and place in any containing block:
/// no inset ties it to one (CSS 2.1 §10.3.7 and §10.6.4 leave it at its static position), and
/// no size or edge is a share of one.
fn placed_without_containing_block(style: &Style) -> bool {
    use taffy::style::{ExpandedDimension, ExpandedLengthPercentageAuto, LengthPercentageAuto};

    let fixed = |value: Dimension| matches!(value.expand(), ExpandedDimension::Length(_));
    let edge_fixed = |edge: LengthPercentageAuto| {
        matches!(
            edge.expand(),
            ExpandedLengthPercentageAuto::Length(_) | ExpandedLengthPercentageAuto::Auto
        )
    };
    let edges = |rect: Rect<LengthPercentageAuto>| [rect.left, rect.right, rect.top, rect.bottom];
    let padding = style.padding;
    matches!(style.position, Position::Absolute | Position::Fixed)
        && edges(style.inset).into_iter().all(|inset| inset.is_auto())
        && fixed(style.size.width)
        && fixed(style.size.height)
        && [
            style.min_size.width,
            style.min_size.height,
            style.max_size.width,
            style.max_size.height,
        ]
        .into_iter()
        .all(edge_fixed)
        && edges(style.margin).into_iter().all(edge_fixed)
        && [padding.left, padding.right, padding.top, padding.bottom]
            .into_iter()
            .all(|edge| fixed_length(edge).is_some())
}

// An escaping positioned box must keep its original containing block, which a detached
// layout cannot supply.
fn independent(
    tree: &TaffyTree<LeafContext>,
    node: NodeId,
    positioned: bool,
) -> Result<bool, LayoutError> {
    for child in tree.children(node)? {
        let style = tree.style(child)?;
        let position = style.position;
        let outside =
            position == Position::Fixed || (position == Position::Absolute && !positioned);
        if (outside && !placed_without_containing_block(style))
            || !independent(tree, child, positioned || position.is_positioned())?
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether the box scrolls, whose scroll extent comes from the contents in it.
fn scrolls(style: &Style) -> bool {
    [style.overflow.x, style.overflow.y]
        .iter()
        .any(|axis| axis.is_scroll_container())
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
            floats_on_line: 0.0,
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
            } else if !independent(&self.tree, outer, style.position.is_positioned())? {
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
        // A box in a contained box takes one round more to reach the outermost height.
        for _ in 0..4 + self.boundaries.len() {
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
