//! Follow names through constants, imports and re-exports to what they stand for.
use super::{
    modules::{Binding, Graph, Module},
    tree::{Field, Kind, NodeId},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

/// Variables of a component body by name.
pub(super) type Locals = BTreeMap<String, NodeId>;

/// A declaration and the module that contains it.
#[derive(Clone)]
pub(super) struct Decl {
    pub(super) module: Rc<Module>,
    pub(super) name: String,
    pub(super) node: NodeId,
}

/// Where an expression stands: its module, the variables around it and the constants that led to it.
#[derive(Clone)]
pub(super) struct Scope {
    pub(super) module: Rc<Module>,
    pub(super) locals: Option<Rc<Locals>>,
    seen: Rc<BTreeSet<(String, String)>>,
}

impl Scope {
    pub(super) fn new(module: &Rc<Module>, locals: &Rc<Locals>) -> Self {
        Self {
            module: module.clone(),
            locals: Some(locals.clone()),
            seen: Rc::default(),
        }
    }

    fn enter(&self, module: &Rc<Module>, name: (String, String)) -> Self {
        let mut seen = BTreeSet::clone(&self.seen);
        seen.insert(name);
        Self {
            module: module.clone(),
            locals: None,
            seen: Rc::new(seen),
        }
    }
}

/// One place still to look. A stack of these keeps long re-export chains off the call stack.
enum Look {
    Export(Rc<Module>, String),
    Local(Rc<Module>, NodeId),
    /// An `export *` of the module, tried when everything after it on the stack found nothing.
    Star(Rc<Module>, usize, String),
}

fn star(module: &Rc<Module>, name: &str, look: &mut Vec<Look>) {
    look.extend(
        (0..module.star_exports.len())
            .rev()
            .map(|index| Look::Star(module.clone(), index, name.to_owned())),
    );
}

impl Graph {
    fn external_from_export(&self, module: Rc<Module>, name: &str) -> Option<Binding> {
        let mut seen = BTreeSet::new();
        let mut look = vec![Look::Export(module, name.to_owned())];
        while let Some(next) = look.pop() {
            let (module, name) = match next {
                Look::Export(module, name) => (module, name),
                Look::Star(module, index, name) => {
                    match self.local_module(&module, &module.star_exports[index]) {
                        Some(module) => (module, name),
                        None => continue,
                    }
                }
                Look::Local(..) => continue,
            };
            if !seen.insert((module.file.clone(), name.clone())) {
                continue;
            }
            let binding = module.exports.get(&name).or_else(|| {
                let local = module.local_exports.get(&name)?;
                module.imports.get(local)
            });
            let Some((specifier, imported)) = binding else {
                star(&module, &name, &mut look);
                continue;
            };
            if !specifier.starts_with('.') {
                return binding.cloned();
            }
            if let Some(module) = self.local_module(&module, specifier) {
                look.push(Look::Export(module, imported.clone()));
            }
        }
        None
    }

    /// The package and the export that an expression names, through local re-exports.
    pub(super) fn external(&self, module: &Rc<Module>, expr: Option<NodeId>) -> Option<Binding> {
        let expr = module.tree.unwrap(expr)?;
        let (specifier, imported) = match module.tree.property_of_name(expr) {
            Some((object, property)) => (module.namespaces.get(object)?, property),
            None => {
                let (specifier, imported) = module.imports.get(module.tree.identifier(expr)?)?;
                (specifier, imported.as_str())
            }
        };
        if !specifier.starts_with('.') {
            return Some((specifier.clone(), imported.to_owned()));
        }
        self.external_from_export(self.local_module(module, specifier)?, imported)
    }

    pub(super) fn export_decl(&self, module: &Rc<Module>, name: &str) -> Option<Decl> {
        self.declaration(Look::Export(module.clone(), name.to_owned()))
    }

    pub(super) fn local_decl(&self, module: &Rc<Module>, expr: Option<NodeId>) -> Option<Decl> {
        self.declaration(Look::Local(module.clone(), expr?))
    }

    fn declaration(&self, start: Look) -> Option<Decl> {
        let mut seen = BTreeSet::new();
        let mut look = vec![start];
        while let Some(next) = look.pop() {
            let found = match next {
                Look::Local(module, node) => self.look_local(&module, node, &mut look, &mut seen),
                Look::Export(module, name) => self.look_export(&module, name, &mut look, &mut seen),
                Look::Star(module, index, name) => {
                    if let Some(next) = self.local_module(&module, &module.star_exports[index]) {
                        look.push(Look::Export(next, name));
                    }
                    None
                }
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }

    fn look_export(
        &self,
        module: &Rc<Module>,
        name: String,
        look: &mut Vec<Look>,
        seen: &mut BTreeSet<(String, bool, String)>,
    ) -> Option<Decl> {
        if !seen.insert((module.file.clone(), false, name.clone())) {
            return None;
        }
        if let Some(local) = module.local_exports.get(&name) {
            if let Some(node) = module.decls.get(local) {
                if module.tree.is(*node, Kind::Identifier) {
                    look.push(Look::Local(module.clone(), *node));
                    return None;
                }
                let name = if local == "default" { &name } else { local };
                return Some(Decl {
                    module: module.clone(),
                    name: name.clone(),
                    node: *node,
                });
            }
            if self.push_binding(module, module.imports.get(local), look) {
                return None;
            }
        }
        if !self.push_binding(module, module.exports.get(&name), look) {
            star(module, &name, look);
        }
        None
    }

    fn look_local(
        &self,
        module: &Rc<Module>,
        node: NodeId,
        look: &mut Vec<Look>,
        seen: &mut BTreeSet<(String, bool, String)>,
    ) -> Option<Decl> {
        let tree = &module.tree;
        let node = tree.unwrap_component(Some(node))?;
        if tree.is_function(node) {
            return Some(Decl {
                module: module.clone(),
                name: tree.name(node).unwrap_or("<inline>").to_owned(),
                node,
            });
        }
        if let Some((object, property)) = tree.property_of_name(node) {
            let specifier = module.namespaces.get(object)?;
            let next = self.local_module(module, specifier)?;
            look.push(Look::Export(next, property.to_owned()));
            return None;
        }
        let name = tree.identifier(node)?;
        if !seen.insert((module.file.clone(), true, name.to_owned())) {
            return None;
        }
        if let Some(node) = module.decls.get(name) {
            if tree.is(*node, Kind::Identifier) {
                look.push(Look::Local(module.clone(), *node));
                return None;
            }
            return Some(Decl {
                module: module.clone(),
                name: name.to_owned(),
                node: *node,
            });
        }
        self.push_binding(module, module.imports.get(name), look);
        None
    }

    fn push_binding(
        &self,
        module: &Rc<Module>,
        binding: Option<&Binding>,
        look: &mut Vec<Look>,
    ) -> bool {
        let next = binding.and_then(|(specifier, imported)| {
            Some((self.local_module(module, specifier)?, imported.clone()))
        });
        let found = next.is_some();
        look.extend(next.map(|(module, name)| Look::Export(module, name)));
        found
    }

    /// The expression that a constant, a variable of the component or a property of one holds.
    pub(super) fn constant(&self, scope: &Scope, expr: NodeId) -> Option<(Scope, NodeId)> {
        let tree = &scope.module.tree;
        let mut names = Vec::new();
        let mut base = tree.unwrap(Some(expr))?;
        while tree.is(base, Kind::PropertyAccessExpression) {
            names.push(tree.name(base)?);
            base = tree.unwrap(tree.one(base, Field::Expression))?;
        }
        let name = tree.identifier(base)?;
        let key = (scope.module.file.clone(), name.to_owned());
        if scope.seen.contains(&key) {
            return None;
        }
        let local = scope.locals.as_ref().and_then(|locals| locals.get(name));
        let (module, mut value) = match local.or_else(|| scope.module.vars.get(name)) {
            Some(value) => (scope.module.clone(), *value),
            None => {
                let decl = self.local_decl(&scope.module, Some(base))?;
                (decl.module, decl.node)
            }
        };
        for name in names.iter().rev() {
            value = module.tree.member(Some(value), name)?;
        }
        Some((scope.enter(&module, key), value))
    }
}
