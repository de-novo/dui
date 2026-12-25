//! Carries the platform controls of a source tree through the expansion. A control names
//! the children that fill its slots by identifier. Expansion gives every node a new one,
//! and one child may become several nodes, so the slots hold positions in between.

use crate::expander::state::Expander;
use crate::runtime::value::Scope;
use dui_core::source_model::{Element, Node};
use std::collections::BTreeMap;

const POSITION: &str = "#child/";

impl Expander<'_> {
    /// Expands the content of a control and gives `nodes`, its expanded element, the facts
    /// that only native sources state.
    pub(crate) fn carry_native_facts(
        &mut self,
        element: &Element,
        nodes: &mut [Node],
        scope: &Scope,
        stack: &[String],
    ) {
        let [Node::Element(target)] = nodes else {
            return;
        };
        target.symbol.clone_from(&element.symbol);
        target.particles.clone_from(&element.particles);
        target
            .embedded_document
            .clone_from(&element.embedded_document);
        let Some(control) = &element.control else {
            return;
        };
        let mut positions: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for child in &element.children {
            let first = target.children.len();
            target
                .children
                .extend(self.expand_node(child, scope, stack));
            let found = (first..target.children.len()).map(|at| format!("{POSITION}{at}"));
            positions.entry(child.id()).or_default().extend(found);
        }
        let mut control = control.clone();
        for ids in control.slots.values_mut() {
            *ids = ids
                .iter()
                .filter_map(|id| positions.remove(id.as_str()))
                .flatten()
                .collect();
        }
        for part in &mut control.parts {
            part.style = self.rewrite_declarations(&part.style, scope);
        }
        control.parts.retain(|part| !part.style.is_empty());
        target.control = Some(control);
    }
}

/// Names the slotted children by their final identifiers.
pub(crate) fn name_slots(node: &mut Node) {
    if let Node::Element(element) = node
        && let Some(control) = &mut element.control
    {
        for id in control.slots.values_mut().flatten() {
            if let Some(child) = id
                .strip_prefix(POSITION)
                .and_then(|position| position.parse::<usize>().ok())
                .and_then(|position| element.children.get(position))
            {
                child.id().clone_into(id);
            }
        }
    }
    for child in node.children_mut() {
        name_slots(child);
    }
}
