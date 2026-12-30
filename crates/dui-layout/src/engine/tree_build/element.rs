//! Builds the box of an element and its children.

use super::{
    builder::Builder,
    element_box::{ElementBox, display},
    interactive_area,
    item_context::ItemContext,
    table_role::{TableRole, table_role},
};
use crate::{
    engine::{
        element_style::replaced_element_tag,
        inline::{
            display::{contents_child_hoists_as_independent_box, display_contents_flattens_tag},
            flow_children::{fills_inline_line, inline_only},
        },
        leaf_context::IntrinsicSize,
        orthogonal,
        replaced::lengths::{neutralize_replaced_size, unproven_replaced_size_reason},
        table,
        text_style::specified_font_size_of,
    },
    style::ComputedStyle,
};
use dui_core::source_model as sm;
use taffy::NodeId;

/// How the children of an element are laid out.
enum Contents {
    /// All of them are inline content of the element's own leaf, or there are none.
    Leaf {
        inline: bool,
    },
    /// Each of them is one line of its own.
    FullLine,
    Boxes,
}

impl Builder<'_> {
    pub(in crate::engine) async fn build_element(
        &mut self,
        element: &sm::Element,
        inherited: &ComputedStyle,
        parent: Option<NodeId>,
    ) -> Vec<NodeId> {
        if let Some(nodes) = orthogonal::build(self, element, inherited, parent) {
            return nodes;
        }
        let parent_env = self.env;
        let style = self.enter_element(element, inherited);
        let interactive = interactive_area::of(&style, self.env);
        let context = self.child_item_context;
        let undisplayed = self.undisplayed;
        self.undisplayed |= display(element, &style) == "none";
        let mut nodes = self.build_styled_element(element, style, parent).await;
        self.undisplayed = undisplayed;
        if let (Some(size), [node]) = (interactive, nodes.as_slice()) {
            nodes = vec![self.wrap_interactive_area(*node, size, context, parent)];
        }
        self.env = parent_env;
        nodes
    }

    async fn build_styled_element(
        &mut self,
        element: &sm::Element,
        mut style: ComputedStyle,
        parent: Option<NodeId>,
    ) -> Vec<NodeId> {
        let font_size = specified_font_size_of(&style, self.env, self.env.root_font_size);
        let list_marker = self.list_marker(element, &mut style, font_size);
        let replaced_size_unknown = replaced_element_tag(&element.tag)
            .then(|| unproven_replaced_size_reason(element, &style, self.env, font_size))
            .flatten();
        if let Some(reason) = &replaced_size_unknown {
            neutralize_replaced_size(&mut style, reason);
        }
        let role = table_role(element, &style);
        if element.tag == "option" || role == Some(TableRole::Column) {
            return Vec::new();
        }
        let part = role.map(|role| {
            table::Part::of(element, &style, self.env, role, (self.measurer, self.known))
        });
        if let Some(children) = self.build_flattened(element, &style).await {
            return children;
        }
        let contents = self.contents(element, &style, role);
        let intrinsic = if replaced_size_unknown.is_some() {
            Some(IntrinsicSize::full(0.0, 0.0))
        } else {
            self.intrinsic_size(element, &mut style)
        };
        let boxed = ElementBox {
            element,
            style,
            font_size,
            role,
            part,
            list_marker,
            intrinsic,
            parent,
        };
        vec![match contents {
            Contents::Leaf { inline } => self.build_inline_leaf(boxed, inline),
            Contents::FullLine => self.build_container(boxed, true).await,
            Contents::Boxes => self.build_container(boxed, false).await,
        }]
    }

    /// Builds only the children of an element with `display: contents`, where they can stand
    /// on their own.
    async fn build_flattened(
        &mut self,
        element: &sm::Element,
        style: &ComputedStyle,
    ) -> Option<Vec<NodeId>> {
        if display(element, style) != "contents" || !display_contents_flattens_tag(&element.tag) {
            return None;
        }
        let parent_item_context = self.child_item_context != ItemContext::Flow;
        let independent_children = element
            .visual_children()
            .iter()
            .all(|child| contents_child_hoists_as_independent_box(child, style, self.env));
        if !parent_item_context && !independent_children {
            return None;
        }
        Some(
            self.build_nodes(element.visual_children(), style, None)
                .await,
        )
    }

    fn contents(
        &self,
        element: &sm::Element,
        style: &ComputedStyle,
        role: Option<TableRole>,
    ) -> Contents {
        let display = display(element, style);
        let children = element.visual_children();
        let full_line = display == "block" && fills_inline_line(children, style, self.env);
        let inline_group = !full_line
            && matches!(
                display,
                "block" | "flow-root" | "inline-block" | "inline" | "table-cell" | "table-caption"
            )
            && !children.is_empty()
            && inline_only(children, style, self.env);
        let all_text = !children.is_empty()
            && children
                .iter()
                .all(|child| matches!(child, sm::Node::Text(_)));
        if (all_text || children.is_empty() || inline_group) && !table::holds_parts(role) {
            Contents::Leaf {
                inline: inline_group || all_text,
            }
        } else if full_line {
            Contents::FullLine
        } else {
            Contents::Boxes
        }
    }
}
