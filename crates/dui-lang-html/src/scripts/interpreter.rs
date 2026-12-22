//! Owns one run of the document's scripts and the facts it leaves.

use super::{
    facts::{AttrFact, ScriptFacts},
    live_dom::{AttrRuntime, LiveDom, initial_attrs},
    syntax::named_children,
    value::{Env, EnvRef, Scope, V},
};
use crate::dom::Dom;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node as Ast, Tree};

pub(super) struct Interpreter<'a> {
    pub(super) page: LiveDom<'a>,
    pub(super) global: EnvRef<'a>,
    pub(super) dom_content_loaded: Vec<V<'a>>,
    pub(super) load: Vec<V<'a>>,
    work: usize,
    pub(super) call_depth: usize,
    unproven_effects: Vec<String>,
}

impl<'a> Interpreter<'a> {
    pub(super) fn new(dom: &'a Dom) -> Self {
        Self {
            page: LiveDom::new(dom),
            global: Env::new(None),
            dom_content_loaded: vec![],
            load: vec![],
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

    pub(super) fn unknown(&self, node: Ast<'a>, scope: &Scope<'a>) -> V<'a> {
        V::unknown(format!(
            "unsupported script expression `{}`",
            scope.text(node)
        ))
    }

    pub(super) fn global_unknown_effect(&mut self, reason: impl Into<String>) {
        self.unproven_effects.push(reason.into());
    }

    pub(super) fn run_script(&mut self, tree: &'a Tree, src: &'a str, cutoff: usize) {
        self.page.cutoff = cutoff;
        let scope = Scope {
            env: self.global.clone(),
            src,
        };
        self.exec_statements(named_children(tree.root_node()), &scope);
    }

    pub(super) fn finish_events(&mut self) {
        self.page.cutoff = usize::MAX;
        for callback in self.dom_content_loaded.clone() {
            self.call_function(callback, vec![V::Undefined]);
        }
        for callback in self.load.clone() {
            self.call_function(callback, vec![V::Undefined]);
        }
    }

    pub(super) fn facts(self) -> ScriptFacts {
        let unproven = self.unproven_effects.into_iter().next();
        let has_unproven_effects = unproven.is_some();
        let mut attrs = BTreeMap::new();
        let mut changed_sources = BTreeSet::new();
        for (index, after) in self.page.attrs {
            let before = initial_attrs(self.page.dom, index);
            if before.get("src").unwrap_or(&AttrRuntime::Absent)
                != after.get("src").unwrap_or(&AttrRuntime::Absent)
            {
                changed_sources.insert(index);
            }
            let facts = match &unproven {
                Some(reason) => after
                    .into_keys()
                    .map(|name| (name, AttrFact::Unknown(reason.clone())))
                    .collect(),
                None => changed_attrs(&before, after),
            };
            if !facts.is_empty() || has_unproven_effects {
                attrs.insert(index, facts);
            }
        }
        // Attribute proof is deliberately separate from child-list proof. Unsupported scripts can
        // make arbitrary attribute state unproven, but this analyzer does not infer child removal
        // or insertion from that fact alone; recognized `textContent` writes remain the only text
        // replacements recorded here.
        ScriptFacts {
            attrs,
            text: self.page.text,
            changed_sources,
            has_unproven_effects,
        }
    }
}

/// Scripts mark an attribute absent instead of dropping it, so `after` names every attribute.
fn changed_attrs(
    before: &BTreeMap<String, AttrRuntime>,
    after: BTreeMap<String, AttrRuntime>,
) -> BTreeMap<String, AttrFact> {
    after
        .into_iter()
        .filter(|(name, value)| before.get(name).unwrap_or(&AttrRuntime::Absent) != value)
        .map(|(name, value)| {
            let fact = match value {
                AttrRuntime::Present(text) => AttrFact::Value(Value::String(text)),
                AttrRuntime::Unknown(reason) => AttrFact::Unknown(reason),
                AttrRuntime::Absent => AttrFact::Removed,
            };
            (name, fact)
        })
        .collect()
}
