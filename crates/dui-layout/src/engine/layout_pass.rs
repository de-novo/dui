//! Runs the passes of one layout in order.

use super::{
    anchor, atomic_baseline,
    atomic_inline::replay::{
        replay_inline_atomic_contexts, resolve_inline_atomic_percentage_heights,
    },
    box_tree::absolute_root_box,
    column_constraints::{
        apply_multicol_postprocess, constrain_multicol_heights, constrain_multicol_widths,
    },
    constraint_layout,
    container_units::resolution::resolve_container_query_lengths,
    content_box::layout_content_height,
    document_scope::{DocumentScope, document_scope},
    facts::layout_facts,
    fitting_alternative, flexible_rows,
    float_lines::{float_line_constraints, update_float_line_contexts},
    float_shape,
    inline::{items::TransformStyles, truncation_line::prepare_inline_truncations},
    intrinsic_limits, line_clamp, margin_trim, max_items_per_line, multicol, optical_insets,
    orthogonal,
    out_of_flow::prepare_inline_out_of_flow,
    output::{BoxTree, LayoutError, LayoutFacts, LayoutInput, Size2},
    percentages::resolution::{resolve_flow_heights, resolve_percentage_length_expressions},
    placement,
    reflow::{
        fit_static_position_boxes, reflow_column_blocks, reflow_percentage_caps, reflow_ratio_items,
    },
    root_sizing::{RootSizing, RootWidthSpace, root_stretch_fit_width},
    ruby, safe_area, scroll, slot_placement, split_inline,
    style_values::keyword,
    svg_geometry::apply_svg_geometry,
    table,
    transforms::transform_styles,
    tree_build::{builder::Builder, item_context::ItemContext},
    tree_shift::apply_scrollbar_content_shifts,
    units, vertical_reach,
    writing_mode::collect_writing_mode_evidence,
};
use crate::measure::TextMeasurer;
use dui_core::source_model as sm;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};
use taffy::{
    AvailableSpace, NodeId,
    prelude::{Dimension, Size, TaffyTree},
};

/// Laid-out boxes before their transforms are applied.
pub(super) struct Layout {
    pub(super) tree: BoxTree,
    pub(super) facts: LayoutFacts,
    pub(super) transforms: TransformStyles,
}

impl Layout {
    pub(super) fn with_transforms(mut self, model: &sm::SourceModel) -> (BoxTree, LayoutFacts) {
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
        crate::transform::apply(&mut self.tree.root, &self.transforms);
        (self.tree, self.facts)
    }
}

pub(super) fn layout_impl(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
    ids: &BTreeSet<String>,
    resolve_flow: bool,
    root_sizing: RootSizing<'_>,
) -> Result<Layout, LayoutError> {
    let wanted = units::wants_containers(model, &input.component);
    let mut containers = units::Containers::new();
    let mut layout = layout_pass(
        model,
        input,
        measurer,
        ids,
        resolve_flow,
        root_sizing,
        &containers,
    )?;
    // Font sizes, line heights and inherited lengths in container units need the size of a
    // container that is laid out in the same pass. One more pass knows it; each nested
    // container can take another one.
    for _ in 0..if wanted { 4 } else { 0 } {
        let known = units::containers(&layout.facts);
        if known == containers {
            break;
        }
        containers = known;
        layout = layout_pass(
            model,
            input,
            measurer,
            ids,
            resolve_flow,
            root_sizing,
            &containers,
        )?;
    }
    Ok(layout)
}

