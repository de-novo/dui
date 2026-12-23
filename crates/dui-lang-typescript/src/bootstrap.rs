//! Bounded static screen enumeration from client bootstrap mount calls.
//!
//! Supported mount libraries and methods come exclusively from `[stack.bootstrap]` in
//! `stacks.toml`. Only screen enumeration stays static here: direct top-level mounts and
//! mounts inside directly invoked top-level entry helpers are inspected without executing
//! project code or tracing async/IIFE/`.then` chains. Dynamic or ambiguous mount targets
//! stay explicitly unknown.

mod bindings;
mod collect;
mod mount_site;
mod resolve;
mod specs;

pub use specs::{BootstrapSpec, specs};

use crate::query_views;
use crate::symbols::Files;
use crate::syntax::File;
use bindings::collect_bindings;
use collect::{MountCollector, top_level_local_functions};
use dui_core::source_model as m;
use resolve::{ResolveCtx, ResolvedTarget};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node as Ast;

pub(crate) enum Discovery<'a> {
    None,
    Component(String),
    InlineJsx {
        node: Ast<'a>,
        name: String,
    },
    Unresolved {
        reason: String,
        location: m::Location,
    },
}

pub(crate) fn discover_mounted_root<'a>(
    files: &'a Files,
    entry_file: &'a File,
    model: &m::SourceModel,
) -> Discovery<'a> {
    let bindings = collect_bindings(entry_file);
    if bindings.namespaces.is_empty() && bindings.direct_fns.is_empty() {
        return Discovery::None;
    }

    let mut collector = MountCollector {
        file: entry_file,
        bindings: &bindings,
        local_fns: top_level_local_functions(entry_file),
        mounts: Vec::new(),
        saw_conditional_or_unproven: None,
    };
    let mut call_stack = Vec::new();
    collector.collect_block(
        entry_file.tree.root_node(),
        &BTreeMap::new(),
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut call_stack,
        0,
    );

    if let Some(location) = collector.saw_conditional_or_unproven {
        return Discovery::Unresolved {
            reason: "bootstrap mount has ambiguous bindings or non-linear control flow".into(),
            location,
        };
    }
    if collector.mounts.is_empty() {
        return Discovery::None;
    }

    let dynamic = query_views::dynamic_bindings(entry_file);
    let mut resolved_components = BTreeSet::new();
    let mut resolved_inlines: Vec<(Ast<'a>, String)> = Vec::new();
    for found in &collector.mounts {
        let ctx = ResolveCtx {
            files,
            file: entry_file,
            model,
            dynamic: dynamic.clone(),
            local_consts: &found.local_consts,
            shadowed: &found.shadowed,
        };
        let mut seen_ids = BTreeSet::new();
        match ctx.resolve(found.site.element, 0, &mut seen_ids) {
            ResolvedTarget::Component(id) => {
                resolved_components.insert(id);
            }
            ResolvedTarget::InlineJsx { node, name } => {
                resolved_inlines.push((node, name));
            }
            ResolvedTarget::TextOnly => {
                return Discovery::Unresolved {
                    reason: "bootstrap mount renders text without a root screen".into(),
                    location: entry_file.loc(found.site.call),
                };
            }
            ResolvedTarget::Unknown(reason) => {
                return Discovery::Unresolved {
                    reason: reason.into(),
                    location: entry_file.loc(found.site.call),
                };
            }
        }
    }

    if resolved_components.len() == 1 && resolved_inlines.is_empty() {
        let Some(component_id) = resolved_components.into_iter().next() else {
            return Discovery::None;
        };
        return Discovery::Component(component_id);
    }
    if resolved_components.is_empty() && resolved_inlines.len() == 1 {
        let Some((node, name)) = resolved_inlines.into_iter().next() else {
            return Discovery::None;
        };
        return Discovery::InlineJsx { node, name };
    }
    Discovery::Unresolved {
        reason: "bootstrap entry mounts multiple distinct roots".into(),
        location: entry_file.loc(collector.mounts[0].site.call),
    }
}

#[cfg(test)]
mod tests {
    use super::{BootstrapSpec, specs};

    #[test]
    fn bootstrap_specs_parse_from_stacks_toml() {
        let list = specs();
        let modules: Vec<&str> = list.iter().map(|spec| spec.module.as_str()).collect();
        assert_eq!(
            modules,
            vec!["react-dom", "react-dom/client", "preact", "solid-js/web"]
        );
        let client = BootstrapSpec::from_module("react-dom/client").expect("react-dom/client");
        assert!(client.is_root_factory("createRoot"));
        assert_eq!(client.element_arg_index("hydrateRoot"), Some(1));
        let dom = BootstrapSpec::from_module("react-dom").expect("react-dom");
        assert_eq!(dom.element_arg_index("render"), Some(0));
        assert_eq!(dom.element_arg_index("hydrate"), Some(0));
    }
}
