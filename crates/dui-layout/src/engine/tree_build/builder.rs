//! The solver tree of one layout, with what the passes know about its boxes.

use super::{item_context::ItemContext, record::Record, table_role::TableRole};
use crate::{
    engine::{
        constraint_layout, container_units::axis::ScrollbarGutterRisk, containment,
        fitting_alternative, intrinsic_limits, leaf_context::LeafContext, margin_trim, orthogonal,
        output::LayoutFacts, safe_area, slot_placement, static_position, table, units,
        writing_mode::WritingModeOrientation,
    },
    measure::TextMeasurer,
    style::{LayoutEnvironment, QueryContainers, RootFontUnits},
};
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};
use taffy::{
    NodeId,
    prelude::{Size, TaffyTree},
};

pub(in crate::engine) struct Builder<'a> {
    pub(in crate::engine) env: LayoutEnvironment,
    pub(in crate::engine) tree: TaffyTree<LeafContext>,
    pub(in crate::engine) records: Vec<Record>,
    pub(in crate::engine) measurer: &'a mut dyn TextMeasurer,
    /// The tables, inner ones first.
    pub(in crate::engine) tables: Vec<NodeId>,
    pub(in crate::engine) table_parts: BTreeMap<u64, table::Part>,
    pub(in crate::engine) table_grids: Vec<table::Table>,
    pub(in crate::engine) table_roles: BTreeMap<u64, TableRole>,
    pub(in crate::engine) table_caption_bottom: BTreeSet<u64>,
    pub(in crate::engine) child_item_context: ItemContext,
    pub(in crate::engine) root_id: Option<String>,
    pub(in crate::engine) root_line_height: Option<f64>,
    pub(in crate::engine) root_font_units: RootFontUnits,
    pub(in crate::engine) root_element_seen: bool,
    /// Query containers around the laid-out part of the document, and the sizes of those in
    /// it that an earlier pass has proven.
    pub(in crate::engine) outer_containers: QueryContainers,
    pub(in crate::engine) containers: &'a units::Containers,
    pub(in crate::engine) inline_facts: LayoutFacts,
    pub(in crate::engine) boundaries: Vec<containment::Boundary>,
    pub(in crate::engine) contained: BTreeSet<String>,
    /// The boxes with layout containment, by model id.
    pub(in crate::engine) layout_contained: BTreeSet<String>,
    /// Block containers with `marginTrim`, in tree order.
    pub(in crate::engine) margin_trims: Vec<(NodeId, margin_trim::Trim)>,
    /// The elements that extend into the safe area, by model id.
    pub(in crate::engine) safe_area_ignores: BTreeMap<String, safe_area::Ignore>,
    /// The `edgeConstraint` texts of the elements, by model id.
    pub(in crate::engine) edge_constraints: BTreeMap<String, constraint_layout::Constrained>,
    /// The `popoverArrowEdge` and direction of the boxes that ask for an arrow, by model id.
    pub(in crate::engine) popover_arrows: BTreeMap<String, crate::popover_arrow::Wanted>,
    /// The `maxItemsPerLine` of wrapping flex containers, by model id.
    pub(in crate::engine) max_items_per_line: BTreeMap<String, usize>,
    /// The axes along which containers show their first fitting child, by model id.
    pub(in crate::engine) fitting_alternatives: BTreeMap<String, fitting_alternative::Axes>,
    /// The elements whose margins could not take off their optical insets.
    pub(in crate::engine) optical_frames_kept: BTreeSet<String>,
    /// The elements whose computed `pixelSnapping` is `round`.
    pub(in crate::engine) pixel_snapped: BTreeSet<String>,
    /// The bar slots of the elements that have one, by model id.
    pub(in crate::engine) slots: BTreeMap<String, slot_placement::Slot>,
    /// Containers whose own size ignores their contents, by layout node.
    pub(in crate::engine) size_contained: BTreeMap<u64, Size<Option<f64>>>,
    pub(in crate::engine) size_boundaries: Vec<containment::SizeBoundary>,
    pub(in crate::engine) capped_column_items: BTreeSet<u64>,
    pub(in crate::engine) intrinsic_limits: Vec<intrinsic_limits::IntrinsicLimits>,
    pub(in crate::engine) writing_mode_evidence: BTreeMap<String, WritingModeOrientation>,
    /// The vertical subtrees laid out in their own logical frame.
    pub(in crate::engine) orthogonal: orthogonal::Orthogonal,
    /// Boxes outside a vertical writing mode whose size or position it changes.
    pub(in crate::engine) writing_mode_reach: BTreeMap<String, &'static str>,
    pub(in crate::engine) scrollbar_gutter_risks: BTreeMap<String, ScrollbarGutterRisk>,
    pub(in crate::engine) scrollbar_environment: Option<sm::ScrollbarEnvironment>,
    /// Absolutely positioned boxes met after inline content, by model id: what their static
    /// position needs once the lines are laid out.
    pub(in crate::engine) inline_static: BTreeMap<String, static_position::Hypothetical>,
}
