//! Builds the children of a block and the anonymous blocks around their inline runs.

use super::{
    builder::Builder, item_context::ItemContext, leaf::LeafSpec, text_run::leading_text_run,
};
use crate::{
    engine::{
        element_style::inherited_only,
        float_beside_line,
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
        style_values::{keyword, physical_float_side},
        text_style::{specified_font_size_of, text_style},
    },
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use taffy::{NodeId, prelude::Size};

/// The children of a block so far, and the inline content after the last one.
struct Flow<'a> {
    inherited: &'a ComputedStyle,
    /// The list marker, for the first line of the flow.
    marker: Option<&'a PreparedListMarker>,
    children: Vec<NodeId>,
    inline_run: Vec<FlowInlineNode<'a>>,
    has_inflow_child: bool,
    /// The run starts with the place of an out-of-flow box.
    leading_place: bool,
    /// The floats met inside the run, after content.
    run_floats: Vec<NodeId>,
}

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
        let (items, mut inline_tokens) =
            inline_content_for_parts(parts, self.env, self.measurer, self.known);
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

    pub(in crate::engine) async fn build_children_with_anonymous_tables(
        &mut self,
        element: &sm::Element,
        inherited: &ComputedStyle,
        marker: Option<&PreparedListMarker>,
    ) -> Vec<NodeId> {
        let refs: Vec<&sm::Node> = element.visual_children().iter().collect();
        self.build_flow_children(&refs, inherited, marker).await
    }

    /// Build an out-of-flow box met in inline content. Its static position comes from the
    /// placeholder its line keeps (see `static_position`) once the lines are laid out.
    /// Returns whether the line needs that placeholder.
    async fn build_out_of_flow(
        &mut self,
        part: &FlowInlineNode<'_>,
        after_inline_content: bool,
    ) -> (Vec<NodeId>, bool) {
        let nodes = self.build_node(part.node, &part.inherited, None).await;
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

    /// Ends the inline run with an anonymous block. The list marker goes to the first line of
    /// the flow.
    fn flush_inline_run(&mut self, flow: &mut Flow<'_>) {
        let marker = flow.marker.filter(|_| !flow.has_inflow_child);
        let parts = std::mem::take(&mut flow.inline_run);
        let first = !flow.has_inflow_child;
        let floats = std::mem::take(&mut flow.run_floats);
        if let Some(node) = self.build_anonymous_block(&parts, flow.inherited, first, marker) {
            flow.children.push(node);
            if !floats.is_empty() {
                let floats = float_beside_line::FloatsInLines::new(node, floats);
                self.floats_in_lines.push(floats);
            }
            // A line without content is not the first line of the flow.
            flow.has_inflow_child |= marker.is_some() || inline_run_has_content(&parts, self.env);
        }
    }

    /// Whether the node is a float, or only the part of a broken inline box around floats
    /// (see `split_inline`).
    fn floats(&self, node: &sm::Node, inherited: &ComputedStyle) -> bool {
        let sm::Node::Element(element) = node else {
            return false;
        };
        let (style, display) = element_inline_display(element, inherited, self.env);
        if display == "contents" {
            let children = element.visual_children();
            return !children.is_empty() && children.iter().all(|child| self.floats(child, &style));
        }
        physical_float_side(&style).is_some()
    }

    async fn add_flow_child<'n>(&mut self, flow: &mut Flow<'n>, child: FlowChild<'n>) {
        match child {
            FlowChild::Inline(part) => {
                let mut escaping = Vec::new();
                escaping_out_of_flow(part.node, &part.inherited, self.env, &mut escaping);
                let mut after_content = inline_run_has_content(&flow.inline_run, self.env);
                after_content |= !escaping.is_empty()
                    && inline_node_has_content(part.node, &part.inherited, self.env);
                for child in &escaping {
                    let (nodes, _) = self.build_out_of_flow(child, after_content).await;
                    flow.children.extend(nodes);
                }
                flow.inline_run.push(part);
            }
            FlowChild::OutOfFlow(part) => {
                let after_content = inline_run_has_content(&flow.inline_run, self.env);
                let (nodes, keeps_place) = self.build_out_of_flow(&part, after_content).await;
                flow.children.extend(nodes);
                // The line keeps a placeholder where the box would have been.
                if keeps_place {
                    flow.leading_place |= !after_content;
                    flow.inline_run.push(part);
                }
            }
            FlowChild::Hidden(part) => {
                let nodes = self.build_node(part.node, &part.inherited, None).await;
                flow.children.extend(nodes);
            }
            FlowChild::Block { node, inherited }
                if self.floats(node, &inherited)
                    && inline_run_has_content(&flow.inline_run, self.env) =>
            {
                // CSS 2.1 §9.5: the content on both sides of a float shares its lines.
                let nodes = self.build_node(node, &inherited, None).await;
                flow.children.extend(&nodes);
                flow.run_floats.extend(nodes);
                flow.inline_run.push(FlowInlineNode { node, inherited });
            }
            FlowChild::Block { node, inherited } => {
                if std::mem::take(&mut flow.leading_place)
                    && !inline_run_has_content(&flow.inline_run, self.env)
                {
                    // Only places: no line box, so the block is still the first one.
                    let parts = std::mem::take(&mut flow.inline_run);
                    let first = !flow.has_inflow_child;
                    let places = self.build_anonymous_block(&parts, flow.inherited, first, None);
                    flow.children.extend(places);
                }
                self.flush_inline_run(flow);
                let nodes = self.build_node(node, &inherited, None).await;
                flow.has_inflow_child |= !nodes.is_empty();
                flow.children.extend(nodes);
            }
        }
    }

    pub(in crate::engine) async fn build_flow_children(
        &mut self,
        nodes: &[&sm::Node],
        inherited: &ComputedStyle,
        marker: Option<&PreparedListMarker>,
    ) -> Vec<NodeId> {
        let mut flow = Flow {
            inherited,
            marker,
            children: Vec::new(),
            inline_run: Vec::new(),
            has_inflow_child: false,
            leading_place: false,
            run_floats: Vec::new(),
        };
        let child_items = self.child_item_context != ItemContext::Flow;
        let mut index = 0usize;
        while index < nodes.len() {
            let child = nodes[index];
            if child_items {
                if let Some(run) = leading_text_run(&nodes[index..], inherited) {
                    flow.children.extend(self.build_item_run(run, inherited));
                    flow.has_inflow_child = true;
                    index += run.len();
                    continue;
                }
                let nodes = self.build_node(child, inherited, None).await;
                flow.has_inflow_child |= !nodes.is_empty();
                flow.children.extend(nodes);
                index += 1;
                continue;
            }
            if let Some((table, length)) = self.build_table_around(&nodes[index..], inherited).await
            {
                self.flush_inline_run(&mut flow);
                flow.children.extend(table);
                flow.has_inflow_child = true;
                index += length;
                continue;
            }
            let mut pieces = Vec::new();
            split_flow_node(child, inherited, self.env, &mut pieces);
            for piece in pieces {
                self.add_flow_child(&mut flow, piece).await;
            }
            index += 1;
        }
        self.flush_inline_run(&mut flow);
        flow.children
    }
}
