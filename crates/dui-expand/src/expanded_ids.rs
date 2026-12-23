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
    struct RenumberState<'a> {
        component: &'a str,
        counter: usize,
        used: BTreeSet<String>,
        mapping: BTreeMap<String, String>,
        dom_instance_source_ids: &'a BTreeMap<String, String>,
        raw_dom_facts: &'a BTreeMap<String, DomFacts>,
        dom_facts: BTreeMap<String, DomFacts>,
        sources: &'a mut Vec<(String, String)>,
    }
    impl RenumberState<'_> {
        fn visit(&mut self, node: &mut sm::Node) {
            let old = node.id().to_owned();
            let mut candidate = format!("dui-expand/{}/{}", self.component, self.counter);
            while self.used.contains(&candidate) {
                self.counter += 1;
                candidate = format!("dui-expand/{}/{}", self.component, self.counter);
            }
            self.counter += 1;
            self.used.insert(candidate.clone());
            let source_id = self
                .dom_instance_source_ids
                .get(&old)
                .map(String::as_str)
                .unwrap_or(&old);
            self.mapping
                .entry(source_id.to_owned())
                .or_insert_with(|| candidate.clone());
            self.sources.push((candidate.clone(), source_id.to_owned()));
            if let Some(facts) = self.raw_dom_facts.get(&old) {
                self.dom_facts.insert(candidate.clone(), facts.clone());
            }
            let children: Vec<&mut sm::Node> = match node {
                sm::Node::Element(node) => {
                    node.id = candidate;
                    let mut children: Vec<&mut sm::Node> = node.children.iter_mut().collect();
                    if let Some(shadow_root) = &mut node.shadow_root
                        && let Some(shadow_children) = &mut shadow_root.children
                    {
                        children.extend(shadow_children.iter_mut());
                    }
                    children
                }
                sm::Node::Layer(node) => {
                    node.id = candidate;
                    node.children.iter_mut().collect()
                }
                sm::Node::Text(node) => {
                    node.id = candidate;
                    Vec::new()
                }
                sm::Node::Placeholder(node) => {
                    node.id = candidate;
                    Vec::new()
                }
                sm::Node::Fragment(node) => {
                    node.id = candidate;
                    node.children.iter_mut().collect()
                }
                sm::Node::Instance(node) => {
                    node.id = candidate;
                    node.children.iter_mut().collect()
                }
                sm::Node::Branch(node) => {
                    node.id = candidate;
                    node.arms
                        .iter_mut()
                        .flat_map(|arm| arm.children.iter_mut())
                        .collect()
                }
                sm::Node::List(node) => {
                    node.id = candidate;
                    node.children.iter_mut().collect()
                }
                sm::Node::Outlet(node) => {
                    node.id = candidate;
                    Vec::new()
                }
                sm::Node::RenderFunction(node) => {
                    node.id = candidate;
                    node.children.iter_mut().collect()
                }
                sm::Node::Invoke(node) => {
                    node.id = candidate;
                    Vec::new()
                }
                sm::Node::CreateElement(node) => {
                    node.id = candidate;
                    node.children.iter_mut().collect()
                }
            };
            for child in children {
                self.visit(child);
            }
        }
    }
    let mut state = RenumberState {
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
    let mapping = state.mapping;
    let dom_facts = state.dom_facts;

    fn remap_shadow_references(node: &mut sm::Node, mapping: &BTreeMap<String, String>) {
        if let sm::Node::Element(element) = node
            && let Some(shadow_root) = &mut element.shadow_root
        {
            if let Some(slots) = &mut shadow_root.slots {
                for slot in slots {
                    if let Some(mapped) = mapping.get(&slot.slot) {
                        slot.slot = mapped.clone();
                    }
                    for assigned in &mut slot.assigned {
                        if let Some(node_id) = &mut assigned.node
                            && let Some(mapped) = mapping.get(node_id)
                        {
                            *node_id = mapped.clone();
                        }
                    }
                }
            }
            if let Some(sheets) = &mut shadow_root.style_sheets {
                for sheet in sheets {
                    if let Some(owner) = &mut sheet.owner
                        && let Some(mapped) = mapping.get(owner)
                    {
                        *owner = mapped.clone();
                    }
                }
            }
            if let Some(children) = &mut shadow_root.children {
                for child in children {
                    remap_shadow_references(child, mapping);
                }
            }
        }
        for child in node.children_mut() {
            remap_shadow_references(child, mapping);
        }
    }
    remap_shadow_references(root, &mapping);
    (mapping, dom_facts)
}
