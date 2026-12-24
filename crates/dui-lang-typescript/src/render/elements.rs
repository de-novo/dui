//! Renders one JSX element, branching where a local name chooses its tag.

use super::{
    Context,
    nodes::truthy_branch,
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
        if name.starts_with(char::is_uppercase)
            && let Some(choice) = enclosing_const(self.file, open, name)
            && let Some(branch) = self.tag_choice(n, choice, &id)
        {
            return branch;
        }
        self.named_element(n, id, name)
    }

    /// A local choice among tags is a branch whose arms keep the same attributes and children.
    /// Only closed arms are expanded; an open expression remains unresolved.
    fn tag_choice(&mut self, n: Ast<'_>, choice: Ast<'_>, id: &str) -> Option<m::Node> {
        match choice.kind() {
            "ternary_expression" => self.conditional_tag(n, choice, id),
            "subscript_expression" => self.tag_table(n, choice, id),
            _ => None,
        }
    }

    fn conditional_tag(&mut self, n: Ast<'_>, choice: Ast<'_>, id: &str) -> Option<m::Node> {
        let condition = field(choice, "condition")?;
        let yes = field(choice, "consequence")?;
        let no = field(choice, "alternative")?;
        let (on, truthy, otherwise) = match (self.native_tag(yes), self.native_tag(no)) {
            (Some(yes), Some(no)) => (
                self.expr(condition),
                self.named_element(n, format!("{id}.0.0"), &yes),
                self.named_element(n, format!("{id}.1.0"), &no),
            ),
            // Choosing the native fallback for every invocation would invent the wrong host when
            // the component arm is selected.
            (Some(yes), None) => (
                self.expr(condition),
                self.named_element(n, format!("{id}.0.0"), &yes),
                self.component_arm(n, format!("{id}.1.0"), no),
            ),
            // The native arm is rendered first here too, so the edges keep their order.
            (None, Some(no)) => {
                let on = self.expr(condition);
                let otherwise = self.named_element(n, format!("{id}.1.0"), &no);
                let truthy = self.component_arm(n, format!("{id}.0.0"), yes);
                (on, truthy, otherwise)
            }
            (None, None) => {
                let (yes, no) = (self.known_component(yes)?, self.known_component(no)?);
                (
                    self.expr(condition),
                    self.named_element(n, format!("{id}.0.0"), &yes),
                    self.named_element(n, format!("{id}.1.0"), &no),
                )
            }
        };
        Some(truthy_branch(
            id.into(),
            self.file.loc(n),
            on,
            vec![truthy],
            vec![otherwise],
        ))
    }

    /// `{ key: Component }[index]`.
    fn tag_table(&mut self, n: Ast<'_>, choice: Ast<'_>, id: &str) -> Option<m::Node> {
        let object = field(choice, "object").map(unwrap_expr)?;
        let index = field(choice, "index")?;
        if object.kind() != "object" {
            return None;
        }
        let targets = children(object)
            .into_iter()
            .map(|pair| {
                if pair.kind() != "pair" {
                    return None;
                }
                let key = object_key(self.file, field(pair, "key")?)?;
                Some((key, self.known_component(field(pair, "value")?)?))
            })
            .collect::<Option<Vec<_>>>()
            .filter(|targets| !targets.is_empty())?;
        let on = self.expr(index);
        let mut arms: Vec<_> = targets
            .into_iter()
            .enumerate()
            .map(|(index, (key, target))| m::Arm {
                when: m::Match::Equals(key.into()),
                children: vec![self.named_element(n, format!("{id}.{index}.0"), &target)],
            })
            .collect();
        arms.push(m::Arm {
            when: m::Match::Otherwise,
            children: Vec::new(),
        });
        Some(m::Node::Branch(m::Branch {
            on,
            arms,
            id: id.into(),
            location: self.file.loc(n),
        }))
    }

    fn native_tag(&self, node: Ast<'_>) -> Option<String> {
        match literal(self.file, node)? {
            serde_json::Value::String(tag)
                if !tag.is_empty() && tag.bytes().all(|b| b.is_ascii_lowercase()) =>
            {
                Some(tag)
            }
            _ => None,
        }
    }

    /// The name of an imported or project component.
    fn known_component(&self, node: Ast<'_>) -> Option<String> {
        let node = unwrap_expr(node);
        let name = self.file.text(node);
        (node.kind() == "identifier"
            && name.starts_with(char::is_uppercase)
            && (self.file.bindings.contains_key(name) || self.component(name).is_some()))
        .then(|| name.to_owned())
    }

    /// The arm beside a native tag; anything but a component name stays a placeholder.
    fn component_arm(&mut self, n: Ast<'_>, id: String, node: Ast<'_>) -> m::Node {
        let node = unwrap_expr(node);
        let name = self.file.text(node);
        if matches!(node.kind(), "identifier" | "member_expression")
            && (name.starts_with(char::is_uppercase) || name.contains('.'))
        {
            self.named_element(n, id, name)
        } else {
            self.placeholder(n, id, "Unresolved component")
        }
    }
}
