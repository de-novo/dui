//! Renders React context providers with the value they provide.

use super::Context;
use crate::{
    provider,
    symbols::symbol,
    syntax::{children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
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

    /// `<Name.Provider value={..}>`, or `<Name>` where the name is a context itself.
    pub(super) fn context_provider(
        &mut self,
        n: Ast<'_>,
        open: Ast<'_>,
        name: &str,
        id: String,
    ) -> m::Node {
        let context_name = name.strip_suffix(".Provider");
        let forwards_slot = context_name.is_some();
        let context_name = context_name.unwrap_or(name);
        let provides = self
            .is_react_context(context_name)
            .then(|| provider::identity(self.files, self.file, context_name))
            .flatten()
            .map(|context| m::ProvidedValue {
                context,
                value: self.provided_value(open),
            });
        let mut children = self.child_nodes(n, &id);
        if forwards_slot
            && children.is_empty()
            && let Some(slot) = self
                .slots
                .iter()
                .find(|slot| slot.kind == m::SlotKind::Prop && slot.name == "children")
        {
            children.push(m::Node::Outlet(m::Outlet {
                id: format!("{id}.children"),
                slot: slot.id.clone(),
                location: self.file.loc(n),
            }));
        }
        m::Node::Fragment(m::Fragment {
            provides,
            children,
            id,
            location: self.file.loc(n),
        })
    }

    /// The last `value` attribute; a spread after it hides which value is provided.
    fn provided_value(&self, open: Ast<'_>) -> m::Expr {
        let mut value = m::Expr::Opaque {
            text: "provider value".into(),
            reads: vec![],
        };
        for attribute in children(open) {
            if attribute.kind() == "jsx_expression" {
                value = m::Expr::Opaque {
                    text: self.file.text(attribute).into(),
                    reads: vec![],
                };
            } else if attribute.kind() == "jsx_attribute"
                && first(attribute).is_some_and(|k| self.file.text(k) == "value")
                && let Some(node) = children(attribute).get(1).copied()
            {
                value = self.expr(if node.kind() == "jsx_expression" {
                    first(node).unwrap_or(node)
                } else {
                    node
                });
            }
        }
        value
    }
}
