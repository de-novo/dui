//! Runs the passes of one layout in order.

use super::{
    after_layout, anchor, atomic_baseline,
    atomic_inline::{
        known::KnownLayouts,
        replay::{
            replay_inline_atomic_contexts, replay_inside_tables,
            resolve_inline_atomic_percentage_heights,
        },
    },
    baseline_group,
    box_tree::absolute_root_box,
    column_constraints::{
        apply_multicol_postprocess, constrain_multicol_heights, constrain_multicol_widths,
    },
    constraint_layout,
    container_units::resolution::resolve_container_query_lengths,
    content_box::layout_content_height,
    content_rows,
    document_scope::document_scope,
    facts::layout_facts,
    fitting_alternative, flex_shares, flexible_rows, float_beside_line,
    float_lines::{float_line_constraints, floats_on_lines, update_float_line_contexts},
    float_shape,
    inline::{items::TransformStyles, truncation_line::prepare_inline_truncations},
    intrinsic_limits, lane_grid, leaf_baselines, line_clamp, margin_trim, math, max_items_per_line,
    multicol, optical_insets, orthogonal,
    out_of_flow::prepare_inline_out_of_flow,
    output::{BoxNode, BoxTree, LayoutError, LayoutFacts, LayoutInput, Size2},
    percentage_tracks, percentage_widths,
    percentages::resolution::{resolve_flow_heights, resolve_percentage_length_expressions},
    placement, pretty, quarter_turns, ratio_items,
    reflow::{fit_static_position_boxes, reflow_column_blocks, reflow_percentage_caps},
    root_sizing::{RootSizing, RootWidthSpace, root_stretch_fit_width},
    ruby, scroll, size_steps, slot_placement, split_inline,
    style_values::keyword,
    svg_geometry::apply_svg_geometry,
    table,
    transforms::transform_styles,
    tree_build::builder::{Builder, WritingModes},
    tree_shift::{apply_scrollbar_content_shifts, translate_tree},
    units,
};
use crate::{measure::TextMeasurer, turns::turn};
use dui_core::source_model as sm;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};
use taffy::{
    AvailableSpace, NodeId,
    prelude::{Dimension, Size},
};

/// Laid-out boxes before their transforms are applied.
#[derive(Clone)]
pub(super) struct Layout {
    pub(super) tree: BoxTree,
    pub(super) facts: LayoutFacts,
    pub(super) transforms: TransformStyles,
}

impl Layout {
    pub(super) fn with_transforms(mut self, model: &sm::SourceModel) -> (BoxTree, LayoutFacts) {
        let settled = sm::settled(model);
        let model = settled.as_ref().unwrap_or(model);
        if self.transforms.values().any(|style| style.asks_for_depth())
            && let Some(component) = model
                .components
                .iter()
                .find(|component| component.id == self.tree.component)
        {
            for id in crate::transform::unmodeled_groups(&component.root) {
                if let Some(style) = self.transforms.get_mut(&id) {
                    style.grouped = true;
                }
            }
        }
        let mut fits = std::collections::BTreeMap::new();
        let component = model
            .components
            .iter()
            .find(|component| component.id == self.tree.component);
        if let Some(component) = component {
            crate::subtree_fit::Fits::of(&component.root).place(&mut self.tree.root, &mut fits);
        }
        crate::transform::apply(&mut self.tree.root, &self.transforms, fits);
        if let Some(component) = component {
            crate::particle_view::place(&mut self.tree.root, &component.root);
        }
        self.tree.root.drop_spare_room();
        (self.tree, self.facts)
    }
}

/// What stays the same in the passes of one layout.
#[derive(Clone, Copy)]
struct PassInput<'a> {
    model: &'a sm::SourceModel,
    input: &'a LayoutInput,
    ids: &'a BTreeSet<String>,
    root_sizing: RootSizing<'a>,
    known: &'a KnownLayouts,
}

