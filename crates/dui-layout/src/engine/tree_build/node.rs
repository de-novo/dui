//! Builds the boxes of a model node.

use super::{builder::Builder, leaf::LeafSpec};
use crate::{
    engine::{
        element_style::inherited_only, html_boxes, model_text::literal_expr, style_values::keyword,
        text_style::text_style,
    },
    style::ComputedStyle,
    turns::turn,
};
use dui_core::source_model as sm;
use std::{collections::BTreeMap, pin::Pin};
use taffy::{NodeId, prelude::Size};

/// The element that lays a layer out: a box around its children.
fn layer_element(layer: &sm::Layer) -> sm::Element {
    sm::Element {
        prop_sources: Vec::new(),
        id: layer.id.clone(),
        tag: "div".to_owned(),
        role: None,
        role_provenance: None,
        module: None,
        package: None,
        props: BTreeMap::new(),
        class_evidence: None,
        style: layer.style.clone(),
        unresolved_style: Vec::new(),
        unmodeled_style: Vec::new(),
        generated_text: None,
        generated_boxes: None,
        marker: None,
        omitted_component_ancestors: Vec::new(),
        drawing: None,
        control: None,
        symbol: None,
        particles: None,
        embedded_document: None,
        children: layer.children.clone(),
        shadow_root: None,
        location: layer.location.clone(),
    }
}

impl<'a> Builder<'a> {
    fn build_text(
        &mut self,
        node: &sm::Node,
        text: &sm::Text,
        inherited: &ComputedStyle,
        parent: Option<NodeId>,
    ) -> Vec<NodeId> {
        let mut style = inherited_only(inherited);
        // A `display: contents` parent has no box, but its text keeps one.
        if keyword(&style.values, sm::StyleProperty::Display) == Some("contents") {
            style.values.remove(&sm::StyleProperty::Display);
        }
        let content = text
            .parts
            .iter()
            .filter_map(literal_expr)
            .collect::<String>();
        if content.trim().is_empty()
            && !matches!(
                keyword(&style.values, sm::StyleProperty::WhiteSpace),
                Some("pre") | Some("pre-wrap") | Some("break-spaces")
            )
        {
            return Vec::new();
        }
        let (items, inline_tokens) = self.inline_content(std::slice::from_ref(node), &style);
        let align = keyword(&style.values, sm::StyleProperty::TextAlign).map(str::to_owned);
        vec![self.leaf(LeafSpec {
            id: text.id.clone(),
            kind: "text".to_owned(),
            tag: None,
            style: &style,
            text: content,
            text_style: text_style(&style, self.env),
            intrinsic: None,
            inline_items: items,
            inline_tokens,
            list_marker: None,
            inline_align: align,
            parent,
            measure_insets: Size {
                width: 0.0,
                height: 0.0,
            },
        })]
    }

    fn build_placeholder(
        &mut self,
        placeholder: &sm::Placeholder,
        inherited: &ComputedStyle,
        parent: Option<NodeId>,
    ) -> Vec<NodeId> {
        let style = inherited_only(inherited);
        let mut measure_style = text_style(&style, self.env);
        measure_style.font.family = "ui-monospace, monospace".to_owned();
        measure_style.font.size = 11.0;
        measure_style.font.weight = 400.0;
        measure_style.font.italic = false;
        measure_style.font.letter_spacing = 0.0;
        measure_style.font.word_spacing = 0.0;
        // The canonical placeholder strip is height-fixed: renderers paint its
        // subject text in an absolutely positioned overlay, so the strip is one
        // 16px line box (12 + 4 insets) no matter how long the reason is, and the
        // text never wraps.
        measure_style.line_height = Some(12.0);
        measure_style.white_space = "nowrap".to_owned();
        vec![self.leaf(LeafSpec {
            id: placeholder.id.clone(),
            kind: "placeholder".to_owned(),
            tag: Some("div".to_owned()),
            style: &style,
            text: placeholder.reason.clone(),
            text_style: measure_style,
            intrinsic: None,
            inline_items: Vec::new(),
            inline_tokens: Vec::new(),
            list_marker: None,
            inline_align: None,
            parent,
            measure_insets: Size {
                width: 10.0,
                // Include the overlay line in the fixed strip height.
                height: 16.0,
            },
        })]
    }

    /// Builds the boxes of nodes one after the other.
    pub(super) async fn build_nodes(
        &mut self,
        nodes: &[sm::Node],
        inherited: &ComputedStyle,
        parent: Option<NodeId>,
    ) -> Vec<NodeId> {
        let mut boxes = Vec::new();
        for node in nodes {
            boxes.extend(self.build_node(node, inherited, parent).await);
        }
        boxes
    }

    /// Builds the boxes of a node and of what is in it, with a rest before each.
    pub(in crate::engine) fn build_node<'n>(
        &'n mut self,
        node: &'n sm::Node,
        inherited: &'n ComputedStyle,
        parent: Option<NodeId>,
    ) -> Pin<Box<dyn Future<Output = Vec<NodeId>> + 'n>> {
        Box::pin(async move {
            turn().await;
            self.build_node_now(node, inherited, parent).await
        })
    }

    async fn build_node_now(
        &mut self,
        node: &sm::Node,
        inherited: &ComputedStyle,
        parent: Option<NodeId>,
    ) -> Vec<NodeId> {
        match node {
            sm::Node::Text(text) => self.build_text(node, text, inherited, parent),
            sm::Node::Placeholder(placeholder) => {
                self.build_placeholder(placeholder, inherited, parent)
            }
            sm::Node::Fragment(fragment) => {
                self.build_nodes(&fragment.children, inherited, parent)
                    .await
            }
            sm::Node::Element(element) => {
                match html_boxes::rearranged(element, inherited, self.env) {
                    Some(element) => self.build_element(&element, inherited, parent).await,
                    None => self.build_element(element, inherited, parent).await,
                }
            }
            sm::Node::Layer(layer) => {
                self.build_element(&layer_element(layer), inherited, parent)
                    .await
            }
            sm::Node::Instance(_)
            | sm::Node::Branch(_)
            | sm::Node::List(_)
            | sm::Node::Outlet(_)
            | sm::Node::RenderFunction(_)
            | sm::Node::Invoke(_)
            | sm::Node::CreateElement(_) => Vec::new(),
        }
    }
}
