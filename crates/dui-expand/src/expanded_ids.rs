//! Unique identifiers for the nodes of an expanded screen.

use crate::dom_facts::DomFacts;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn assign_expanded_ids(
    root: &mut sm::Node,
    component: &str,
    dom_instance_source_ids: &BTreeMap<String, String>,
    raw_dom_facts: &BTreeMap<String, DomFacts>,
    sources: &mut Vec<(String, String)>,
) -> (BTreeMap<String, String>, BTreeMap<String, DomFacts>) {
    let mut state = Renumbering {
        component,
        counter: 0,
        used: BTreeSet::new(),
        mapping: BTreeMap::new(),
        dom_instance_source_ids,
        raw_dom_facts,
        dom_facts: BTreeMap::new(),
        sources,
    };
    state.visit(root);
    remap_shadow_references(root, &state.mapping);
    (state.mapping, state.dom_facts)
}

struct Renumbering<'a> {
    component: &'a str,
    counter: usize,
    used: BTreeSet<String>,
    mapping: BTreeMap<String, String>,
    dom_instance_source_ids: &'a BTreeMap<String, String>,
    raw_dom_facts: &'a BTreeMap<String, DomFacts>,
    dom_facts: BTreeMap<String, DomFacts>,
    sources: &'a mut Vec<(String, String)>,
}

impl Renumbering<'_> {
    fn visit(&mut self, node: &mut sm::Node) {
        let expanded = self.next_id();
        let old = std::mem::replace(id_mut(node), expanded.clone());
        if let Some(facts) = self.raw_dom_facts.get(&old) {
            self.dom_facts.insert(expanded.clone(), facts.clone());
        }
        let source_id = self
            .dom_instance_source_ids
            .get(&old)
            .cloned()
            .unwrap_or(old);
        self.mapping
            .entry(source_id.clone())
            .or_insert_with(|| expanded.clone());
        self.sources.push((expanded, source_id));
        for child in node.children_mut() {
            self.visit(child);
        }
        if let Some(children) = shadow_root(node).and_then(|root| root.children.as_mut()) {
            for child in children {
                self.visit(child);
            }
        }
    }

    fn next_id(&mut self) -> String {
        loop {
            let candidate = format!("dui-expand/{}/{}", self.component, self.counter);
            self.counter += 1;
            if self.used.insert(candidate.clone()) {
                return candidate;
            }
        }
    }
}

fn id_mut(node: &mut sm::Node) -> &mut String {
    match node {
        sm::Node::Element(node) => &mut node.id,
        sm::Node::Layer(node) => &mut node.id,
        sm::Node::Text(node) => &mut node.id,
        sm::Node::Placeholder(node) => &mut node.id,
        sm::Node::Fragment(node) => &mut node.id,
        sm::Node::Instance(node) => &mut node.id,
        sm::Node::Branch(node) => &mut node.id,
        sm::Node::List(node) => &mut node.id,
        sm::Node::Outlet(node) => &mut node.id,
        sm::Node::RenderFunction(node) => &mut node.id,
        sm::Node::Invoke(node) => &mut node.id,
        sm::Node::CreateElement(node) => &mut node.id,
    }
}

fn shadow_root(node: &mut sm::Node) -> Option<&mut sm::ShadowRoot> {
    if let sm::Node::Element(element) = node {
        element.shadow_root.as_deref_mut()
    } else {
        None
    }
}

fn remap_shadow_references(node: &mut sm::Node, mapping: &BTreeMap<String, String>) {
    let remap = |id: &mut String| {
        if let Some(mapped) = mapping.get(id) {
            id.clone_from(mapped);
        }
    };
    if let Some(shadow_root) = shadow_root(node) {
        for slot in shadow_root.slots.iter_mut().flatten() {
            remap(&mut slot.slot);
            slot.assigned
                .iter_mut()
                .filter_map(|assigned| assigned.node.as_mut())
                .for_each(remap);
        }
        shadow_root
            .style_sheets
            .iter_mut()
            .flatten()
            .filter_map(|sheet| sheet.owner.as_mut())
            .for_each(remap);
        for child in shadow_root.children.iter_mut().flatten() {
            remap_shadow_references(child, mapping);
        }
    }
    for child in node.children_mut() {
        remap_shadow_references(child, mapping);
    }
}
