//! Builds the root box, around several roots if the component has them.

use super::{
    builder::Builder,
    record::{Record, StyleOverrideFacts},
};
use crate::{
    engine::{
        inline::line_box::fallback_inline_strut,
        line_clamp,
        model_text::{flatten_fragment_nodes, whitespace_only_text},
        multicol,
        output::{EdgeSizes, LayoutError},
        style_values::keyword,
        truncation,
    },
    measure::TextStyle,
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    NodeId,
    prelude::{Display, Style},
};

impl<'a> Builder<'a> {
    fn wrap_root_children(
        &mut self,
        id: String,
        children: Vec<NodeId>,
    ) -> Result<NodeId, LayoutError> {
        let mut ordered_children = children.clone();
        ordered_children.sort_by_key(|child| {
            self.records
                .iter()
                .find(|record| record.taffy == *child)
                .map(|record| record.order)
                .unwrap_or(0)
        });
        let node = self
            .tree
            .new_with_children(
                Style {
                    display: Display::Block,
                    ..Default::default()
                },
                &ordered_children,
            )
            .map_err(|error| LayoutError(error.to_string()))?;
        for child in &children {
            if let Some(record) = self
                .records
                .iter_mut()
                .find(|record| record.taffy == *child && record.parent.is_none())
            {
                record.parent = Some(node);
            }
        }
        self.records.push(Record {
            image_view_box: None,
            model_id: id,
            kind: "fragment".to_owned(),
            tag: None,
            taffy: node,
            parent: None,
            unresolved: Vec::new(),
            inline_items: Vec::new(),
            inline_tokens: Vec::new(),
            list_marker: None,
            inline_align: None,
            inline_align_last: None,
            inline_justify: Default::default(),
            inline_vertical_align: None,
            inline_no_wrap: false,
            paint_transform: None,
            order: 0,
            unresolved_values: BTreeMap::new(),
            font_size: self.env.root_font_size,
            font: self.env.font,
            container_strut: fallback_inline_strut(
                self.env.font.lh.unwrap_or(self.env.root_font_size * 1.2),
            ),
            effective_zoom: self.env.zoom,
            positioned: false,
            position: None,
            float: None,
            transformed: false,
            contains: crate::containing_block::PositionedContainer::default(),
            scroll: None,
            anchor: None,
            top_layer: false,
            placement_hidden: false,
            placement_anchor: None,
            display: Some("block".to_owned()),
            break_inside: None,
            fragmentation: multicol::FragmentStyle::default(),
            wrap_shape: None,
            column_span: None,
            column_count: None,
            column_width: None,
            column_fill: None,
            column_gap: None,
            width_auto: Some(true),
            height_auto: Some(true),
            percentage_height_basis: false,
            border_box: false,
            scrollbar: EdgeSizes::default(),
            scrollbar_content_shift: (0.0, 0.0),
            scrollbar_inline_unknowns: Vec::new(),
            scrollbar_block_unknowns: Vec::new(),
            overflow_x: None,
            overflow_y: None,
            container_type: None,
            container_type_unknown: false,
            overrides: StyleOverrideFacts::default(),
            max_lines: None,
            block_ellipsis: false,
            clamp: line_clamp::Clamp::default(),
            inline_truncation: false,
            inline_truncation_overflow_x: None,
            inline_truncation_overflow_y: None,
            inline_rtl: false,
            inline_container_style: TextStyle::default(),
            inline_truncations: BTreeMap::new(),
            truncation_position: truncation::Position::End,
        });
        Ok(node)
    }

    pub(in crate::engine) fn build_root(
        &mut self,
        root_node: &sm::Node,
        inherited: &ComputedStyle,
    ) -> Result<Option<NodeId>, LayoutError> {
        if let sm::Node::Fragment(fragment) = root_node {
            let mut flat = Vec::new();
            flatten_fragment_nodes(root_node, &mut flat);
            let preserve_whitespace = matches!(
                keyword(&inherited.values, sm::StyleProperty::WhiteSpace),
                Some("pre" | "pre-wrap" | "break-spaces")
            );
            let substantive: Vec<&sm::Node> = flat
                .iter()
                .copied()
                .filter(|node| preserve_whitespace || !whitespace_only_text(node))
                .collect();
            if substantive.is_empty() {
                return Ok(None);
            }
            if substantive.len() == 1 {
                let roots = self.build_node(substantive[0], inherited, None);
                return match roots.as_slice() {
                    [] => Ok(None),
                    [only] => Ok(Some(*only)),
                    _ => self
                        .wrap_root_children(fragment.id.clone(), roots)
                        .map(Some),
                };
            }
            let children = self.build_flow_children(&flat, inherited, None);
            return match children.as_slice() {
                [] => Ok(None),
                [only]
                    if self
                        .records
                        .iter()
                        .find(|record| record.taffy == *only)
                        .is_some_and(|record| record.kind != "anonymous-block") =>
                {
                    Ok(Some(*only))
                }
                _ => self
                    .wrap_root_children(fragment.id.clone(), children)
                    .map(Some),
            };
        }
        let roots = self.build_node(root_node, inherited, None);
        match roots.as_slice() {
            [] => Ok(None),
            [only] => Ok(Some(*only)),
            _ => self
                .wrap_root_children(root_node.id().to_owned(), roots)
                .map(Some),
        }
    }
}
