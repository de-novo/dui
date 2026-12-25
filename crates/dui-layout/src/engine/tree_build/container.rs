//! Builds an element that has child boxes.

use super::{
    box_frame::{BoxFrame, RecordInput},
    builder::Builder,
    element_box::ElementBox,
    item_context::{self, ItemContext, capped_column_minimum},
    record::Record,
    table_role::{TableRole, caption_side_bottom},
};
use crate::{
    engine::{
        box_style::BoxContainment,
        containment,
        inline::{flow_children::flow_starts_with_inline_content, line_box::fallback_inline_strut},
        intrinsic_limits, line_clamp, margin_trim, natural_ratio,
        reasons::split_scrollbar_unresolved,
        style_values::keyword,
        table, text_rules,
    },
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use taffy::{
    NodeId, Style,
    prelude::{Dimension, Display, LengthPercentageAuto},
};

const TEXT_BOX_TRIM_BLOCK_CHILDREN: &str =
    "textBoxTrim: trimming the first and last lines inside block children is not laid out yet";

/// A drawing keeps the ratio of its natural size, and has that size when it has no other.
fn keep_drawing_ratio(style: &mut Style, natural: (f64, f64)) {
    let (width, height) = natural;
    if style.aspect_ratio.is_none() && width > 0.0 && height > 0.0 {
        style.aspect_ratio = Some((width / height) as f32);
        if style.size.width == Dimension::auto() && style.size.height == Dimension::auto() {
            style.size.width = Dimension::length(width as f32);
            style.size.height = Dimension::length(height as f32);
        }
    }
}

/// The first and last formatted lines of a box with block children are inside those
/// children; trimming through them is not laid out.
fn line_edge_reasons(boxed: &ElementBox<'_>) -> Vec<String> {
    let values = &boxed.style.values;
    let mut reasons = Vec::new();
    if keyword(values, sm::StyleProperty::TextBoxTrim).is_some_and(|trim| trim != "none")
        && text_rules::trims_its_lines(boxed.display())
    {
        reasons.push(TEXT_BOX_TRIM_BLOCK_CHILDREN.to_owned());
    }
    if text_rules::has_baseline_offset(&boxed.style) {
        reasons.push(text_rules::BASELINE_OFFSET_BLOCK_CHILDREN.to_owned());
    }
    reasons
}

impl Builder<'_> {
    /// Builds the box of an element and those of its children. With `full_line` each child is
    /// a line of its own.
    pub(super) async fn build_container(
        &mut self,
        mut boxed: ElementBox<'_>,
        full_line: bool,
    ) -> NodeId {
        let element = boxed.element;
        let (mut solver, frame) =
            self.box_frame(&element.id, &boxed.style, Some(&element.tag), false);
        let mut fills_room = false;
        if element.tag == "svg"
            && let Some(intrinsic) = boxed.intrinsic
            && let Some(natural) = intrinsic.pair()
        {
            if intrinsic.only_ratio {
                natural_ratio::apply(&mut solver, natural);
                fills_room = natural_ratio::fill_room(&mut solver);
            }
            keep_drawing_ratio(&mut solver, natural);
        }
        self.drop_unplaced_marker(&mut boxed, full_line);
        self.child_item_context.resolve_row_basis(&mut solver);
        self.child_item_context
            .resolve_block_minimum(&mut solver, boxed.display(), &element.tag);
        item_context::resolve_ratio_maximum(&mut solver, &element.tag);
        item_context::resolve_ratio_minimum(&mut solver, &element.tag);
        let previous_context = self.child_item_context;
        self.child_item_context = ItemContext::children_of(&solver);
        let children = self.build_container_children(&boxed, full_line).await;
        self.child_item_context = previous_context;
        let ordered = self.ordered_children(&children, boxed.role);
        if keyword(&boxed.style.values, sm::StyleProperty::Direction) == Some("overlay") {
            self.overlay_children(&ordered);
        }
        if previous_context == ItemContext::Flow && solver.display == Display::Flex {
            self.cap_column_minimums(&solver, &ordered);
        }
        self.size_drawings_by_row(&solver, &ordered);
        self.flex_item_rules(&solver, &boxed.style, &ordered);
        let node = self
            .tree
            .new_with_children(solver, &ordered)
            .expect("allocate element");
        if fills_room {
            self.room_filling_drawings.insert(u64::from(node));
        }
        self.intrinsic_limits
            .extend(intrinsic_limits::IntrinsicLimits::of(node, &boxed.style));
        self.note_table_role(node, boxed.role, &boxed.style);
        for child in &children {
            if let Some(record) = self
                .records
                .iter_mut()
                .find(|record| record.taffy == *child && record.parent.is_none())
            {
                record.parent = Some(node);
            }
        }
        self.record_container(node, boxed, &frame);
        node
    }

    fn drop_unplaced_marker(&self, boxed: &mut ElementBox<'_>, full_line: bool) {
        if boxed.list_marker.is_some()
            && (matches!(
                boxed.role,
                Some(
                    TableRole::Table
                        | TableRole::HeaderGroup
                        | TableRole::RowGroup
                        | TableRole::FooterGroup
                        | TableRole::Row
                )
            ) || full_line)
        {
            boxed.drop_list_marker("markers in table or single-atomic-line layout are not modeled");
        }
        if boxed
            .list_marker
            .as_ref()
            .is_some_and(|marker| marker.outside)
            && !flow_starts_with_inline_content(boxed.element, &boxed.style, self.env)
        {
            boxed.drop_list_marker(
                "outside alignment to a descendant block's first line is not modeled",
            );
        }
    }

    async fn build_container_children(
        &mut self,
        boxed: &ElementBox<'_>,
        full_line: bool,
    ) -> Vec<NodeId> {
        let (element, style) = (boxed.element, &boxed.style);
        if let Some(role) = boxed.role.filter(|role| table::holds_parts(Some(*role))) {
            // The solver's rows are flex and grid boxes, but a cell is no item of them.
            self.child_item_context = ItemContext::Flow;
            let nodes: Vec<&sm::Node> = element.visual_children().iter().collect();
            return self.build_table_children(&nodes, style, role).await;
        }
        if full_line {
            return self
                .build_nodes(element.visual_children(), style, None)
                .await;
        }
        if let Some(content) = self.build_generated_content(element, style) {
            return content;
        }
        self.build_children_with_anonymous_tables(element, style, boxed.list_marker.as_ref())
            .await
    }

    /// The children in the order they are laid out: by `order`, and in a table with its
    /// captions, header and footer in their places.
    fn ordered_children(&self, children: &[NodeId], role: Option<TableRole>) -> Vec<NodeId> {
        let mut ordered = children.to_vec();
        ordered.sort_by_key(|child| {
            self.records
                .iter()
                .find(|record| record.taffy == *child)
                .map(|record| record.order)
                .unwrap_or(0)
        });
        if role != Some(TableRole::Table) {
            return ordered;
        }
        let mut top_captions = Vec::new();
        let mut bottom_captions = Vec::new();
        let mut headers = Vec::new();
        let mut rows = Vec::new();
        let mut footers = Vec::new();
        for child in ordered {
            match self.table_roles.get(&u64::from(child)).copied() {
                Some(TableRole::Caption) => {
                    if self.table_caption_bottom.contains(&u64::from(child)) {
                        bottom_captions.push(child);
                    } else {
                        top_captions.push(child);
                    }
                }
                Some(TableRole::HeaderGroup) if headers.is_empty() => headers.push(child),
                Some(TableRole::FooterGroup) if footers.is_empty() => footers.push(child),
                _ => rows.push(child),
            }
        }
        [top_captions, headers, rows, footers, bottom_captions].concat()
    }

    /// Every child shares the one cell, whatever its own grid placement says.
    fn overlay_children(&mut self, children: &[NodeId]) {
        for &child in children {
            let mut item = self.tree.style(child).expect("built overlay item").clone();
            item.grid_column = taffy::style_helpers::line(1);
            item.grid_row = taffy::style_helpers::line(1);
            self.tree
                .set_style(child, item)
                .expect("place overlay item");
        }
    }

    fn cap_column_minimums(&mut self, column: &Style, children: &[NodeId]) {
        for &child in children {
            if let Some(height) = capped_column_minimum(&self.tree, column, child) {
                let mut item = self.tree.style(child).expect("built flex item").clone();
                item.min_size.height = LengthPercentageAuto::length(height);
                self.tree
                    .set_style(child, item)
                    .expect("set automatic minimum");
                self.capped_column_items.insert(u64::from(child));
            }
        }
    }

    /// Gives drawings with only a ratio an automatic width again where the row sets their
    /// height.
    fn size_drawings_by_row(&mut self, row: &Style, children: &[NodeId]) {
        for &child in children {
            if !self.room_filling_drawings.contains(&u64::from(child)) {
                continue;
            }
            let mut item = self.tree.style(child).expect("built flex item").clone();
            if natural_ratio::follows_row_height(row, &item) {
                item.size.width = Dimension::auto();
                self.tree
                    .set_style(child, item)
                    .expect("size drawing by its row");
            }
        }
    }

    pub(super) fn note_table_role(
        &mut self,
        node: NodeId,
        role: Option<TableRole>,
        style: &ComputedStyle,
    ) {
        if let Some(role) = role {
            self.table_roles.insert(u64::from(node), role);
            if role == TableRole::Caption && caption_side_bottom(style) {
                self.table_caption_bottom.insert(u64::from(node));
            }
        }
    }

    fn record_container(&mut self, node: NodeId, boxed: ElementBox<'_>, frame: &BoxFrame) {
        let (element, style) = (boxed.element, &boxed.style);
        let (mut unresolved, scroll_indicator_evidence) =
            split_scrollbar_unresolved(style.unresolved.clone());
        unresolved.extend(line_edge_reasons(&boxed));
        let containment = BoxContainment::of(style, self.env, boxed.font_size);
        // The shapes of a drawing are no lines of the box around it either.
        if containment.layout || element.tag == "svg" {
            self.layout_contained.insert(element.id.clone());
        }
        if let Some(trim) = margin_trim::Trim::of(&style.values) {
            self.margin_trims.push((node, trim));
        }
        self.note_placement(&element.id, style);
        if let Some(size) = containment.size {
            self.size_contained.insert(u64::from(node), size);
        } else if let Some(width) = containment.inline {
            self.inline_contained.insert(u64::from(node), width);
            let [by_contain, by_container] = containment::INLINE_SIZE_UNSUPPORTED;
            let container = style.values.contains_key(&sm::StyleProperty::ContainerType);
            let reason = if container { by_container } else { by_contain };
            unresolved.push(reason.to_owned());
        }
        let record = self.record(RecordInput {
            id: element.id.clone(),
            kind: "element".to_owned(),
            tag: Some(element.tag.clone()),
            node,
            parent: boxed.parent,
            style,
            font_size: boxed.font_size,
            frame,
            unresolved,
            scroll_indicator_evidence,
        });
        self.records.push(Record {
            list_marker: boxed.list_marker,
            container_strut: fallback_inline_strut(self.env.font.lh.unwrap_or(19.2)),
            clamp: line_clamp::Clamp::of_block(style, &element.tag),
            ..record
        });
        if let Some(part) = boxed.part {
            self.table_parts.insert(u64::from(node), part);
        }
        if boxed.role == Some(TableRole::Table) {
            self.tables.push(node);
        }
    }
}
