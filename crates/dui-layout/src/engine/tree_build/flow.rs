//! Builds the children of a block and the anonymous blocks around their inline runs.

use super::{builder::Builder, item_context::ItemContext, leaf::LeafSpec};
use crate::{
    engine::{
        element_style::inherited_only,
        inline::{
            content::inline_content_for_parts,
            display::{element_inline_display, inline_display},
            flow_children::{
                FlowChild, FlowInlineNode, escaping_out_of_flow, inline_node_has_content,
                inline_run_has_content, split_flow_node,
            },
            item_bounds::inline_item_inside_laid_out_subtree,
        },
        list_marker::{PreparedListMarker, list_marker_token},
        model_text::subtree_text,
        reasons::{INLINE_STATIC_POSITION_UNKNOWN, push_unresolved_once},
        replaced::lengths::REPLACED_SIZE_UNKNOWN,
        static_position,
        style_values::keyword,
        text_style::{specified_font_size_of, text_style},
    },
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use taffy::{NodeId, prelude::Size};

impl<'a> Builder<'a> {
    pub(in crate::engine) fn build_anonymous_block(
        &mut self,
        parts: &[FlowInlineNode<'_>],
        inherited: &ComputedStyle,
        first_inflow_child: bool,
        marker: Option<&PreparedListMarker>,
    ) -> Option<NodeId> {
        if parts.is_empty() && marker.is_none() {
            return None;
        }
        let mut style = inherited_only(inherited);
        // The lines of an anonymous block are the containing block's lines.
        if let Some(spacing) = inherited.values.get(&sm::StyleProperty::LineSpacing) {
            style
                .values
                .insert(sm::StyleProperty::LineSpacing, spacing.clone());
        }
        if !first_inflow_child {
            // CSS Text 3 §8.1: without each-line only the element's first formatted
            // line is indented. A later anonymous block is not that line.
            style.values.remove(&sm::StyleProperty::TextIndent);
        }
        style.values.insert(
            sm::StyleProperty::Display,
            sm::StyleValue::Keyword {
                value: "block".to_owned(),
            },
        );
        let (items, mut inline_tokens) = inline_content_for_parts(parts, self.env, self.measurer);
        if let Some(marker) = marker {
            inline_tokens.insert(0, list_marker_token(marker, inherited, self.measurer));
        }
        if inline_tokens.is_empty() {
            return None;
        }
        if items.iter().enumerate().any(|(index, item)| {
            !inline_item_inside_laid_out_subtree(&items, index)
                && item
                    .unresolved
                    .iter()
                    .any(|reason| reason.starts_with(REPLACED_SIZE_UNKNOWN))
        }) {
            let reason = format!("inline content: {REPLACED_SIZE_UNKNOWN}");
            if !style.unresolved.contains(&reason) {
                style.unresolved.push(reason);
            }
        }
        let mut text = parts
            .iter()
            .map(|part| subtree_text(std::slice::from_ref(part.node)))
            .collect::<String>();
        if let Some(marker) = marker.filter(|marker| !marker.outside) {
            text.insert_str(0, &marker.text);
        }
        let text_style = text_style(&style, self.env);
        let align = keyword(&style.values, sm::StyleProperty::TextAlign).map(str::to_owned);
        let id = format!("anonymous-block/{}", self.records.len());
        let node = self.leaf(LeafSpec {
            id,
            kind: "anonymous-block".to_owned(),
            tag: None,
            style: &style,
            text,
            text_style,
            intrinsic: None,
            inline_items: items,
            inline_tokens,
            list_marker: None,
            inline_align: align,
            parent: None,
            measure_insets: Size {
                width: 0.0,
                height: 0.0,
            },
        });
        // CSS Overflow 3 §text-overflow ignores the anonymous block containers generated
        // around inline content: the truncation mode and clipping precondition come from
        // the non-anonymous block container that established the inline formatting context.
        if keyword(&inherited.values, sm::StyleProperty::InlineTruncation) == Some("ellipsis")
            && let Some(record) = self.records.iter_mut().find(|record| record.taffy == node)
        {
            record.inline_truncation = true;
            record.inline_truncation_overflow_x =
                keyword(&inherited.values, sm::StyleProperty::OverflowX).map(str::to_owned);
            record.inline_truncation_overflow_y =
                keyword(&inherited.values, sm::StyleProperty::OverflowY).map(str::to_owned);
        }
        Some(node)
    }

    fn flush_anonymous_block(
        &mut self,
        inline_run: &mut Vec<FlowInlineNode<'_>>,
        inherited: &ComputedStyle,
        first_inflow_child: bool,
        marker: Option<&PreparedListMarker>,
    ) -> Option<NodeId> {
        let parts = std::mem::take(inline_run);
        self.build_anonymous_block(&parts, inherited, first_inflow_child, marker)
    }

    pub(in crate::engine) fn build_children_with_anonymous_tables(
        &mut self,
        element: &sm::Element,
        inherited: &ComputedStyle,
        marker: Option<&PreparedListMarker>,
    ) -> Vec<NodeId> {
        let refs: Vec<&sm::Node> = element.visual_children().iter().collect();
        self.build_flow_children(&refs, inherited, marker)
    }

    /// Build an out-of-flow box met in inline content. Its static position comes from the
    /// placeholder its line keeps (see `static_position`) once the lines are laid out.
    /// Returns whether the line needs that placeholder.
    fn build_out_of_flow(
        &mut self,
        part: &FlowInlineNode<'_>,
        after_inline_content: bool,
    ) -> (Vec<NodeId>, bool) {
        let nodes = self.build_node(part.node, &part.inherited, None);
        let sm::Node::Element(element) = part.node else {
            return (nodes, after_inline_content);
        };
        let (style, display) = element_inline_display(element, &part.inherited, self.env);
        let line = if after_inline_content {
            static_position::Line::AfterContent
        } else if static_position::starts_away_from_the_edge(&part.inherited)
            && inline_display(&display)
        {
            static_position::Line::Empty
        } else {
            return (nodes, false);
        };
        let font_size = specified_font_size_of(&style, self.env, self.env.root_font_size);
        if let Some(hypothetical) = static_position::Hypothetical::of(
            &style,
            &display,
            &part.inherited,
            self.env,
            font_size,
            line,
        ) {
            self.inline_static.insert(element.id.clone(), hypothetical);
        }
        let reasons = static_position::unknown(&style, line, INLINE_STATIC_POSITION_UNKNOWN);
        for record in self
            .records
            .iter_mut()
            .filter(|record| nodes.contains(&record.taffy))
        {
            for reason in reasons.into_iter().flatten() {
                push_unresolved_once(&mut record.unresolved, reason);
            }
        }
        (nodes, true)
    }

    pub(in crate::engine) fn build_flow_children(
        &mut self,
        nodes: &[&sm::Node],
        inherited: &ComputedStyle,
        marker: Option<&PreparedListMarker>,
    ) -> Vec<NodeId> {
        let mut children = Vec::new();
        let mut pending_marker = marker;
        let mut inline_run: Vec<FlowInlineNode<'_>> = Vec::new();
        let mut has_inflow_child = false;
        // The run starts with the place of an out-of-flow box.
        let mut leading_place = false;
        let child_items = self.child_item_context != ItemContext::Flow;
        let mut index = 0usize;
        while index < nodes.len() {
            let child = nodes[index];
            if !child_items
                && let Some((table, length)) = self.build_table_around(&nodes[index..], inherited)
            {
                let marker_for_line = if !has_inflow_child {
                    pending_marker
                } else {
                    None
                };
                if let Some(node) = self.flush_anonymous_block(
                    &mut inline_run,
                    inherited,
                    !has_inflow_child,
                    marker_for_line,
                ) {
                    if marker_for_line.is_some() {
                        pending_marker = None;
                    }
                    children.push(node);
                }
                children.extend(table);
                has_inflow_child = true;
                index += length;
                continue;
            }
            if child_items {
                let before = children.len();
                children.extend(self.build_node(child, inherited, None));
                has_inflow_child |= children.len() != before;
                index += 1;
                continue;
            }
            let mut pieces = Vec::new();
            split_flow_node(child, inherited, self.env, &mut pieces);
            for piece in pieces {
                match piece {
                    FlowChild::Inline(part) => {
                        let mut escaping = Vec::new();
                        escaping_out_of_flow(part.node, &part.inherited, self.env, &mut escaping);
                        let mut after_content = inline_run_has_content(&inline_run, self.env);
                        after_content |= !escaping.is_empty()
                            && inline_node_has_content(part.node, &part.inherited, self.env);
                        for child in &escaping {
                            children.extend(self.build_out_of_flow(child, after_content).0);
                        }
                        inline_run.push(part);
                    }
                    FlowChild::OutOfFlow(part) => {
                        let after_content = inline_run_has_content(&inline_run, self.env);
                        let (nodes, keeps_place) = self.build_out_of_flow(&part, after_content);
                        children.extend(nodes);
                        // The line keeps a placeholder where the box would have been.
                        if keeps_place {
                            leading_place |= !after_content;
                            inline_run.push(part);
                        }
                    }
                    FlowChild::Hidden(part) => {
                        children.extend(self.build_node(part.node, &part.inherited, None));
                    }
                    FlowChild::Block {
                        node,
                        inherited: block_inherited,
                    } => {
                        if std::mem::take(&mut leading_place)
                            && !inline_run_has_content(&inline_run, self.env)
                        {
                            // Only places: no line box, so the block is still the first one.
                            children.extend(self.flush_anonymous_block(
                                &mut inline_run,
                                inherited,
                                !has_inflow_child,
                                None,
                            ));
                        }
                        let marker_for_line = if !has_inflow_child {
                            pending_marker
                        } else {
                            None
                        };
                        if let Some(anonymous) = self.flush_anonymous_block(
                            &mut inline_run,
                            inherited,
                            !has_inflow_child,
                            marker_for_line,
                        ) {
                            if marker_for_line.is_some() {
                                pending_marker = None;
                            }
                            children.push(anonymous);
                            has_inflow_child = true;
                        }
                        let before = children.len();
                        children.extend(self.build_node(node, &block_inherited, None));
                        has_inflow_child |= children.len() != before;
                    }
                }
            }
            index += 1;
        }
        let marker_for_line = if !has_inflow_child {
            pending_marker
        } else {
            None
        };
        if let Some(node) = self.flush_anonymous_block(
            &mut inline_run,
            inherited,
            !has_inflow_child,
            marker_for_line,
        ) {
            children.push(node);
        }
        children
    }
}
