//! Renders `createElement` and `flexRender` calls.

use super::{Context, syntax_values::object_entries};
use crate::{
    symbols::symbol,
    syntax::{File, children, field, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

impl Context<'_> {
    pub(super) fn is_react_context(&self, name: &str) -> bool {
        if !name.starts_with(char::is_uppercase) || self.named_read(name).is_some() {
            return false;
        }
        let Some((file, name)) = symbol(self.files, self.file, name) else {
            return false;
        };
        let Some(declarator) = Self::unique_declarator(file, name) else {
            return false;
        };
        let Some(scope) = declarator
            .parent()
            .and_then(|declaration| declaration.parent())
        else {
            return false;
        };
        if !matches!(scope.kind(), "program" | "export_statement") {
            return false;
        }
        let Some(value) = field(declarator, "value").map(unwrap_expr) else {
            return false;
        };
        if value.kind() != "call_expression" {
            return false;
        }
        let Some(function) = field(value, "function") else {
            return false;
        };
        if function.kind() == "member_expression" {
            if file.name(function, "property") != Some("createContext") {
                return false;
            }
            return field(function, "object").is_some_and(|object| {
                file.bindings
                    .get(file.text(object))
                    .is_some_and(|(module, export)| {
                        module == "react" && matches!(export.as_str(), "*" | "default")
                    })
            });
        }
        function.kind() == "identifier"
            && file
                .bindings
                .get(file.text(function))
                .is_some_and(|(module, export)| module == "react" && export == "createContext")
    }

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
    pub(super) fn is_react_create_element(&self, n: Ast<'_>) -> bool {
        let Some(function) = field(n, "function") else {
            return false;
        };
        if function.kind() == "identifier" {
            return self
                .file
                .bindings
                .get(self.file.text(function))
                .is_some_and(|(module, export)| module == "react" && export == "createElement");
        }
        function.kind() == "member_expression"
            && self.file.name(function, "property") == Some("createElement")
            && field(function, "object").is_some_and(|object| {
                object.kind() == "identifier"
                    && self.file.bindings.get(self.file.text(object)).is_some_and(
                        |(module, export)| {
                            module == "react" && matches!(export.as_str(), "default" | "*")
                        },
                    )
            })
    }
    pub(super) fn unique_declarator<'a>(file: &'a File, name: &str) -> Option<Ast<'a>> {
        let mut pending = vec![file.tree.root_node()];
        let mut found = None;
        while let Some(node) = pending.pop() {
            if node.kind() == "variable_declarator"
                && field(node, "name").is_some_and(|n| file.text(n) == name)
            {
                if found.is_some() {
                    return None;
                }
                found = Some(node);
            }
            pending.extend(children(node));
        }
        found
    }
    fn expression_child(&mut self, node: Ast<'_>, id: String, depth: usize) -> m::Node {
        let n = unwrap_expr(node);
        if depth < 8 && n.kind() == "identifier" {
            let name = self.file.text(n);
            if let Some(initial) = Self::unique_declarator(self.file, name)
                .and_then(|declarator| field(declarator, "value"))
                .filter(|value| value.id() != n.id())
            {
                return self.expression_child(initial, id, depth + 1);
            }
        }
        self.node(n, id)
    }
    pub(super) fn create_element(&mut self, n: Ast<'_>, id: String) -> m::Node {
        let arguments = field(n, "arguments").map(children).unwrap_or_default();
        let Some(tag) = arguments.first() else {
            return self.placeholder(n, id, "Incomplete createElement");
        };
        let mut props = BTreeMap::new();
        if let Some(object) = arguments.get(1).map(|v| unwrap_expr(*v)) {
            if object.kind() == "object" {
                for (key, value) in object_entries(self.file, object) {
                    props.insert(key, self.expr(value));
                }
            } else if !matches!(object.kind(), "null") {
                return self.placeholder(n, id, "Unsupported createElement props");
            }
        }
        let children = arguments
            .iter()
            .skip(2)
            .enumerate()
            .map(|(index, child)| self.expression_child(*child, format!("{id}.{index}"), 0))
            .collect();
        m::Node::CreateElement(m::CreateElement {
            id,
            render_delegate: false,
            tag: self.expr(*tag),
            props,
            children,
            location: self.file.loc(n),
        })
    }
}