impl PassInput<'_> {
    fn viewport(&self) -> Size2 {
        Size2 {
            width: self.input.width,
            height: self.input.height,
        }
    }

    /// The layout is the outermost one, not that of an inline box inside another.
    fn outermost(&self) -> bool {
        self.root_sizing.outer.is_none()
    }

    /// The space the root is laid out in.
    fn available(&self) -> Size<AvailableSpace> {
        Size {
            width: match self.root_sizing.width_space {
                RootWidthSpace::Definite => AvailableSpace::Definite(self.root_width() as f32),
                RootWidthSpace::MinContent => AvailableSpace::MinContent,
                RootWidthSpace::MaxContent => AvailableSpace::MaxContent,
            },
            height: AvailableSpace::Definite(self.input.height as f32),
        }
    }

    fn root_width(&self) -> f64 {
        self.root_sizing.width_basis.unwrap_or(self.input.width)
    }
}

pub(super) async fn layout_impl(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
    ids: &BTreeSet<String>,
    resolve_flow: bool,
    root_sizing: RootSizing<'_>,
) -> Result<Layout, LayoutError> {
    let own = KnownLayouts::default();
    let pass = PassInput {
        model,
        input,
        ids,
        root_sizing,
        known: root_sizing.known.unwrap_or(&own),
    };
    let wanted = units::wants_containers(model, &input.component);
    let mut containers = units::Containers::new();
    let mut layout = layout_pass(pass, measurer, resolve_flow, &containers).await?;
    // Font sizes, line heights and inherited lengths in container units need the size of a
    // container that is laid out in the same pass. One more pass knows it; each nested
    // container can take another one.
    for _ in 0..if wanted { 4 } else { 0 } {
        let known = units::containers(&layout.facts);
        if known == containers {
            break;
        }
        containers = known;
        layout = layout_pass(pass, measurer, resolve_flow, &containers).await?;
    }
    Ok(layout)
}

/// `::before` and `::after` boxes lay out as the first and last child of their element.
fn with_generated_boxes<'m>(
    root: &'m sm::Node,
    measurer: &mut dyn TextMeasurer,
) -> Cow<'m, sm::Node> {
    let symbols = crate::symbols::present(root);
    let markers = root.has_list_markers();
    if !symbols && !markers && !root.has_generated_boxes() {
        return Cow::Borrowed(root);
    }
    let mut root = root.clone();
    root.attach_generated_boxes();
    if markers {
        root.attach_list_markers();
    }
    if symbols {
        crate::symbols::prepare(&mut root, measurer);
    }
    Cow::Owned(root)
}

