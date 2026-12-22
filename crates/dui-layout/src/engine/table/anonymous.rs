//! The boxes that CSS 2.2 §17.2.1 adds around table parts that miss a parent or a child.

use super::*;
use crate::{
    engine::{
        element_style::{compute_element_style, default_display},
        inline::{display::display_contents_flattens_tag, line_box::fallback_inline_strut},
        model_text::whitespace_only_text,
        output::EdgeSizes,
        style_values::{keyword, physical_float_side},
        tree_build::{
            builder::Builder,
            record::{Record, StyleOverrideFacts},
            table_role::{TableRole, table_role},
        },
        truncation,
    },
    measure::TextStyle,
    style::{ComputedStyle, LayoutEnvironment},
};
use dui_core::source_model as sm;
use std::collections::BTreeMap;
use taffy::{
    Direction, NodeId,
    prelude::{Display, Style},
};

/// A child where a table part can be, with `display: contents` boxes taken out.
struct Item<'n> {
    node: &'n sm::Node,
    /// The element it inherits from, as an index in [`Items::scopes`].
    scope: usize,
    role: Option<TableRole>,
    /// White space, or a box outside the flow. It does not start an anonymous box.
    loose: bool,
}

struct Items<'n> {
    scopes: Vec<ComputedStyle>,
    items: Vec<Item<'n>>,
}

/// Whether the box can only be inside a table. Such a box becomes a block when it floats, is
/// out of the flow or is an item of a flex or grid container.
pub(in crate::engine) fn internal(role: Option<TableRole>) -> bool {
    match role {
        Some(
            TableRole::HeaderGroup
            | TableRole::RowGroup
            | TableRole::FooterGroup
            | TableRole::Row
            | TableRole::Cell
            | TableRole::Caption
            | TableRole::Column,
        ) => true,
        Some(TableRole::Table) | None => false,
    }
}

/// Whether the box holds table parts only.
pub(in crate::engine) fn holds_parts(role: Option<TableRole>) -> bool {
    match role {
        Some(
            TableRole::Table
            | TableRole::HeaderGroup
            | TableRole::RowGroup
            | TableRole::FooterGroup
            | TableRole::Row,
        ) => true,
        Some(TableRole::Cell | TableRole::Caption | TableRole::Column) | None => false,
    }
}

fn belongs(parent: TableRole, child: Option<TableRole>) -> bool {
    match parent {
        TableRole::Row => child == Some(TableRole::Cell),
        TableRole::HeaderGroup | TableRole::RowGroup | TableRole::FooterGroup => {
            child == Some(TableRole::Row)
        }
        TableRole::Table | TableRole::Cell | TableRole::Caption | TableRole::Column => {
            internal(child) && child != Some(TableRole::Cell)
        }
    }
}

impl<'n> Items<'n> {
    fn of(nodes: &[&'n sm::Node], inherited: &ComputedStyle, env: LayoutEnvironment) -> Self {
        let mut out = Self {
            scopes: vec![inherited.clone()],
            items: Vec::new(),
        };
        for node in nodes {
            out.push(node, 0, env);
        }
        out
    }

    fn push(&mut self, node: &'n sm::Node, scope: usize, env: LayoutEnvironment) {
        let mut item = Item {
            node,
            scope,
            role: None,
            loose: whitespace_only_text(node),
        };
        if let sm::Node::Fragment(fragment) = node {
            for child in &fragment.children {
                self.push(child, scope, env);
            }
            return;
        }
        if let sm::Node::Element(element) = node {
            let style = compute_element_style(element, &self.scopes[scope], env);
            let display =
                keyword(&style.values, P::Display).unwrap_or_else(|| default_display(&element.tag));
            if display == "contents" && display_contents_flattens_tag(&element.tag) {
                self.scopes.push(style);
                let scope = self.scopes.len() - 1;
                for child in element.visual_children() {
                    self.push(child, scope, env);
                }
                return;
            }
            let outside = matches!(
                keyword(&style.values, P::Position),
                Some("absolute" | "fixed")
            );
            item.loose = outside || display == "none";
            if !item.loose && physical_float_side(&style).is_none() {
                item.role = table_role(element, &style);
            }
        }
        self.items.push(item);
    }
}

/// How many items from the start `wanted` holds for. Loose items at the end are left out.
fn run(items: &[Item<'_>], wanted: impl Fn(&Item<'_>) -> bool) -> usize {
    let mut length = 0;
    for (index, item) in items.iter().enumerate() {
        if item.loose {
            continue;
        }
        if !wanted(item) {
            break;
        }
        length = index + 1;
    }
    length
}

impl Builder<'_> {
    /// Builds the children of a table, row group or row.
    pub(in crate::engine) fn build_table_children(
        &mut self,
        nodes: &[&sm::Node],
        inherited: &ComputedStyle,
        parent: TableRole,
    ) -> Vec<NodeId> {
        let items = Items::of(nodes, inherited, self.env);
        self.table_items(&items.items, &items.scopes, parent)
    }

