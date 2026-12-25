//! Builds the root box, around several roots if the component has them.

use super::{builder::Builder, record::Record};
use crate::{
    engine::{
        model_text::{flatten_fragment_nodes, whitespace_only_text},
        output::LayoutError,
        style_values::keyword,
    },
    style::ComputedStyle,
};
use dui_core::source_model as sm;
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
            model_id: id,
            kind: "fragment".to_owned(),
            display: Some("block".to_owned()),
            width_auto: Some(true),
            height_auto: Some(true),
            ..Record::unstyled(node, self.env, self.env.root_font_size)
        });
        Ok(node)
    }

    pub(in crate::engine) async fn build_root(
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
                let roots = self.build_node(substantive[0], inherited, None).await;
                return match roots.as_slice() {
                    [] => Ok(None),
                    [only] => Ok(Some(*only)),
                    _ => self
                        .wrap_root_children(fragment.id.clone(), roots)
                        .map(Some),
                };
            }
            let children = self.build_flow_children(&flat, inherited, None).await;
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
        let roots = self.build_node(root_node, inherited, None).await;
        match roots.as_slice() {
            [] => Ok(None),
            [only] => Ok(Some(*only)),
            _ => self
                .wrap_root_children(root_node.id().to_owned(), roots)
                .map(Some),
        }
    }
}