/// The passes of one layout with the containers known so far.
async fn layout_pass(
    pass: PassInput<'_>,
    measurer: &mut dyn TextMeasurer,
    resolve_flow: bool,
    containers: &units::Containers,
) -> Result<Layout, LayoutError> {
    let PassInput {
        model,
        input,
        root_sizing,
        ..
    } = pass;
    let component = model
        .components
        .iter()
        .find(|component| component.id == input.component)
        .ok_or_else(|| LayoutError(format!("component not found: {}", input.component)))?;
    let whole_root = with_generated_boxes(&component.root, measurer);
    let whole_root = whole_root.as_ref();
    turn().await;
    let scope = document_scope(model, whole_root, input, root_sizing.outer, measurer);
    // The parts are already in the model of an independent layout inside this one.
    let formulas = pass
        .outermost()
        .then(|| math::prepare(whole_root, &scope, measurer))
        .flatten();
    let whole_root = formulas
        .as_ref()
        .map_or(whole_root, |formulas| &formulas.root);
    let broken = pass
        .outermost()
        .then(|| split_inline::split(whole_root, &scope.inherited, scope.env))
        .flatten();
    let component_root = broken.as_ref().unwrap_or(whole_root);
    let scrollbars = model
        .environment
        .as_ref()
        .and_then(|environment| environment.scrollbar);
    let writing_modes = WritingModes::of(component_root);
    turn().await;
    let mut builder = Builder::new(
        &scope,
        containers,
        writing_modes,
        scrollbars,
        (measurer, pass.known),
    );
    if pass.outermost() {
        builder.note_viewport_gutter(component_root, &scope.inherited);
    }
    let Some(root) = builder.build_root(component_root, &scope.inherited).await? else {
        return Err(LayoutError(
            "component expands to no layout nodes".to_owned(),
        ));
    };
    turn().await;
    builder.rehome_fixed_boxes()?;
    let gutter = builder.viewport_gutter.clone().unwrap_or_default();
    let whole_viewport = pass;
    let mut pass = pass;
    if gutter.left + gutter.right > 0.0 {
        let width = (pass.root_width() - gutter.left - gutter.right).max(0.0);
        pass.root_sizing = pass.root_sizing.in_width(width);
    }
    size_root(&mut builder, root, pass)?;
    turn().await;
    ruby::prepare_room(&mut builder)?;
    let available = pass.available();
    let bases = if resolve_flow {
        resolve_flow_heights(&mut builder)?
    } else {
        BTreeMap::new()
    };
    solve_sizes(&mut builder, root, available, pass).await?;
    settle_float_lines(&mut builder, root, available).await?;
    settle_flow(&mut builder, root, available).await?;
    turn().await;
    // Flex negotiation, intrinsic sizing or a later constraint can change
    // the used height. Discard the entire dependent layout in that case.
    // The retry leaves all in-flow percentage calculations unresolved.
    if !heights_hold(&builder, bases)? {
        drop(builder);
        return Box::pin(layout_pass(whole_viewport, measurer, false, containers)).await;
    }
    settle_placement(&mut builder, root, available).await?;
    turn().await;
    let mut root_box = absolute_root_box(&builder, root)?;
    orthogonal::graft(&mut root_box, &mut builder.orthogonal);
    let multicol = multicol::node_facts(&builder);
    apply_multicol_postprocess(&mut root_box, &multicol);
    apply_svg_geometry(&mut root_box, component_root);
    shift_scrolled_content(&builder, &mut root_box);
    if !root_sizing.line_marks {
        atomic_baseline::remove_line_marks(&mut root_box);
    }
    if pass.outermost()
        && let Some(record) = builder.records.iter().find(|record| record.taffy == root)
    {
        let direction = keyword(&scope.inherited.values, sm::StyleProperty::WritingDirection);
        let page_rtl = placement::page_rtl(component_root, &builder.tree, root, direction);
        placement::place_root(&mut root_box, record, &builder.tree, page_rtl, input.width);
    }
    if gutter.left > 0.0 {
        translate_tree(&mut root_box, gutter.left, 0.0);
    }
    turn().await;
    if pass.outermost() {
        let assume = root_sizing.page.no_open_bars;
        scroll::growing_boxes::settle_absent_bars(&mut builder, &root_box, assume);
    }
    let mut facts = layout_facts(&builder);
    if broken.is_some() {
        split_inline::join(&mut root_box, whole_root);
        split_inline::join_facts(&mut facts);
    }
    turn().await;
    apply_to_boxes(&builder, &mut root_box, pass)?;
    let transforms = transform_styles(&builder, !pass.outermost());
    if let Some(formulas) = formulas {
        math::join(&mut root_box, &mut facts, formulas);
    }
    Ok(Layout {
        tree: BoxTree {
            component: input.component.clone(),
            viewport: pass.viewport(),
            root: root_box,
        },
        facts,
        transforms,
    })
}

/// A root with an automatic width fills the space it is in.
fn size_root(
    builder: &mut Builder<'_>,
    root: NodeId,
    pass: PassInput<'_>,
) -> Result<(), LayoutError> {
    let mut root_style = builder
        .tree
        .style(root)
        .cloned()
        .map_err(|error| LayoutError(error.to_string()))?;
    if pass.root_sizing.width_space == RootWidthSpace::Definite
        && root_style.size.width == Dimension::auto()
    {
        root_style.size.width =
            Dimension::length(root_stretch_fit_width(&root_style, pass.root_width()) as f32);
    }
    builder
        .tree
        .set_style(root, root_style)
        .map_err(|error| LayoutError(error.to_string()))?;
    Ok(())
}

