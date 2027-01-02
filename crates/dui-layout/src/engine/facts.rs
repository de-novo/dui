//! Reports what the layout proves about each box.

use super::{
    container_units::{
        axis::ContainerAxis,
        bases::sized_container,
        sizing_proof::{
            container_axis_input_independent, container_dimension_proven,
            container_display_supports_size_containment, container_type_establishes,
            scroller_holds_contents,
        },
    },
    float_beside_line,
    inline::items::InlineItem,
    output::{EdgeSizes, LayoutFacts, NodeLayoutFacts, TurningFacts},
    relative_offset,
    tree_build::builder::Builder,
};
use std::collections::BTreeMap;

pub(super) fn layout_facts(builder: &Builder<'_>) -> LayoutFacts {
    let mut facts = builder.inline_facts.clone();
    let indices: BTreeMap<_, _> = builder
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| (u64::from(record.taffy), index))
        .collect();
    for (index, record) in builder.records.iter().enumerate() {
        facts
            .entry(record.model_id.clone())
            .or_insert_with(|| record_facts(builder, &indices, index));
        for item in &record.inline_items {
            if let Some(subtree) = &item.subtree {
                for (id, fact) in &subtree.facts {
                    facts.entry(id.clone()).or_insert_with(|| fact.clone());
                }
            }
            facts
                .entry(item.id.clone())
                .or_insert_with(|| item_facts(item))
                .turning
                .line_margins = (item.margin_top, item.margin_bottom);
        }
    }
    facts
}

/// What the layout proves about the box of a record.
fn record_facts(
    builder: &Builder<'_>,
    indices: &BTreeMap<u64, usize>,
    index: usize,
) -> NodeLayoutFacts {
    let record = &builder.records[index];
    let margin = builder
        .tree
        .layout(record.taffy)
        .map(|layout| EdgeSizes {
            left: f64::from(layout.margin.left),
            top: f64::from(layout.margin.top) - float_beside_line::lowered(builder, record.taffy),
            right: f64::from(layout.margin.right),
            bottom: f64::from(layout.margin.bottom),
        })
        .unwrap_or_default();
    NodeLayoutFacts {
        resolved_insets: record.resolved_insets.clone(),
        display: record.display.clone(),
        position: record.position.clone(),
        float: record.float.clone(),
        overflow_x: record.overflow_x.clone(),
        overflow_y: record.overflow_y.clone(),
        moved: record.transformed,
        relative_offset: builder
            .tree
            .style(record.taffy)
            .map(relative_offset::of)
            .unwrap_or_default(),
        margin,
        effective_zoom: Some(record.effective_zoom),
        inline_item: None,
        vertical_bar_open: record.vertical_bar_open,
        scrollbar_inline_unknowns: record.scrollbar_inline_unknowns.clone(),
        scrollbar_block_unknowns: record.scrollbar_block_unknowns.clone(),
        max_lines: record.max_lines,
        pretty_wrapped: record.inline_tokens.first().is_some_and(|t| t.pretty)
            && record.column_count.is_none()
            && record.column_width.is_none()
            && !record.inline_no_wrap
            && builder
                .tree
                .get_node_context(record.taffy)
                .is_some_and(|leaf| leaf.float_rects.is_empty()),
        capped_column_minimum: builder
            .capped_column_items
            .contains(&u64::from(record.taffy)),
        cell_end: builder.cell_ends.get(&u64::from(record.taffy)).copied(),
        inline_size_contained: builder.contained.contains(&record.model_id),
        layout_contained: builder.layout_contained.contains(&record.model_id),
        inline_size_input_proven: container_type_establishes(
            record.container_type.as_deref(),
            ContainerAxis::Inline,
        ) && container_display_supports_size_containment(
            record.display.as_deref(),
        ) && container_dimension_proven(record, ContainerAxis::Inline)
            && container_axis_input_independent(builder, indices, index, ContainerAxis::Inline, 0),
        scroller_holds_contents: scroller_holds_contents(builder, indices, index),
        query_container: sized_container(builder, indices, index),
        textarea_style: if record.tag.as_deref() == Some("textarea") {
            builder
                .tree
                .get_node_context(record.taffy)
                .map(|leaf| leaf.style.clone())
        } else {
            None
        },
        turning: TurningFacts {
            line_margins: (0.0, 0.0),
            upright: builder
                .orthogonal
                .upright
                .get(&record.model_id)
                .cloned()
                .map(Box::new),
        },
    }
}

/// What the layout proves about an inline box, which has no record of its own.
fn item_facts(item: &InlineItem) -> NodeLayoutFacts {
    NodeLayoutFacts {
        resolved_insets: None,
        display: Some(item.display.clone()),
        position: item.position.clone(),
        float: None,
        overflow_x: None,
        overflow_y: None,
        moved: item
            .paint_transform
            .as_ref()
            .is_some_and(|style| style.holds_descendants()),
        relative_offset: (0.0, 0.0),
        margin: EdgeSizes::default(),
        effective_zoom: Some(item.effective_zoom),
        inline_item: Some(item.atomic),
        vertical_bar_open: false,
        scrollbar_inline_unknowns: Vec::new(),
        scrollbar_block_unknowns: Vec::new(),
        max_lines: None,
        pretty_wrapped: false,
        cell_end: None,
        inline_size_contained: false,
        layout_contained: false,
        capped_column_minimum: false,
        inline_size_input_proven: false,
        scroller_holds_contents: false,
        textarea_style: None,
        query_container: None,
        turning: TurningFacts::default(),
    }
}
