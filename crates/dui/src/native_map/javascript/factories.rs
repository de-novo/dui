//! Functions that make a React Navigation navigator, under any name an app gives them.
use super::{
    modules::{Graph, Module},
    tree::{Field, NodeId},
};
use std::{collections::BTreeSet, rc::Rc};

fn is_navigator_export(package: &str, name: &str) -> bool {
    package.starts_with("@react-navigation/")
        && name
            .strip_prefix("create")
            .and_then(|name| name.strip_suffix("Navigator"))
            .is_some_and(|name| name.chars().all(|c| c.is_ascii_alphabetic()))
}

/// Whether a call of this expression makes a navigator, through imports and re-exports.
pub(super) fn is_factory(graph: &Graph, module: &Rc<Module>, callee: NodeId) -> bool {
    let tree = &module.tree;
    let name = tree.text(callee);
    if name.is_some_and(|name| module.factories.contains(name)) {
        return true;
    }
    let object = tree
        .one(callee, Field::Expression)
        .and_then(|object| tree.text(object));
    if let Some(package) = object.and_then(|object| module.namespaces.get(object))
        && let Some(name) = tree.name(callee)
        && is_navigator_export(package, name)
    {
        return true;
    }
    let mut module = module.clone();
    let mut binding = name.and_then(|name| module.imports.get(name)).cloned();
    let mut seen = BTreeSet::new();
    while let Some((specifier, name)) = binding {
        if is_navigator_export(&specifier, &name) {
            return true;
        }
        let Some(file) = graph.local_file(&module, &specifier) else {
            return false;
        };
        if !seen.insert((file.clone(), name.clone())) {
            return false;
        }
        let Some(next) = graph.module(&file) else {
            return false;
        };
        module = next;
        if module.factories.contains(&name) {
            return true;
        }
        binding = module.exports.get(&name).cloned();
    }
    false
}