/// Solves the sizes, again after each step that learns a length from the sizes before it.
async fn solve_sizes(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
    pass: PassInput<'_>,
) -> Result<(), LayoutError> {
    builder.prepare_containment(pass.ids, root)?;
    turn().await;
    builder.prepare_size_containment(root)?;
    turn().await;
    table::prepare(builder)?;
    turn().await;
    content_rows::apply(builder)?;
    turn().await;
    percentage_widths::settle(
        builder,
        root,
        available,
        pass.root_sizing.width_from_contents,
    )?;
    turn().await;
    builder.compute_layout(root, available)?;
    turn().await;
    if margin_trim::apply(builder)? {
        builder.compute_layout(root, available)?;
        turn().await;
    }
    if pass.outermost() && placement::join_root_margins(builder, root)? {
        builder.compute_layout(root, available)?;
        turn().await;
    }
    if !builder.table_grids.is_empty() {
        table::apply_widths(builder, root, available)?;
        turn().await;
        replay_inside_tables(builder, root, available)?;
        turn().await;
        table::apply_heights(builder, root, available)?;
        turn().await;
    }
    resolve_container_query_lengths(builder, root, available)?;
    turn().await;
    resolve_percentage_length_expressions(
        builder,
        root,
        available,
        pass.viewport(),
        pass.root_sizing.percentage_bases,
    )?;
    turn().await;
    percentage_tracks::resolve(builder, root, available)?;
    turn().await;
    intrinsic_limits::resolve(builder, root, available)
}

/// Lays the lines out again beside the floats, until the floats stay where they are.
async fn settle_float_lines(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    // The line contexts start empty. Only a float can shorten a line, so
    // without one there is no need to build a preliminary copy of the boxes.
    if !builder.records.iter().any(|record| record.float.is_some()) {
        return Ok(());
    }
    let mut unconverged_float_lines = Vec::new();
    let wrap_inputs: BTreeMap<String, float_shape::WrapInput> = builder
        .records
        .iter()
        .filter(|record| record.float.is_some())
        .filter_map(|record| Some((record.model_id.clone(), record.wrap_shape.clone()?)))
        .collect();
    let mut wrap_problems = BTreeMap::new();
    for pass in 0..8 {
        let moved = float_beside_line::place(builder)?;
        if moved {
            builder.compute_layout(root, available)?;
            turn().await;
        }
        let preliminary = absolute_root_box(builder, root)?;
        let preliminary_facts = layout_facts(builder);
        let (shapes, problems) = float_shape::resolve_all(&preliminary, &wrap_inputs, &|id| {
            preliminary_facts.get(id).map(|fact| fact.margin)
        });
        wrap_problems = problems;
        let constraints = float_line_constraints(&preliminary, &preliminary_facts, &shapes);
        let mut widths = BTreeMap::new();
        floats_on_lines(&preliminary, &preliminary_facts, &mut widths);
        let updated = update_float_line_contexts(builder, &constraints, &widths)?;
        if updated.is_empty() && !moved {
            unconverged_float_lines.clear();
            break;
        }
        builder.compute_layout(root, available)?;
        turn().await;
        unconverged_float_lines = if pass == 7 { updated } else { Vec::new() };
    }
    float_beside_line::report_unproven(builder, root, unconverged_float_lines.is_empty())?;
    for record in &mut builder.records {
        if let Some(problem) = wrap_problems.get(&record.model_id) {
            let reason = format!("{problem}; the lines wrap around the margin box");
            if !record.unresolved.contains(&reason) {
                record.unresolved.push(reason);
            }
        }
    }
    if !unconverged_float_lines.is_empty() {
        for record in &mut builder.records {
            if unconverged_float_lines
                .iter()
                .any(|id| id == &record.model_id)
            {
                let reason = "float: line-box constraints did not converge".to_owned();
                if !record.unresolved.contains(&reason) {
                    record.unresolved.push(reason);
                }
            }
        }
    }
    Ok(())
}

