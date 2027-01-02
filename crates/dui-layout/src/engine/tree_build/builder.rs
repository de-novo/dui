//! The solver tree of one layout, with what the passes know about its boxes.

use super::{item_context::ItemContext, record::Record, table_role::TableRole};
use crate::{
    engine::{
        atomic_inline::known::KnownLayouts,
        box_rules::BoxRules,
        constraint_layout,
        container_units::axis::ScrollbarGutterRisk,
        containment,
        document_scope::DocumentScope,
        fitting_alternative, float_beside_line, intrinsic_limits, lane_grid,
        leaf_context::LeafContext,
        margin_trim,
        optical_insets::OpticalInsets,
        orthogonal,
        output::{CellEnd, LayoutFacts},
        safe_area, slot_placement, static_position, table, units, vertical_reach,
        writing_mode::{WritingModeOrientation, collect_writing_mode_evidence},
    },
    measure::TextMeasurer,
    pixel_snapping::PixelSnapping,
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
    /// The layouts of atomic inline boxes made so far.
    pub(in crate::engine) known: &'a KnownLayouts,
    /// The tables, inner ones first.
    pub(in crate::engine) tables: Vec<NodeId>,
    pub(in crate::engine) table_parts: BTreeMap<u64, table::Part>,
    pub(in crate::engine) table_grids: Vec<table::Table>,
    /// Where the content of the cells ends, by layout node.
    pub(in crate::engine) cell_ends: BTreeMap<u64, CellEnd>,
    pub(in crate::engine) table_roles: BTreeMap<u64, TableRole>,
    pub(in crate::engine) table_caption_bottom: BTreeSet<u64>,
    pub(in crate::engine) child_item_context: ItemContext,
    /// The builder is inside an element with `display: none`, which has no lines to measure.
    pub(in crate::engine) undisplayed: bool,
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
    /// Boxes with element children that a style contains on their inline axis, with the width
    /// the contents count as.
    pub(in crate::engine) inline_contained: BTreeMap<u64, f64>,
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
    /// The grids whose items stack in lanes, by model id.
    pub(in crate::engine) lane_grids: BTreeMap<String, lane_grid::Stack>,
    /// Sizes in steps, quarter turns and chosen baselines, by model id.
    pub(in crate::engine) box_rules: BTreeMap<String, BoxRules>,
    /// The axes along which containers show their first fitting child, by model id.
    pub(in crate::engine) fitting_alternatives: BTreeMap<String, fitting_alternative::Axes>,
    /// The elements whose margins could not take off their optical insets.
    pub(in crate::engine) optical_frames_kept: BTreeSet<String>,
    /// The insets of the boxes that have some, by model id.
    pub(in crate::engine) optical_insets: BTreeMap<String, OpticalInsets>,
    /// The elements whose computed `pixelSnapping` is not `auto`.
    pub(in crate::engine) pixel_snapping: BTreeMap<String, PixelSnapping>,
    /// The boxes whose children are rows of a wheel or under a lens ([`crate::wheel`]).
    pub(in crate::engine) wheels: BTreeMap<String, crate::wheel::Wheel>,
    /// The boxes that draw copies of their content ([`crate::repeated_copies`]).
    pub(in crate::engine) replicators: BTreeMap<String, crate::repeated_copies::Replicator>,
    /// The bar slots of the elements that have one, by model id.
    pub(in crate::engine) slots: BTreeMap<String, slot_placement::Slot>,
    /// Containers whose own size ignores their contents, by layout node.
    pub(in crate::engine) size_contained: BTreeMap<u64, Size<Option<f64>>>,
    pub(in crate::engine) size_boundaries: Vec<containment::SizeBoundary>,
    pub(in crate::engine) capped_column_items: BTreeSet<u64>,
    /// Drawings with only a ratio, which take the width of their room.
    pub(super) room_filling_drawings: BTreeSet<u64>,
    pub(in crate::engine) intrinsic_limits: Vec<intrinsic_limits::IntrinsicLimits>,
    pub(in crate::engine) writing_mode_evidence: BTreeMap<String, WritingModeOrientation>,
    /// The vertical subtrees laid out in their own logical frame.
    pub(in crate::engine) orthogonal: orthogonal::Orthogonal,
    /// Boxes outside a vertical writing mode whose size or position it changes.
    pub(in crate::engine) writing_mode_reach: BTreeMap<String, &'static str>,
    pub(in crate::engine) scrollbar_gutter_risks: BTreeMap<String, ScrollbarGutterRisk>,
    pub(in crate::engine) scrollbar_environment: Option<sm::ScrollbarEnvironment>,
    /// The gutter the root element asks of the viewport.
    pub(in crate::engine) viewport_gutter: Option<sm::ViewportGutter>,
    /// The overflow of the body is that of the viewport.
    pub(in crate::engine) body_scrolls_viewport: bool,
    /// Absolutely positioned boxes met after inline content, by model id: what their static
    /// position needs once the lines are laid out.
    pub(in crate::engine) inline_static: BTreeMap<String, static_position::Hypothetical>,
    /// The floats met after inline content, with the lines they stand beside.
    pub(in crate::engine) floats_in_lines: Vec<float_beside_line::FloatsInLines>,
}

