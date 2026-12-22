//! Turns a JSX child of any kind into a node.

use super::Context;
use crate::{
    symbols::literal,
    syntax::{children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

impl Context<'_> {
    pub(super) fn placeholder(&self, n: Ast<'_>, id: String, reason: &str) -> m::Node {
        m::Node::Placeholder(m::Placeholder {
            id,
            reason: reason.into(),
            subject: None,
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
        let loc = self.file.loc(n);
        if self.table_template
            && let Some(parts) = self.local_template_parts(n)
        {
            return m::Node::Text(m::Text {
                id,
                parts,
                location: loc,
            });
        }
        if n.kind() == "identifier"
            && node.kind() == "jsx_expression"
            && let Some((condition, content)) = crate::class_view::conditional_local(self.file, n)
        {
            let on = self.expr(condition);
            return m::Node::Branch(m::Branch {
                on,
                arms: vec![
                    m::Arm {
                        when: m::Match::Truthy(true),
                        children: vec![self.node(content, format!("{id}.0.0"))],
                    },
                    m::Arm {
                        when: m::Match::Otherwise,
                        children: vec![],
                    },
                ],
                id,
                location: loc,
            });
        }
        if n.kind() == "identifier"
            && let Some((condition, consequent, alternate)) =
                crate::jsx_locals::proven_conditional_jsx_at_use(self.file, n)
        {
            let on = self.expr(condition);
            let arm_children = |renderer: &mut Self, node: Option<Ast<'_>>, suffix: &str| {
                node.map(|node| renderer.node(node, format!("{id}.{suffix}")))
                    .into_iter()
                    .collect()
            };
            return m::Node::Branch(m::Branch {
                on,
                arms: vec![
                    m::Arm {
                        when: m::Match::Truthy(true),
                        children: arm_children(self, consequent, "0.0"),
                    },
                    m::Arm {
                        when: m::Match::Otherwise,
                        children: arm_children(self, alternate, "1.0"),
                    },
                ],
                id,
                location: loc,
            });
        }
        if n.kind() == "identifier"
            && let Some(value) = crate::jsx_locals::proven_jsx_at_use(self.file, n)
        {
            let key = value.id();
            if !self.jsx_const_uses.contains(&key) {
                self.jsx_const_uses.push(key);
                let lowered = self.node(value, id);
                self.jsx_const_uses.pop();
                return lowered;
            }
        }
        if n.kind() == "identifier"
            && let Some(initial) = Self::unique_declarator(self.file, self.file.text(n))
                .and_then(|declarator| field(declarator, "value"))
                .filter(|value| value.id() != n.id())
            && let Some(lowered) = self.use_render(unwrap_expr(initial), id.clone())
        {
            return lowered;
        }
        if let m::Expr::Slot { slot, path } = self.expr(n)
            && path.is_empty()
            && let Some(slot) = self
                .slots
                .iter()
                .find(|candidate| candidate.id == slot && candidate.ty == m::TypeRef::Node)
        {
            return m::Node::Outlet(m::Outlet {
                id,
                slot: slot.id.clone(),
                location: loc,
            });
        }
        if n.kind() == "call_expression"
            && let Some(rendered) = self.use_render(n, id.clone())
        {
            return rendered;
        }
        if n.kind() == "call_expression"
            && let Some(invoke) = self.flex_render(n, &id)
        {
            return invoke;
        }
        if n.kind() == "call_expression" && self.is_react_create_element(n) {
            return self.create_element(n, id);
        }
        if let Some(expr) = self
            .catalog_preview
            .and_then(|p| p.expr(self.file, n, self.slots))
        {
            return m::Node::Text(m::Text {
                id,
                parts: vec![expr],
                location: loc,
            });
        }
        if n.kind() == "call_expression"
            && let Some(value) = crate::catalog::lookup(self.files, self.file, n)
        {
            return m::Node::Text(m::Text {
                id,
                parts: vec![m::Expr::Literal { value }],
                location: loc,
            });
        }
        if n.kind() == "call_expression"
            && let Some(function) = field(n, "function").filter(|f| f.kind() == "identifier")
            && let Some(slot) = self
                .slots
                .iter()
                .find(|slot| slot.name == self.file.text(function))
        {
            let arguments = field(n, "arguments")
                .map(children)
                .unwrap_or_default()
                .into_iter()
                .map(|argument| self.expr(argument))
                .collect();
            return m::Node::Invoke(m::Invoke {
                id,
                callee: m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                },
                arguments,
                location: loc,
            });
        }
        if matches!(n.kind(), "arrow_function" | "function_expression") {
            return self.render_function(n, id);
        }
        match n.kind() {
            "jsx_element" | "jsx_self_closing_element" => self.element(n, id),
            "ternary_expression" | "binary_expression"
                if n.kind() == "ternary_expression"
                    || self.file.name(n, "operator") == Some("&&") =>
            {
                let cond = field(n, "condition").or_else(|| field(n, "left"));
                let yes = field(n, "consequence").or_else(|| field(n, "right"));
                let (Some(cond), Some(yes)) = (cond, yes) else {
                    return self.placeholder(n, id, "Incomplete branch");
                };
                let (on, when) = match (
                    self.file.name(cond, "operator"),
                    field(cond, "left"),
                    field(cond, "right").and_then(|v| literal(self.file, v)),
                ) {
                    (Some("==="), Some(left), Some(value)) => {
                        (self.expr(left), m::Match::Equals(value))
                    }
                    _ => (self.expr(cond), m::Match::Truthy(true)),
                };
                let mut arms = vec![m::Arm {
                    when,
                    children: vec![self.node(yes, format!("{id}.0.0"))],
                }];
                arms.push(m::Arm {
                    when: m::Match::Otherwise,
                    children: field(n, "alternative")
                        .map(|c| self.node(c, format!("{id}.1.0")))
                        .into_iter()
                        .collect(),
                });
                m::Node::Branch(m::Branch {
                    id,
                    on,
                    arms,
                    location: loc,
                })
            }
            "call_expression"
                if field(n, "function").and_then(|f| self.file.name(f, "property"))
                    == Some("map") =>
            {
                self.list(n, id)
            }
            "call_expression" => {
                if let Some(expr) = self.pure_expression(n) {
                    m::Node::Text(m::Text {
                        id,
                        parts: vec![expr],
                        location: loc,
                    })
                } else if self.table_chain(n).is_none()
                    && let Some(function) = field(n, "function")
                    && function.kind() == "member_expression"
                    && let Some(callee) = self.binding(function)
                {
                    m::Node::Invoke(m::Invoke {
                        id,
                        callee,
                        arguments: field(n, "arguments")
                            .map(children)
                            .unwrap_or_default()
                            .into_iter()
                            .map(|argument| self.expr(argument))
                            .collect(),
                        location: loc,
                    })
                } else {
                    m::Node::Text(m::Text {
                        id,
                        parts: vec![self.expr(n)],
                        location: loc,
                    })
                }
            }
            "jsx_text" => m::Node::Text(m::Text {
                id,
                parts: vec![m::Expr::Literal {
                    value: self.file.text(n).into(),
                }],
                location: loc,
            }),
            _ => m::Node::Text(m::Text {
                id,
                parts: vec![self.expr(n)],
                location: loc,
            }),
        }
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
