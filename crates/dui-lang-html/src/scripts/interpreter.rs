//! Owns one run of the document's scripts and the facts it leaves.

use super::{
    super::Dom,
    facts::{AttrFact, ScriptFacts},
    live_dom::{AttrRuntime, DomState, initial_attrs, initial_text},
    syntax::{named_children, node_text},
    value::{Env, EnvRef, V},
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node as Ast, Tree};

pub(super) struct Interpreter<'a> {
    pub(super) dom: &'a Dom,
    pub(super) parents: BTreeMap<usize, usize>,
    pub(super) state: DomState,
    pub(super) initial_text: BTreeMap<usize, String>,
    pub(super) global: EnvRef<'a>,
    pub(super) dom_content_loaded: Vec<V<'a>>,
    pub(super) load: Vec<V<'a>>,
    pub(super) cutoff: usize,
    work: usize,
    pub(super) call_depth: usize,
    unproven_effects: Vec<String>,
}

impl<'a> Interpreter<'a> {
    pub(super) fn new(dom: &'a Dom) -> Self {
        let mut parents = BTreeMap::new();
        for (index, node) in dom.nodes.iter().enumerate() {
            for child in &node.children {
                parents.insert(*child, index);
            }
        }
        let mut attrs = BTreeMap::new();
        let mut initial_text_map = BTreeMap::new();
        for (index, node) in dom.nodes.iter().enumerate() {
            if node.tag.is_some() {
                attrs.insert(index, initial_attrs(dom, index));
                initial_text_map.insert(index, initial_text(dom, index));
            }
        }
        Self {
            dom,
            parents,
            state: DomState {
                attrs,
                text: BTreeMap::new(),
            },
            initial_text: initial_text_map,
            global: Env::new(None),
            dom_content_loaded: vec![],
            load: vec![],
            cutoff: usize::MAX,
            work: 65_536,
            call_depth: 0,
            unproven_effects: vec![],
        }
    }

    pub(super) fn spend(&mut self) -> bool {
        if self.work == 0 {
            self.unproven_effects
                .push("script analysis work budget exceeded".into());
            return false;
        }
        self.work -= 1;
        true
    }

    pub(super) fn unknown(&mut self, node: Ast<'a>, src: &'a str) -> V<'a> {
        V::unknown(format!(
            "unsupported script expression `{}`",
            node_text(src, node)
        ))
    }

    pub(super) fn global_unknown_effect(&mut self, reason: impl Into<String>) {
        self.unproven_effects.push(reason.into());
    }

    pub(super) fn run_script(&mut self, tree: &'a Tree, src: &'a str, cutoff: usize) {
        self.cutoff = cutoff;
        let root = tree.root_node();
        self.exec_statements(named_children(root), &self.global.clone(), src);
    }

    pub(super) fn finish_events(&mut self) {
        self.cutoff = usize::MAX;
        let dom_content_loaded = self.dom_content_loaded.clone();
        for callback in dom_content_loaded {
            self.call_function(callback, vec![V::Undefined]);
        }
        let load = self.load.clone();
        for callback in load {
            self.call_function(callback, vec![V::Undefined]);
        }
    }

    pub(super) fn facts(self) -> ScriptFacts {
        let mut attrs: BTreeMap<usize, BTreeMap<String, AttrFact>> = BTreeMap::new();
        let mut changed_sources = BTreeSet::new();
        let unknown_all = !self.unproven_effects.is_empty();
        let unknown_reason = self
            .unproven_effects
            .first()
            .cloned()
            .unwrap_or_else(|| "unproven script effect".into());
        for (index, runtime) in self.state.attrs {
            if self.dom.nodes[index].tag.is_none() {
                continue;
            }
            let initial = initial_attrs(self.dom, index);
            let mut facts = BTreeMap::new();
            let names: BTreeSet<String> = initial.keys().chain(runtime.keys()).cloned().collect();
            for name in names {
                let before = initial.get(&name).cloned().unwrap_or(AttrRuntime::Absent);
                let after = runtime.get(&name).cloned().unwrap_or(AttrRuntime::Absent);
                if name == "src" && before != after {
                    changed_sources.insert(index);
                }
                if before == after && !unknown_all {
                    continue;
                }
                let fact = if unknown_all {
                    AttrFact::Unknown(unknown_reason.clone())
                } else {
                    match after {
                        AttrRuntime::Present(text) => AttrFact::Value(Value::String(text)),
                        AttrRuntime::Unknown(reason) => AttrFact::Unknown(reason),
                        AttrRuntime::Absent => AttrFact::Removed,
                    }
                };
                facts.insert(name, fact);
            }
            if !facts.is_empty() {
                attrs.insert(index, facts);
            }
        }
        if unknown_all {
            for (index, node) in self.dom.nodes.iter().enumerate() {
                if node.tag.is_none() {
                    continue;
                }
                let entry = attrs.entry(index).or_default();
                for name in node.attrs.keys() {
                    entry
                        .entry(name.clone())
                        .or_insert_with(|| AttrFact::Unknown(unknown_reason.clone()));
                }
            }
        }
        // Attribute proof is deliberately separate from child-list proof. Unsupported scripts can
        // make arbitrary attribute state unproven, but this analyzer does not infer child removal
        // or insertion from that fact alone; recognized `textContent` writes remain the only text
        // replacements recorded here.
        let text = self.state.text;
        ScriptFacts {
            attrs,
            text,
            changed_sources,
            has_unproven_effects: unknown_all,
        }
    }
}
