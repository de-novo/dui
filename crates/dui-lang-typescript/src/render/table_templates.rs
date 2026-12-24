//! Renders the header and cell templates of a TanStack table where they are invoked.

use super::{Context, syntax_values::attr};
use crate::syntax::{children, field};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

/// The table a `<table.FlexRender>` tag belongs to.
pub(super) fn flex_render_table(name: &str) -> Option<&str> {
    name.strip_suffix(".FlexRender").filter(|table| {
        !table.is_empty()
            && table
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
    })
}

impl Context<'_> {
    /// `flexRender(item.column.columnDef.cell, item.getContext())`.
    pub(super) fn flex_render(&self, node: Ast<'_>, id: &str) -> Option<m::Node> {
        let file = self.file;
        let function = field(node, "function")?;
        let (module, export) = file.bindings.get(file.text(function))?;
        if module != "@tanstack/react-table" || export != "flexRender" {
            return None;
        }
        let arguments = children(field(node, "arguments")?);
        let [template, context] = arguments.as_slice() else {
            return None;
        };
        let kind = file.name(*template, "property")?;
        let target = match kind {
            "header" => "headerNode",
            "cell" => "cellNode",
            _ => return None,
        };
        let definition = field(*template, "object")?;
        let column = field(definition, "object")?;
        let item = field(column, "object")?;
        let getter = field(*context, "function")?;
        if item.kind() != "identifier"
            || file.name(definition, "property") != Some("columnDef")
            || file.name(column, "property") != Some("column")
            || file.name(getter, "property") != Some("getContext")
            || file.name(getter, "object") != Some(file.text(item))
            || !children(field(*context, "arguments")?).is_empty()
        {
            return None;
        }
        let value = self.named_read(file.text(item))?;
        let mut properties = BTreeMap::from([(kind.into(), value.clone())]);
        if kind == "cell" {
            properties.insert(
                "row".into(),
                Self::append_static_key(value.clone(), "row".into()),
            );
        }
        properties.insert(
            "column".into(),
            Self::append_static_key(value.clone(), "column".into()),
        );
        Some(m::Node::Invoke(m::Invoke {
            id: id.into(),
            callee: Self::append_static_key(value, target.into()),
            arguments: vec![m::Expr::Object { properties }],
            location: file.loc(node),
        }))
    }

    /// `<table.FlexRender cell={cell} />` or the same with `header`.
    pub(super) fn flex_render_element(
        &self,
        n: Ast<'_>,
        open: Ast<'_>,
        table: m::Expr,
        id: String,
    ) -> m::Node {
        let input = attr(self.file, open, "cell")
            .map(|node| ("cell", "cellNode", node))
            .or_else(|| attr(self.file, open, "header").map(|node| ("header", "headerNode", node)));
        let Some((kind, template_key, value)) = input else {
            return self.placeholder(n, id, "Missing table render input");
        };
        let value = self.expr(value);
        let callee = Self::append_static_key(value.clone(), template_key.into());
        let mut properties = BTreeMap::from([(kind.into(), value.clone())]);
        if kind == "cell" {
            properties.insert("row".into(), Self::append_static_key(value, "row".into()));
        }
        properties.insert("table".into(), table);
        m::Node::Invoke(m::Invoke {
            id,
            callee,
            arguments: vec![m::Expr::Object { properties }],
            location: self.file.loc(n),
        })
    }
}