    /// Builds the table around the table parts at the start of `nodes`. Returns its boxes
    /// and how many nodes it holds.
    pub(in crate::engine) fn build_table_around(
        &mut self,
        nodes: &[&sm::Node],
        inherited: &ComputedStyle,
    ) -> Option<(Vec<NodeId>, usize)> {
        let starts = nodes
            .first()
            .is_some_and(|node| matches!(node, sm::Node::Element(_)));
        if !starts {
            return None;
        }
        let part = |node: &&sm::Node| {
            let items = Items::of(&[node], inherited, self.env).items;
            let loose = items.iter().all(|item| item.loose);
            let parts = items.iter().all(|item| item.loose || internal(item.role));
            (loose, parts)
        };
        if part(&nodes[0]) != (false, true) {
            return None;
        }
        let mut length = 1;
        for (index, node) in nodes.iter().enumerate().skip(1) {
            match part(node) {
                (true, _) => {}
                (false, true) => length = index + 1,
                (false, false) => break,
            }
        }
        let children = self.build_table_children(&nodes[..length], inherited, TableRole::Table);
        if children.is_empty() {
            return Some((children, length));
        }
        let table = self.anonymous_box(TableRole::Table, &children, inherited);
        self.table_parts
            .insert(u64::from(table), Part::anonymous_table(inherited, self.env));
        self.tables.push(table);
        Some((vec![table], length))
    }

    fn table_items(
        &mut self,
        items: &[Item<'_>],
        scopes: &[ComputedStyle],
        parent: TableRole,
    ) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut index = 0;
        while let Some(item) = items.get(index) {
            if item.loose || belongs(parent, item.role) {
                if !whitespace_only_text(item.node) {
                    out.extend(self.build_node(item.node, &scopes[item.scope], None));
                }
                index += 1;
                continue;
            }
            let length = run(&items[index..], |item| !belongs(parent, item.role));
            let inside = &items[index..index + length];
            index += length;
            let inherited = &scopes[item.scope];
            let (role, children) = if parent == TableRole::Row {
                let mut children = Vec::new();
                for part in inside.chunk_by(|a, b| a.scope == b.scope) {
                    let nodes: Vec<_> = part.iter().map(|item| item.node).collect();
                    children.extend(self.build_flow_children(&nodes, &scopes[part[0].scope], None));
                }
                (TableRole::Cell, children)
            } else {
                (
                    TableRole::Row,
                    self.table_items(inside, scopes, TableRole::Row),
                )
            };
            if !children.is_empty() {
                let node = self.anonymous_box(role, &children, inherited);
                self.table_parts.insert(u64::from(node), Part::anonymous());
                out.push(node);
            }
        }
        out
    }

    fn anonymous_box(
        &mut self,
        role: TableRole,
        children: &[NodeId],
        inherited: &ComputedStyle,
    ) -> NodeId {
        let name = match role {
            TableRole::Table => "anonymous-table",
            TableRole::Cell => "anonymous-table-cell",
            TableRole::Row
            | TableRole::HeaderGroup
            | TableRole::RowGroup
            | TableRole::FooterGroup
            | TableRole::Caption
            | TableRole::Column => "anonymous-table-row",
        };
        let rtl = keyword(&inherited.values, P::WritingDirection) == Some("rtl");
        let style = Style {
            display: Display::Block,
            item_is_table: role == TableRole::Table,
            direction: if rtl { Direction::Rtl } else { Direction::Ltr },
            ..Default::default()
        };
        let node = self
            .tree
            .new_with_children(style, children)
            .expect("allocate anonymous table box");
        for record in &mut self.records {
            if record.parent.is_none() && children.contains(&record.taffy) {
                record.parent = Some(node);
            }
        }
        self.table_roles.insert(u64::from(node), role);
        self.records.push(Record {
            image_view_box: None,
            model_id: format!("{name}/{}", u64::from(node)),
            kind: name.to_owned(),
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
            font_size: 16.0,
            font: self.env.font,
            container_strut: fallback_inline_strut(self.env.font.lh.unwrap_or(19.2)),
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
            display: None,
            break_inside: None,
            fragmentation: super::super::multicol::FragmentStyle::default(),
            wrap_shape: None,
            column_span: None,
            column_count: None,
            column_width: None,
            column_fill: None,
            column_gap: None,
            width_auto: None,
            height_auto: None,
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
            clamp: Default::default(),
            inline_truncation: false,
            inline_truncation_overflow_x: None,
            inline_truncation_overflow_y: None,
            inline_rtl: false,
            inline_container_style: TextStyle::default(),
            inline_truncations: BTreeMap::new(),
            truncation_position: truncation::Position::End,
        });
        node
    }
}
