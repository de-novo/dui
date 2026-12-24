//! Turns a JSX child of any kind into a node.

use super::Context;
use crate::{
    class_view::conditional_local,
    jsx_locals::{proven_conditional_jsx_at_use, proven_jsx_at_use},
    symbols::literal,
    syntax::{children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

/// A branch on `on` with one arm for a truthy value and one for everything else.
pub(super) fn truthy_branch(
    id: String,
    location: m::Location,
    on: m::Expr,
    truthy: Vec<m::Node>,
    otherwise: Vec<m::Node>,
) -> m::Node {
    m::Node::Branch(m::Branch {
        id,
        on,
        arms: vec![
            m::Arm {
                when: m::Match::Truthy(true),
                children: truthy,
            },
            m::Arm {
                when: m::Match::Otherwise,
                children: otherwise,
            },
        ],
        location,
    })
}

impl Context<'_> {
    pub(super) fn placeholder(&self, n: Ast<'_>, id: String, reason: &str) -> m::Node {
        m::Node::Placeholder(m::Placeholder {
            id,
            reason: reason.into(),
            subject: None,
            location: self.file.loc(n),
        })
    }

    fn text(&self, n: Ast<'_>, id: String, parts: Vec<m::Expr>) -> m::Node {
        m::Node::Text(m::Text {
            id,
            parts,
            location: self.file.loc(n),
        })
    }

    pub fn node(&mut self, node: Ast<'_>, id: String) -> m::Node {
        let n = unwrap_expr(node);
        if n.has_error() {
            return self.placeholder(n, id, "Incomplete TSX syntax");
        }
        if id.bytes().filter(|b| *b == b'.').count() > 128 {
            return self.placeholder(n, id, "Nesting limit reached");
        }
        if self.table_template
            && let Some(parts) = self.local_template_parts(n)
        {
            return self.text(n, id, parts);
        }
        if n.kind() == "identifier"
            && let Some(rendered) = self.local_node(n, node.kind() == "jsx_expression", &id)
        {
            return rendered;
        }
        if let Some(outlet) = self.slot_outlet(n, &id) {
            return outlet;
        }
        if n.kind() == "call_expression"
            && let Some(rendered) = self.element_call(n, &id)
        {
            return rendered;
        }
        if let Some(expr) = self
            .catalog_preview
            .and_then(|p| p.expr(self.file, n, self.slots))
        {
            return self.text(n, id, vec![expr]);
        }
        match n.kind() {
            "arrow_function" | "function_expression" => self.render_function(n, id),
            "jsx_element" | "jsx_self_closing_element" => self.element(n, id),
            "ternary_expression" => self.branch(n, id),
            "binary_expression" if self.file.name(n, "operator") == Some("&&") => {
                self.branch(n, id)
            }
            "call_expression" => self.value_call(n, id),
            "jsx_text" => self.text(
                n,
                id,
                vec![m::Expr::Literal {
                    value: self.file.text(n).into(),
                }],
            ),
            _ => self.text(n, id, vec![self.expr(n)]),
        }
    }

    /// The JSX a local name stands for where it is used. `as_child` is set for a name that is a
    /// JSX child by itself.
    fn local_node(&mut self, n: Ast<'_>, as_child: bool, id: &str) -> Option<m::Node> {
        if as_child && let Some((condition, content)) = conditional_local(self.file, n) {
            let on = self.expr(condition);
            let content = self.node(content, format!("{id}.0.0"));
            return Some(truthy_branch(
                id.into(),
                self.file.loc(n),
                on,
                vec![content],
                vec![],
            ));
        }
        if let Some((condition, consequent, alternate)) =
            proven_conditional_jsx_at_use(self.file, n)
        {
            let on = self.expr(condition);
            let truthy = consequent.map(|node| self.node(node, format!("{id}.0.0")));
            let otherwise = alternate.map(|node| self.node(node, format!("{id}.1.0")));
            return Some(truthy_branch(
                id.into(),
                self.file.loc(n),
                on,
                truthy.into_iter().collect(),
                otherwise.into_iter().collect(),
            ));
        }
        if let Some(value) = proven_jsx_at_use(self.file, n)
            && !self.jsx_const_uses.contains(&value.id())
        {
            self.jsx_const_uses.push(value.id());
            let lowered = self.node(value, id.into());
            self.jsx_const_uses.pop();
            return Some(lowered);
        }
        let initial = Self::unique_declarator(self.file, self.file.text(n))
            .and_then(|declarator| field(declarator, "value"))
            .filter(|value| value.id() != n.id())?;
        self.use_render(unwrap_expr(initial), id.into())
    }

    /// The place where the caller's content goes, when `n` reads a slot that holds a node.
    fn slot_outlet(&self, n: Ast<'_>, id: &str) -> Option<m::Node> {
        let m::Expr::Slot { slot, path } = self.expr(n) else {
            return None;
        };
        if !path.is_empty() {
            return None;
        }
        self.slots
            .iter()
            .find(|candidate| candidate.id == slot && candidate.ty == m::TypeRef::Node)?;
        Some(m::Node::Outlet(m::Outlet {
            id: id.into(),
            slot,
            location: self.file.loc(n),
        }))
    }

    /// A call to one of the library functions that make an element.
    fn element_call(&mut self, n: Ast<'_>, id: &str) -> Option<m::Node> {
        if let Some(rendered) = self.use_render(n, id.into()) {
            return Some(rendered);
        }
        if let Some(invoke) = self.flex_render(n, id) {
            return Some(invoke);
        }
        self.is_react_create_element(n)
            .then(|| self.create_element(n, id.into()))
    }

    /// `condition ? yes : no` or `condition && yes`.
    fn branch(&mut self, n: Ast<'_>, id: String) -> m::Node {
        let condition = field(n, "condition").or_else(|| field(n, "left"));
        let yes = field(n, "consequence").or_else(|| field(n, "right"));
        let (Some(condition), Some(yes)) = (condition, yes) else {
            return self.placeholder(n, id, "Incomplete branch");
        };
        let (on, when) = match (
            self.file.name(condition, "operator"),
            field(condition, "left"),
            field(condition, "right").and_then(|v| literal(self.file, v)),
        ) {
            (Some("==="), Some(left), Some(value)) => (self.expr(left), m::Match::Equals(value)),
            _ => (self.expr(condition), m::Match::Truthy(true)),
        };
        let arms = vec![
            m::Arm {
                when,
                children: vec![self.node(yes, format!("{id}.0.0"))],
            },
            m::Arm {
                when: m::Match::Otherwise,
                children: field(n, "alternative")
                    .map(|c| self.node(c, format!("{id}.1.0")))
                    .into_iter()
                    .collect(),
            },
        ];
        m::Node::Branch(m::Branch {
            id,
            on,
            arms,
            location: self.file.loc(n),
        })
    }

    /// A call that yields text, a list or the result of a callback slot.
    fn value_call(&mut self, n: Ast<'_>, id: String) -> m::Node {
        if let Some(value) = crate::catalog::lookup(self.files, self.file, n) {
            return self.text(n, id, vec![m::Expr::Literal { value }]);
        }
        let function = field(n, "function");
        if let Some(function) = function.filter(|f| f.kind() == "identifier")
            && let Some(slot) = self
                .slots
                .iter()
                .find(|slot| slot.name == self.file.text(function))
        {
            let callee = m::Expr::Slot {
                slot: slot.id.clone(),
                path: vec![],
            };
            return self.invoke(n, id, callee);
        }
        if function.and_then(|f| self.file.name(f, "property")) == Some("map") {
            return self.list(n, id);
        }
        if let Some(expr) = self.pure_expression(n) {
            return self.text(n, id, vec![expr]);
        }
        if self.table_chain(n).is_none()
            && let Some(function) = function
            && function.kind() == "member_expression"
            && let Some(callee) = self.binding(function)
        {
            return self.invoke(n, id, callee);
        }
        self.text(n, id, vec![self.expr(n)])
    }

    fn invoke(&self, call: Ast<'_>, id: String, callee: m::Expr) -> m::Node {
        m::Node::Invoke(m::Invoke {
            id,
            callee,
            arguments: field(call, "arguments")
                .map(children)
                .unwrap_or_default()
                .into_iter()
                .map(|argument| self.expr(argument))
                .collect(),
            location: self.file.loc(call),
        })
    }

    pub(super) fn child_nodes(&mut self, n: Ast<'_>, id: &str) -> Vec<m::Node> {
        let mut nodes = Vec::new();
        for c in children(n).into_iter().filter(|c| {
            !(matches!(c.kind(), "jsx_opening_element" | "jsx_closing_element")
                || c.kind() == "jsx_expression" && first(*c).is_none())
        }) {
            if n.kind() == "jsx_self_closing_element" {
                break;
            }
            nodes.push(self.node(c, format!("{id}.{}", nodes.len())));
        }
        nodes
    }
}
