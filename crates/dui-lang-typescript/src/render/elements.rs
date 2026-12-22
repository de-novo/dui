//! Renders one JSX element, choosing its tag.

use super::{
    Context,
    syntax_values::{enclosing_const, object_key, tag},
};
use crate::{
    symbols::literal,
    syntax::{children, field, unwrap_expr},
};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

impl Context<'_> {
    pub(super) fn element(&mut self, n: Ast<'_>, id: String) -> m::Node {
        let open = tag(n);
        let Some(name) = self.file.name(open, "name") else {
            return m::Node::Fragment(m::Fragment {
                provides: None,
                children: self.child_nodes(n, &id),
                id,
                location: self.file.loc(n),
            });
        };
        // A local choice of native tags preserves the same attributes and children on both arms.
        if name.starts_with(char::is_uppercase)
            && let Some(choice) = enclosing_const(self.file, open, name)
            && choice.kind() == "ternary_expression"
            && let (Some(condition), Some(yes), Some(no)) = (
                field(choice, "condition"),
                field(choice, "consequence"),
                field(choice, "alternative"),
            )
            && let (Some(serde_json::Value::String(yes)), Some(serde_json::Value::String(no))) =
                (literal(self.file, yes), literal(self.file, no))
            && [yes.as_str(), no.as_str()]
                .iter()
                .all(|tag| !tag.is_empty() && tag.bytes().all(|b| b.is_ascii_lowercase()))
        {
            return m::Node::Branch(m::Branch {
                on: self.expr(condition),
                arms: vec![
                    m::Arm {
                        when: m::Match::Truthy(true),
                        children: vec![self.named_element(n, format!("{id}.0.0"), &yes)],
                    },
                    m::Arm {
                        when: m::Match::Otherwise,
                        children: vec![self.named_element(n, format!("{id}.1.0"), &no)],
                    },
                ],
                id,
                location: self.file.loc(n),
            });
        }
        // A mixed choice between a native host and a component expression is likewise a
        // runtime branch. Choosing the native fallback for every invocation would invent
        // the wrong host when the component arm is selected.
        if name.starts_with(char::is_uppercase)
            && let Some(choice) = enclosing_const(self.file, open, name)
            && choice.kind() == "ternary_expression"
            && let (Some(condition), Some(yes), Some(no)) = (
                field(choice, "condition"),
                field(choice, "consequence"),
                field(choice, "alternative"),
            )
        {
            let native_arm = |node: Ast<'_>| {
                literal(self.file, node).and_then(|value| match value {
                    serde_json::Value::String(tag)
                        if !tag.is_empty() && tag.bytes().all(|b| b.is_ascii_lowercase()) =>
                    {
                        Some(tag)
                    }
                    _ => None,
                })
            };
            let component_arm = |node: Ast<'_>| {
                let node = unwrap_expr(node);
                matches!(node.kind(), "identifier" | "member_expression")
                    .then(|| self.file.text(node).to_owned())
                    .filter(|name| name.starts_with(char::is_uppercase) || name.contains('.'))
            };
            let yes_native = native_arm(yes);
            let no_native = native_arm(no);
            if yes_native.is_some() != no_native.is_some() {
                let (native_first, native_tag, component) = if let Some(tag) = yes_native {
                    (true, tag, component_arm(no))
                } else {
                    (false, no_native.unwrap_or_default(), component_arm(yes))
                };
                let location = self.file.loc(n);
                let on = self.expr(condition);
                let native_arm_index = if native_first { 0 } else { 1 };
                let component_arm_index = 1 - native_arm_index;
                let native_node =
                    self.named_element(n, format!("{id}.{native_arm_index}.0"), &native_tag);
                let component_node = match component {
                    Some(component) => {
                        self.named_element(n, format!("{id}.{component_arm_index}.0"), &component)
                    }
                    None => self.placeholder(
                        n,
                        format!("{id}.{component_arm_index}.0"),
                        "Unresolved component",
                    ),
                };
                let (truthy_node, otherwise_node) = if native_first {
                    (native_node, component_node)
                } else {
                    (component_node, native_node)
                };
                return m::Node::Branch(m::Branch {
                    on,
                    arms: vec![
                        m::Arm {
                            when: m::Match::Truthy(true),
                            children: vec![truthy_node],
                        },
                        m::Arm {
                            when: m::Match::Otherwise,
                            children: vec![otherwise_node],
                        },
                    ],
                    id,
                    location,
                });
            }
        }
        // A local choice among imported components is likewise a branch, not a placeholder.
        // Only closed literal arms are expanded; an open expression remains unresolved.
        if name.starts_with(char::is_uppercase)
            && let Some(choice) = enclosing_const(self.file, open, name)
        {
            let component_name = |node: Ast<'_>| {
                let node = unwrap_expr(node);
                (node.kind() == "identifier")
                    .then(|| self.file.text(node).to_owned())
                    .filter(|candidate| {
                        candidate.starts_with(char::is_uppercase)
                            && (self.file.bindings.contains_key(candidate)
                                || self.component(candidate).is_some())
                    })
            };
            if choice.kind() == "ternary_expression"
                && let (Some(condition), Some(yes), Some(no)) = (
                    field(choice, "condition"),
                    field(choice, "consequence"),
                    field(choice, "alternative"),
                )
                && let (Some(yes), Some(no)) = (component_name(yes), component_name(no))
            {
                return m::Node::Branch(m::Branch {
                    on: self.expr(condition),
                    arms: vec![
                        m::Arm {
                            when: m::Match::Truthy(true),
                            children: vec![self.named_element(n, format!("{id}.0.0"), &yes)],
                        },
                        m::Arm {
                            when: m::Match::Otherwise,
                            children: vec![self.named_element(n, format!("{id}.1.0"), &no)],
                        },
                    ],
                    id,
                    location: self.file.loc(n),
                });
            }
            if choice.kind() == "subscript_expression"
                && let (Some(object), Some(index)) = (
                    field(choice, "object").map(unwrap_expr),
                    field(choice, "index"),
                )
                && object.kind() == "object"
            {
                let mut arms = Vec::new();
                for pair in children(object) {
                    if pair.kind() != "pair" {
                        arms.clear();
                        break;
                    }
                    let Some(key) = field(pair, "key").and_then(|key| object_key(self.file, key))
                    else {
                        arms.clear();
                        break;
                    };
                    let Some(target) = field(pair, "value").and_then(component_name) else {
                        arms.clear();
                        break;
                    };
                    arms.push((key, target));
                }
                if !arms.is_empty() {
                    let on = self.expr(index);
                    return m::Node::Branch(m::Branch {
                        on,
                        arms: arms
                            .into_iter()
                            .enumerate()
                            .map(|(index, (key, target))| m::Arm {
                                when: m::Match::Equals(key.into()),
                                children: vec![self.named_element(
                                    n,
                                    format!("{id}.{index}.0"),
                                    &target,
                                )],
                            })
                            .chain(std::iter::once(m::Arm {
                                when: m::Match::Otherwise,
                                children: Vec::new(),
                            }))
                            .collect(),
                        id,
                        location: self.file.loc(n),
                    });
                }
            }
        }
        self.named_element(n, id, name)
    }
}