fn layout_pass(
    model: &sm::SourceModel,
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
    ids: &BTreeSet<String>,
    resolve_flow: bool,
    root_sizing: RootSizing<'_>,
    containers: &units::Containers,
) -> Result<Layout, LayoutError> {
    let RootSizing {
        outer,
        width_space: root_width_space,
        width_basis,
        percentage_bases: root_percentage_bases,
    } = root_sizing;
    let component = model
        .components
        .iter()
        .find(|component| component.id == input.component)
        .ok_or_else(|| LayoutError(format!("component not found: {}", input.component)))?;
    // `::before` and `::after` boxes lay out as the first and last child of their element.
    let symbols = crate::symbols::present(&component.root);
    let component_root = if symbols || component.root.has_generated_boxes() {
        let mut root = component.root.clone();
        root.attach_generated_boxes();
        if symbols {
            crate::symbols::prepare(&mut root, measurer);
        }
        Cow::Owned(root)
    } else {
        Cow::Borrowed(&component.root)
    };
    let component_root = component_root.as_ref();
    let DocumentScope {
        env,
        inherited: document_values,
        root: document_root,
    } = document_scope(model, component_root, input, outer, measurer);
    // The parts are already in the model of an independent layout inside this one.
    let broken = outer
        .is_none()
        .then(|| split_inline::split(component_root, &document_values, env))
        .flatten();
    let whole_root = component_root;
    let component_root = broken.as_ref().unwrap_or(whole_root);
    let orthogonal = orthogonal::Orthogonal::of(component_root);
    let mut writing_mode_evidence = BTreeMap::new();
    collect_writing_mode_evidence(component_root, None, &mut writing_mode_evidence);
    writing_mode_evidence.retain(|id, _| !orthogonal.covers(id));
    let writing_mode_reach = vertical_reach::reasons(component_root, &writing_mode_evidence);
    let scrollbar_gutter_risks = BTreeMap::new();
    let mut builder = Builder {
        env,
        tree: TaffyTree::new(),
        records: Vec::new(),
        measurer,
        tables: Vec::new(),
        table_parts: BTreeMap::new(),
        table_grids: Vec::new(),
        table_roles: BTreeMap::new(),
        table_caption_bottom: BTreeSet::new(),
        child_item_context: ItemContext::Flow,
        root_id: None,
        root_line_height: document_root.and_then(|(line_height, _)| line_height),
        root_font_units: document_root.map(|(_, font)| font).unwrap_or_default(),
        root_element_seen: document_root.is_some(),
        outer_containers: document_values.font_state.containers_below,
        containers,
        inline_facts: LayoutFacts::new(),
        boundaries: Vec::new(),
        contained: BTreeSet::new(),
        layout_contained: BTreeSet::new(),
        margin_trims: Vec::new(),
        safe_area_ignores: BTreeMap::new(),
        edge_constraints: BTreeMap::new(),
        popover_arrows: BTreeMap::new(),
        max_items_per_line: BTreeMap::new(),
        fitting_alternatives: BTreeMap::new(),
        optical_frames_kept: BTreeSet::new(),
        pixel_snapped: BTreeSet::new(),
        slots: BTreeMap::new(),
        size_contained: BTreeMap::new(),
        size_boundaries: Vec::new(),
        capped_column_items: BTreeSet::new(),
        intrinsic_limits: Vec::new(),
        writing_mode_evidence,
        orthogonal,
        writing_mode_reach,
        scrollbar_gutter_risks,
        scrollbar_environment: model
            .environment
            .as_ref()
            .and_then(|environment| environment.scrollbar),
        inline_static: BTreeMap::new(),
    };
    builder.tree.disable_rounding();
    let layout_width = width_basis.unwrap_or(input.width);
    let Some(root) = builder.build_root(component_root, &document_values)? else {
        return Err(LayoutError(
            "component expands to no layout nodes".to_owned(),
        ));
    };
    builder.rehome_fixed_boxes()?;
    let mut root_style = builder
        .tree
        .style(root)
        .cloned()
        .map_err(|error| LayoutError(error.to_string()))?;
    if root_width_space == RootWidthSpace::Definite && root_style.size.width == Dimension::auto() {
        root_style.size.width =
            Dimension::length(root_stretch_fit_width(&root_style, layout_width) as f32);
    }
    builder
        .tree
        .set_style(root, root_style)
        .map_err(|error| LayoutError(error.to_string()))?;
    ruby::prepare_room(&mut builder)?;
    let available = Size {
        width: match root_width_space {
            RootWidthSpace::Definite => AvailableSpace::Definite(layout_width as f32),
            RootWidthSpace::MinContent => AvailableSpace::MinContent,
            RootWidthSpace::MaxContent => AvailableSpace::MaxContent,
        },
        height: AvailableSpace::Definite(input.height as f32),
    };
    let bases = if resolve_flow {
        resolve_flow_heights(&mut builder)?
    } else {
        BTreeMap::new()
    };
    builder.prepare_containment(ids)?;
    builder.prepare_size_containment(root)?;
    table::prepare(&mut builder)?;
    builder.compute_layout(root, available)?;
    if margin_trim::apply(&mut builder)? {
        builder.compute_layout(root, available)?;
    }
    if outer.is_none() && placement::join_root_margins(&mut builder, root)? {
        builder.compute_layout(root, available)?;
    }
    if !builder.table_grids.is_empty() {
        table::apply_widths(&mut builder, root, available)?;
        table::apply_heights(&mut builder, root, available)?;
    }
    resolve_container_query_lengths(&mut builder, root, available)?;
    resolve_percentage_length_expressions(
        &mut builder,
        root,
        available,
        Size2 {
            width: input.width,
            height: input.height,
        },
        root_percentage_bases,
    )?;
    intrinsic_limits::resolve(&mut builder, root, available)?;
    let mut unconverged_float_lines = Vec::new();
    let wrap_inputs: BTreeMap<String, float_shape::WrapInput> = builder
        .records
        .iter()
        .filter(|record| record.float.is_some())
        .filter_map(|record| Some((record.model_id.clone(), record.wrap_shape.clone()?)))
        .collect();
    let mut wrap_problems = BTreeMap::new();
    for pass in 0..8 {
        let preliminary = absolute_root_box(&builder, root)?;
        let preliminary_facts = layout_facts(&builder);
        let (shapes, problems) = float_shape::resolve_all(&preliminary, &wrap_inputs, &|id| {
            preliminary_facts.get(id).map(|fact| fact.margin)
        });
        wrap_problems = problems;
        let constraints = float_line_constraints(&preliminary, &preliminary_facts, &shapes);
        let updated = update_float_line_contexts(&mut builder, &constraints)?;
        if updated.is_empty() {
            unconverged_float_lines.clear();
            break;
        }
        builder.compute_layout(root, available)?;
        unconverged_float_lines = if pass == 7 { updated } else { Vec::new() };
    }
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
    if constrain_multicol_widths(&mut builder)? {
        builder.compute_layout(root, available)?;
    }
    if constrain_multicol_heights(&mut builder, root)? {
        builder.compute_layout(root, available)?;
    }
    reflow_column_blocks(&mut builder, root, available)?;
    reflow_percentage_caps(&mut builder, root, available)?;
    reflow_ratio_items(&mut builder, root, available)?;
    flexible_rows::settle(&mut builder, root, available)?;
    line_clamp::apply(&mut builder, root, available)?;
    replay_inline_atomic_contexts(&mut builder, root, available)?;
    resolve_inline_atomic_percentage_heights(&mut builder)?;
    // Flex negotiation, intrinsic sizing or a later constraint can change
    // the used height. Discard the entire dependent layout in that case.
    // The retry leaves all in-flow percentage calculations unresolved.
    for (id, basis) in bases {
        let layout = builder
            .tree
            .layout(NodeId::from(id))
            .map_err(|error| LayoutError(error.to_string()))?;
        let actual = layout_content_height(layout);
        if (actual - basis).abs() > 0.0001 || !actual.is_finite() {
            drop(builder);
            return layout_pass(model, input, measurer, ids, false, root_sizing, containers);
        }
    }
    optical_insets::report(&mut builder);
    fitting_alternative::apply(&mut builder, root, available)?;
    max_items_per_line::apply(&mut builder, root, available)?;
    slot_placement::apply(&mut builder, root, available)?;
    constraint_layout::apply(&mut builder, root, available)?;
    fit_static_position_boxes(&mut builder, root, available)?;
    anchor::apply(&mut builder, root, available)?;
    prepare_inline_out_of_flow(&mut builder)?;
    prepare_inline_truncations(&mut builder)?;
    let mut root_box = absolute_root_box(&builder, root)?;
    orthogonal::graft(&mut root_box, &mut builder.orthogonal);
    let multicol = multicol::node_facts(&builder);
    apply_multicol_postprocess(&mut root_box, &multicol);
    apply_svg_geometry(&mut root_box, component_root);
    let scrollbar_shifts = builder
        .records
        .iter()
        .filter(|record| {
            record.scrollbar_content_shift.0.abs() > 0.0001
                || record.scrollbar_content_shift.1.abs() > 0.0001
        })
        .map(|record| (record.model_id.clone(), record.scrollbar_content_shift))
        .collect::<BTreeMap<_, _>>();
    apply_scrollbar_content_shifts(&mut root_box, &scrollbar_shifts);
    let page_rtl = placement::page_rtl(
        component_root,
        &builder.tree,
        root,
        keyword(&document_values.values, sm::StyleProperty::WritingDirection),
    );
    if !root_percentage_bases.atomic_probe {
        atomic_baseline::remove_line_marks(&mut root_box);
    }
    if outer.is_none()
        && let Some(record) = builder.records.iter().find(|record| record.taffy == root)
    {
        placement::place_root(&mut root_box, record, &builder.tree, page_rtl, input.width);
    }
    let mut facts = layout_facts(&builder);
    if broken.is_some() {
        split_inline::join(&mut root_box, whole_root);
        split_inline::join_facts(&mut facts);
    }
    scroll::apply(
        &builder,
        &mut root_box,
        Size2 {
            width: input.width,
            height: input.height,
        },
        outer.is_some(),
    )?;
    if outer.is_none() {
        safe_area::apply(
            &mut root_box,
            &builder.safe_area_ignores,
            model
                .environment
                .as_ref()
                .and_then(|environment| environment.safe_area)
                .unwrap_or_default(),
            Size2 {
                width: input.width,
                height: input.height,
            },
        );
    }
    let anchors: BTreeMap<String, String> = builder
        .records
        .iter()
        .filter_map(|record| Some((record.model_id.clone(), record.placement_anchor.clone()?)))
        .collect();
    crate::popover_arrow::apply(
        &mut root_box,
        &crate::popover_arrow::Arrows {
            wanted: &builder.popover_arrows,
            anchors: &anchors,
        },
    );
    crate::pixel_snapping::mark(&mut root_box, &builder.pixel_snapped);
    Ok(Layout {
        tree: BoxTree {
            component: input.component.clone(),
            viewport: Size2 {
                width: input.width,
                height: input.height,
            },
            root: root_box,
        },
        facts,
        transforms: transform_styles(&builder, outer.is_some()),
    })
}
