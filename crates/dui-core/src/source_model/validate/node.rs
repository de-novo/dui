//! Checks one node and what it draws.

use super::check::Check;
use super::scope::{NodeScope, Scope};
use crate::source_model::slot::SlotKind;
use crate::source_model::tree::{Instance, Match, Node};
use crate::source_model::type_ref::TypeRef;
use std::collections::BTreeSet;

impl<'a> Check<'a> {
    pub(super) fn node(&mut self, pointer: &str, node: &'a Node, scope: &Scope<'a>) {
        let id = node.id();
        if self.requested == Some(id) {
            self.selected = Some((scope.component, node));
        }
        self.non_empty(format!("{pointer}/id"), id);
        let retained = NodeScope {
            component: scope.component,
            lists: scope.lists.clone(),
            bindings: scope.bindings.clone(),
        };
        if self.nodes.insert(id, retained).is_some() {
            self.error(
                format!("{pointer}/id"),
                format!("duplicate identifier {id:?}"),
            );
        }
        self.location(&format!("{pointer}/location"), node.location());
        match node {
            Node::Element(element) => {
                self.element(pointer, element, scope);
            }
            Node::Layer(layer) => {
                for (index, declaration) in layer.style.iter().enumerate() {
                    self.declaration(&format!("{pointer}/style/{index}"), declaration, scope);
                }
                self.non_empty(format!("{pointer}/from/text"), &layer.from.text);
                self.location(&format!("{pointer}/from/location"), &layer.from.location);
                if layer.children.len() != 1 {
                    self.error(
                        format!("{pointer}/children"),
                        "layer must wrap exactly one child",
                    );
                }
                self.children(&format!("{pointer}/children"), &layer.children, scope);
            }
            Node::Instance(instance) => {
                self.instance_props(pointer, instance);
                for (index, source) in instance.prop_sources.iter().enumerate() {
                    self.expr(&format!("{pointer}/propSources/{index}"), source, scope);
                }
                for (name, value) in &instance.props {
                    self.expr(&format!("{pointer}/props/{name}"), value, scope);
                }
                self.children(&format!("{pointer}/children"), &instance.children, scope);
            }
            Node::Fragment(f) => {
                if let Some(provided) = &f.provides {
                    self.non_empty(format!("{pointer}/provides/context"), &provided.context);
                    self.expr(&format!("{pointer}/provides/value"), &provided.value, scope);
                }
                self.children(&format!("{pointer}/children"), &f.children, scope);
            }
            Node::Text(text) => {
                if text.parts.is_empty() {
                    self.error(format!("{pointer}/parts"), "must have at least one part");
                }
                for (index, part) in text.parts.iter().enumerate() {
                    self.expr(&format!("{pointer}/parts/{index}"), part, scope);
                }
            }
            Node::Branch(branch) => {
                self.expr(&format!("{pointer}/on"), &branch.on, scope);
                if branch.arms.is_empty() {
                    self.error(format!("{pointer}/arms"), "must have at least one arm");
                }
                let last = branch.arms.len().saturating_sub(1);
                for (index, arm) in branch.arms.iter().enumerate() {
                    let arm_pointer = format!("{pointer}/arms/{index}");
                    if arm.when == Match::Otherwise && index != last {
                        self.error(format!("{arm_pointer}/when"), "otherwise must be last");
                    }
                    self.children(&format!("{arm_pointer}/children"), &arm.children, scope);
                }
            }
            Node::List(list) => {
                self.expr(&format!("{pointer}/source"), &list.source, scope);
                self.non_empty(format!("{pointer}/item"), &list.item);
                self.type_ref(&format!("{pointer}/itemType"), &list.item_type);
                let mut inner = scope.clone();
                inner.lists.push(list.id.as_str());
                if let Some(key) = &list.key {
                    self.expr(&format!("{pointer}/key"), key, &inner);
                }
                if list.children.is_empty() {
                    self.error(format!("{pointer}/children"), "must have an item template");
                }
                self.children(&format!("{pointer}/children"), &list.children, &inner);
            }
            Node::Outlet(outlet) => match scope.slots.get(outlet.slot.as_str()) {
                Some(slot) if slot.ty == TypeRef::Node => {}
                Some(_) => self.error(format!("{pointer}/slot"), "slot type must be node"),
                None => self.error(
                    format!("{pointer}/slot"),
                    format!(
                        "{:?} is not a slot of {:?}",
                        outlet.slot, scope.component.id
                    ),
                ),
            },
            Node::RenderFunction(function) => {
                self.render_function(pointer, function, scope);
            }
            Node::Invoke(invoke) => {
                self.expr(&format!("{pointer}/callee"), &invoke.callee, scope);
                for (index, argument) in invoke.arguments.iter().enumerate() {
                    self.expr(&format!("{pointer}/arguments/{index}"), argument, scope);
                }
            }
            Node::CreateElement(create) => {
                self.expr(&format!("{pointer}/tag"), &create.tag, scope);
                for (name, value) in &create.props {
                    self.expr(&format!("{pointer}/props/{name}"), value, scope);
                }
                self.children(&format!("{pointer}/children"), &create.children, scope);
            }
            Node::Placeholder(placeholder) => {
                self.non_empty(format!("{pointer}/reason"), &placeholder.reason);
                if let Some(subject) = &placeholder.subject {
                    self.non_empty(format!("{pointer}/subject"), subject);
                }
            }
        }
    }

    fn instance_props(&mut self, pointer: &str, instance: &Instance) {
        match self.components.get(instance.component.as_str()) {
            Some(target) => {
                let props: BTreeSet<&str> = target
                    .slots
                    .iter()
                    .filter(|slot| slot.kind == SlotKind::Prop)
                    .map(|slot| slot.name.as_str())
                    .collect();
                let accepts_rest = target
                    .slots
                    .iter()
                    .any(|slot| slot.kind == SlotKind::Prop && slot.name.starts_with("..."));
                for name in instance.props.keys() {
                    if name.starts_with("...") {
                        continue;
                    }
                    if !props.contains(name.as_str()) && !accepts_rest {
                        self.error(
                            format!("{pointer}/props/{name}"),
                            format!("{:?} has no prop {name:?}", instance.component),
                        );
                    }
                }
            }
            None => self.error(
                format!("{pointer}/component"),
                format!("unknown component {:?}", instance.component),
            ),
        }
    }

    pub(super) fn children(&mut self, pointer: &str, children: &'a [Node], scope: &Scope<'a>) {
        for (index, child) in children.iter().enumerate() {
            self.node(&format!("{pointer}/{index}"), child, scope);
        }
    }
}