/// Settles columns, rows, clamped lines and the contents of atomic inline boxes, which can
/// change the flow around them.
async fn settle_flow(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    if constrain_multicol_widths(builder)? {
        builder.compute_layout(root, available)?;
        turn().await;
    }
    if constrain_multicol_heights(builder, root)? {
        builder.compute_layout(root, available)?;
        turn().await;
    }
    reflow_column_blocks(builder, root, available)?;
    turn().await;
    reflow_percentage_caps(builder, root, available)?;
    turn().await;
    ratio_items::settle(builder, root, available)?;
    turn().await;
    flexible_rows::settle(builder, root, available)?;
    turn().await;
    line_clamp::apply(builder, root, available)?;
    turn().await;
    replay_inline_atomic_contexts(builder, root, available)?;
    turn().await;
    resolve_inline_atomic_percentage_heights(builder)
}

/// Whether the boxes still have the heights that percentages were resolved against.
fn heights_hold(builder: &Builder<'_>, bases: BTreeMap<u64, f64>) -> Result<bool, LayoutError> {
    for (id, basis) in bases {
        let layout = builder
            .tree
            .layout(NodeId::from(id))
            .map_err(|error| LayoutError(error.to_string()))?;
        let actual = layout_content_height(layout);
        if (actual - basis).abs() > 0.0001 || !actual.is_finite() {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Settles what depends on finished sizes: items that are left out or moved, anchored and
/// out-of-flow boxes, and cut lines.
async fn settle_placement(
    builder: &mut Builder<'_>,
    root: NodeId,
    available: Size<AvailableSpace>,
) -> Result<(), LayoutError> {
    optical_insets::report(builder);
    flex_shares::apply(builder, root, available)?;
    turn().await;
    size_steps::apply(builder, root, available)?;
    turn().await;
    quarter_turns::apply(builder, root, available)?;
    turn().await;
    leaf_baselines::apply(builder, root, available)?;
    turn().await;
    baseline_group::apply(builder, root, available)?;
    turn().await;
    fitting_alternative::apply(builder, root, available)?;
    turn().await;
    max_items_per_line::apply(builder, root, available)?;
    turn().await;
    lane_grid::apply(builder, root, available)?;
    turn().await;
    slot_placement::apply(builder, root, available)?;
    turn().await;
    constraint_layout::apply(builder, root, available)?;
    turn().await;
    fit_static_position_boxes(builder, root, available)?;
    turn().await;
    anchor::apply(builder, root, available)?;
    turn().await;
    prepare_inline_out_of_flow(builder)?;
    pretty::report(builder)?;
    turn().await;
    prepare_inline_truncations(builder)
}

/// Moves the content of boxes with a scrollbar on its start side.
fn shift_scrolled_content(builder: &Builder<'_>, root_box: &mut BoxNode) {
    let scrollbar_shifts = builder
        .records
        .iter()
        .filter(|record| {
            record.scrollbar_content_shift.0.abs() > 0.0001
                || record.scrollbar_content_shift.1.abs() > 0.0001
        })
        .map(|record| (record.model_id.clone(), record.scrollbar_content_shift))
        .collect::<BTreeMap<_, _>>();
    apply_scrollbar_content_shifts(root_box, &scrollbar_shifts);
}

/// Adds what is read from finished boxes: scroll positions and the placements of
/// [`after_layout`].
fn apply_to_boxes(
    builder: &Builder<'_>,
    root_box: &mut BoxNode,
    pass: PassInput<'_>,
) -> Result<(), LayoutError> {
    let page = pass.outermost().then_some(pass.root_sizing.page.scroll);
    scroll::apply(builder, root_box, pass.viewport(), page)?;
    after_layout::apply(
        builder,
        root_box,
        pass.model,
        pass.viewport(),
        pass.outermost(),
    );
    Ok(())
}
