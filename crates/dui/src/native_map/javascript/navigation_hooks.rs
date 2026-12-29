//! Where a component gets its navigation object: hooks, props and container references.
use super::{
    component::{bound, first_parameter, returned},
    modules::{Graph, Module},
    resolve::Decl,
    tree::{Field, Kind, NodeId},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

const PACKAGES: [&str; 8] = [
    "@react-navigation/native",
    "@react-navigation/core",
    "@react-navigation/routers",
    "@react-navigation/native-stack",
    "@react-navigation/stack",
    "@react-navigation/bottom-tabs",
    "@react-navigation/drawer",
    "@react-navigation/material-top-tabs",
];

/// A function by its file and position.
type FunctionKey = (String, i64);

pub(super) struct Hooks<'a> {
    graph: &'a Graph,
    /// Whether a function returns the navigation object.
    known: RefCell<BTreeMap<FunctionKey, bool>>,
}

/// The names in a component that hold the navigation object, and the props object with it.
#[derive(Default)]
pub(super) struct Bindings {
    pub(super) navigations: BTreeSet<String>,
    props: Option<String>,
}

impl Bindings {
    /// `props.navigation` of a screen component.
    pub(super) fn is_navigation_prop(&self, module: &Module, value: NodeId) -> bool {
        module
            .tree
            .property_of_name(value)
            .is_some_and(|(object, property)| {
                self.props.as_deref() == Some(object) && property == "navigation"
            })
    }
}

impl<'a> Hooks<'a> {
    pub(super) fn new(graph: &'a Graph) -> Self {
        Self {
            graph,
            known: RefCell::default(),
        }
    }

    /// The export of a React Navigation package that an expression names.
    pub(super) fn export(&self, module: &Rc<Module>, expr: Option<NodeId>) -> Option<String> {
        self.graph
            .external(module, expr)
            .filter(|(package, _)| PACKAGES.contains(&package.as_str()))
            .map(|(_, name)| name)
    }

    pub(super) fn is_navigation(
        &self,
        module: &Rc<Module>,
        expr: Option<NodeId>,
        name: &str,
    ) -> bool {
        self.export(module, expr).as_deref() == Some(name)
    }

    /// Whether the name is a `createNavigationContainerRef()`.
    pub(super) fn is_container_ref(&self, module: &Rc<Module>, expr: NodeId) -> bool {
        self.graph
            .local_decl(module, Some(expr))
            .is_some_and(|decl| {
                let tree = &decl.module.tree;
                tree.unwrap(Some(decl.node)).is_some_and(|node| {
                    tree.is(node, Kind::CallExpression)
                        && self.is_navigation(
                            &decl.module,
                            tree.one(node, Field::Expression),
                            "createNavigationContainerRef",
                        )
                })
            })
    }

    fn is_hook_call(
        &self,
        module: &Rc<Module>,
        expr: NodeId,
        seen: &mut BTreeSet<FunctionKey>,
    ) -> bool {
        if !module.tree.is(expr, Kind::CallExpression) {
            return false;
        }
        let callee = module.tree.one(expr, Field::Expression);
        self.is_navigation(module, callee, "useNavigation")
            || self
                .graph
                .local_decl(module, callee)
                .is_some_and(|decl| self.returns_navigation(&decl, seen))
    }

    fn returns_navigation(&self, decl: &Decl, seen: &mut BTreeSet<FunctionKey>) -> bool {
        let tree = &decl.module.tree;
        let key = (decl.module.file.clone(), tree.pos(decl.node));
        if let Some(known) = self.known.borrow().get(&key) {
            return *known;
        }
        if !seen.insert(key.clone()) {
            return false;
        }
        let found = returned(tree, decl.node).into_iter().any(|value| {
            tree.unwrap(Some(value))
                .is_some_and(|value| self.is_hook_call(&decl.module, value, seen))
        });
        self.known.borrow_mut().insert(key, found);
        found
    }

    pub(super) fn bindings(
        &self,
        module: &Rc<Module>,
        function: NodeId,
        is_screen: bool,
    ) -> Bindings {
        let tree = &module.tree;
        let mut found = Bindings::default();
        if is_screen && let Some(parameter) = first_parameter(tree, function) {
            found.props = tree.identifier(parameter).map(str::to_owned);
            if tree.is(parameter, Kind::ObjectBindingPattern) {
                found.navigations = bound(tree, parameter)
                    .into_iter()
                    .filter(|(_, property)| *property == "navigation")
                    .map(|(name, _)| name.to_owned())
                    .collect();
            }
        }
        for node in tree.preorder(function) {
            if !tree.is(node, Kind::VariableDeclaration) {
                continue;
            }
            let Some((name, value)) = module.variable(node) else {
                continue;
            };
            let Some(value) = tree.unwrap(Some(value)) else {
                continue;
            };
            let holds = tree
                .identifier(value)
                .is_some_and(|other| found.navigations.contains(other))
                || found.is_navigation_prop(module, value)
                || self.is_hook_call(module, value, &mut BTreeSet::new());
            if holds {
                found.navigations.insert(name.to_owned());
            }
        }
        found
    }
}
