//! Renders `createElement` calls.

use super::{Context, syntax_values::object_entries};
use crate::syntax::{File, children, field, unwrap_expr};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

impl Context<'_> {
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