/// Where the document has vertical text, and which boxes it reaches.
pub(in crate::engine) struct WritingModes {
    evidence: BTreeMap<String, WritingModeOrientation>,
    orthogonal: orthogonal::Orthogonal,
    reach: BTreeMap<String, &'static str>,
}

impl WritingModes {
    pub(in crate::engine) fn of(root: &sm::Node) -> Self {
        let orthogonal = orthogonal::Orthogonal::of(root);
        let mut evidence = BTreeMap::new();
        collect_writing_mode_evidence(root, None, &mut evidence);
        evidence.retain(|id, _| !orthogonal.covers(id));
        let reach = vertical_reach::reasons(root, &evidence);
        Self {
            evidence,
            orthogonal,
            reach,
        }
    }
}

impl<'a> Builder<'a> {
    pub(in crate::engine) fn new(
        scope: &DocumentScope,
        containers: &'a units::Containers,
        writing_modes: WritingModes,
        scrollbar_environment: Option<sm::ScrollbarEnvironment>,
        (measurer, known): (&'a mut dyn TextMeasurer, &'a KnownLayouts),
    ) -> Self {
        let mut builder = Self {
            env: scope.env,
            tree: TaffyTree::new(),
            records: Vec::new(),
            measurer,
            known,
            tables: Vec::new(),
            table_parts: BTreeMap::new(),
            table_grids: Vec::new(),
            cell_ends: BTreeMap::new(),
            table_roles: BTreeMap::new(),
            table_caption_bottom: BTreeSet::new(),
            child_item_context: ItemContext::Flow,
            undisplayed: false,
            root_id: None,
            root_line_height: scope.root.and_then(|(line_height, _)| line_height),
            root_font_units: scope.root.map(|(_, font)| font).unwrap_or_default(),
            root_element_seen: scope.root.is_some(),
            outer_containers: scope.inherited.font_state.containers_below,
            containers,
            inline_facts: LayoutFacts::new(),
            boundaries: Vec::new(),
            contained: BTreeSet::new(),
            inline_contained: BTreeMap::new(),
            layout_contained: BTreeSet::new(),
            margin_trims: Vec::new(),
            safe_area_ignores: BTreeMap::new(),
            edge_constraints: BTreeMap::new(),
            popover_arrows: BTreeMap::new(),
            max_items_per_line: BTreeMap::new(),
            lane_grids: BTreeMap::new(),
            box_rules: BTreeMap::new(),
            fitting_alternatives: BTreeMap::new(),
            optical_frames_kept: BTreeSet::new(),
            optical_insets: BTreeMap::new(),
            pixel_snapping: BTreeMap::new(),
            wheels: BTreeMap::new(),
            replicators: BTreeMap::new(),
            slots: BTreeMap::new(),
            size_contained: BTreeMap::new(),
            size_boundaries: Vec::new(),
            capped_column_items: BTreeSet::new(),
            room_filling_drawings: BTreeSet::new(),
            intrinsic_limits: Vec::new(),
            writing_mode_evidence: writing_modes.evidence,
            orthogonal: writing_modes.orthogonal,
            writing_mode_reach: writing_modes.reach,
            scrollbar_gutter_risks: BTreeMap::new(),
            scrollbar_environment,
            viewport_gutter: None,
            body_scrolls_viewport: false,
            inline_static: BTreeMap::new(),
            floats_in_lines: Vec::new(),
        };
        builder.tree.disable_rounding();
        builder
    }
}
