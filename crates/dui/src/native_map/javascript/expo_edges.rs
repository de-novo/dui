//! Navigation of Expo Router: links, redirects and calls on a router that a hook can pass on.
use super::{
    super::edges::NavigationKind,
    component::{Component, Prop, Props, attribute, bound, is_component_tag, opening, returned},
    expo::matching,
    modules::{Graph, Module},
    report::{Call, Entry, Relations},
    tree::{Field, Kind, NodeId},
    values::{Conditions, Goal, Meaning, Target},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

/// A function by its file and position.
type FunctionKey = (String, i64);

/// What a hook returns: the router itself, or an object with the router in some properties.
#[derive(Default)]
struct Returned {
    router: bool,
    properties: BTreeSet<String>,
}

/// The names in a component that hold the router, and those that hold an object with it.
#[derive(Default)]
struct Bindings {
    routers: BTreeSet<String>,
    objects: BTreeMap<String, Rc<Returned>>,
}

struct Routers<'a> {
    graph: &'a Graph,
    hooks: RefCell<BTreeMap<FunctionKey, Rc<Returned>>>,
}

impl Routers<'_> {
    fn is_expo(&self, module: &Rc<Module>, expr: Option<NodeId>, name: &str) -> bool {
        self.graph
            .external(module, expr)
            .is_some_and(|(package, export)| package == "expo-router" && export == name)
    }

    fn called(
        &self,
        module: &Rc<Module>,
        call: NodeId,
        seen: &mut BTreeSet<FunctionKey>,
    ) -> Option<Rc<Returned>> {
        let callee = module.tree.one(call, Field::Expression);
        let decl = self.graph.local_decl(module, callee)?;
        Some(self.returned(&decl.module, decl.node, seen))
    }

    fn is_router_call(
        &self,
        module: &Rc<Module>,
        expr: NodeId,
        seen: &mut BTreeSet<FunctionKey>,
    ) -> bool {
        let tree = &module.tree;
        tree.is(expr, Kind::CallExpression)
            && (self.is_expo(module, tree.one(expr, Field::Expression), "useRouter")
                || self
                    .called(module, expr, seen)
                    .is_some_and(|returned| returned.router))
    }

    fn returned(
        &self,
        module: &Rc<Module>,
        function: NodeId,
        seen: &mut BTreeSet<FunctionKey>,
    ) -> Rc<Returned> {
        let tree = &module.tree;
        let key = (module.file.clone(), tree.pos(function));
        if let Some(known) = self.hooks.borrow().get(&key) {
            return known.clone();
        }
        if !seen.insert(key.clone()) {
            return Rc::default();
        }
        let bindings = self.bindings(module, function, seen);
        let mut found = Returned::default();
        for value in returned(tree, function) {
            let Some(value) = tree.unwrap(Some(value)) else {
                continue;
            };
            if tree.is(value, Kind::ObjectLiteralExpression) {
                for property in tree.many(value, Field::Properties) {
                    let Some(name) = tree.name(*property) else {
                        continue;
                    };
                    let holds = if tree.is(*property, Kind::ShorthandPropertyAssignment) {
                        bindings.routers.contains(name)
                    } else {
                        tree.is(*property, Kind::PropertyAssignment)
                            && tree
                                .unwrap(tree.one(*property, Field::Initializer))
                                .is_some_and(|value| self.is_router(module, value, &bindings, seen))
                    };
                    if holds {
                        found.properties.insert(name.to_owned());
                    }
                }
            } else if self.is_router(module, value, &bindings, seen) {
                found.router = true;
            }
        }
        let found = Rc::new(found);
        self.hooks.borrow_mut().insert(key, found.clone());
        found
    }

    fn is_router(
        &self,
        module: &Rc<Module>,
        value: NodeId,
        bindings: &Bindings,
        seen: &mut BTreeSet<FunctionKey>,
    ) -> bool {
        module
            .tree
            .identifier(value)
            .is_some_and(|name| bindings.routers.contains(name))
            || self.is_router_call(module, value, seen)
    }

    fn bindings(
        &self,
        module: &Rc<Module>,
        function: NodeId,
        seen: &mut BTreeSet<FunctionKey>,
    ) -> Bindings {
        let tree = &module.tree;
        let mut found = Bindings::default();
        for (local, (specifier, imported)) in &module.imports {
            if specifier == "expo-router" && imported == "router" {
                found.routers.insert(local.clone());
            }
        }
        for node in tree.preorder(function) {
            if !tree.is(node, Kind::VariableDeclaration) {
                continue;
            }
            let Some(name) = tree.one(node, Field::Name) else {
                continue;
            };
            let Some(value) = tree.unwrap(tree.one(node, Field::Initializer)) else {
                continue;
            };
            if let Some(name) = tree.identifier(name) {
                self.bind_name(module, name, value, &mut found, seen);
            } else if tree.is(name, Kind::ObjectBindingPattern) {
                let object = match tree.identifier(value) {
                    Some(object) => found.objects.get(object).cloned(),
                    None if tree.is(value, Kind::CallExpression) => {
                        self.called(module, value, seen)
                    }
                    None => None,
                };
                let Some(object) = object else { continue };
                for (name, property) in bound(tree, name) {
                    if object.properties.contains(property) {
                        found.routers.insert(name.to_owned());
                    }
                }
            }
        }
        found
    }

    fn bind_name(
        &self,
        module: &Rc<Module>,
        name: &str,
        value: NodeId,
        found: &mut Bindings,
        seen: &mut BTreeSet<FunctionKey>,
    ) {
        let tree = &module.tree;
        if tree.is(value, Kind::CallExpression) {
            if self.is_router_call(module, value, seen) {
                found.routers.insert(name.to_owned());
            } else if let Some(returned) = self.called(module, value, seen) {
                if returned.router {
                    found.routers.insert(name.to_owned());
                }
                if !returned.properties.is_empty() {
                    found.objects.insert(name.to_owned(), returned);
                }
            }
            return;
        }
        let holds = tree
            .identifier(value)
            .is_some_and(|other| found.routers.contains(other))
            || found.has_property(module, value);
        if holds {
            found.routers.insert(name.to_owned());
        }
    }
}

impl Bindings {
    fn has_property(&self, module: &Module, value: NodeId) -> bool {
        module
            .tree
            .property_of_name(value)
            .is_some_and(|(object, property)| {
                self.objects
                    .get(object)
                    .is_some_and(|returned| returned.properties.contains(property))
            })
    }
}

/// Follow each screen through the components and helpers that it uses.
pub(super) fn relate(entries: &[Entry], graph: &Graph) -> Relations {
    let routers = Routers {
        graph,
        hooks: RefCell::default(),
    };
    let mut relations = Relations::default();
    for entry in entries {
        let Some(root) = &entry.root else { continue };
        let mut visited = BTreeSet::new();
        let mut queue = vec![(root.clone(), Vec::new(), Props::new())];
        let mut next = 0;
        while let Some((decl, via, props)) = queue.get(next).cloned() {
            next += 1;
            let key = (
                decl.module.file.clone(),
                decl.name.clone(),
                decl.module.tree.pos(decl.node),
                props.clone(),
            );
            if !visited.insert(key) {
                continue;
            }
            let component = Component::new(graph, decl, via, props);
            let walk = Walk {
                bindings: routers.bindings(&component.module, component.node, &mut BTreeSet::new()),
                routers: &routers,
                component: &component,
                entry,
                entries,
            };
            component.scan(|node, conditions| {
                walk.element(node, conditions, &mut relations, &mut queue);
                walk.call(node, conditions, &mut relations, &mut queue);
                true
            });
        }
    }
    relations
}

type Queue = Vec<(super::resolve::Decl, Vec<String>, Props)>;

struct Walk<'a> {
    routers: &'a Routers<'a>,
    component: &'a Component<'a>,
    bindings: Bindings,
    entry: &'a Entry,
    entries: &'a [Entry],
}

impl Walk<'_> {
    fn element(
        &self,
        node: NodeId,
        conditions: &Conditions,
        relations: &mut Relations,
        queue: &mut Queue,
    ) {
        let component = self.component;
        let module = &component.module;
        let tree = &module.tree;
        let Some(element) = opening(tree, node) else {
            return;
        };
        let tag = tree.one(element, Field::TagName);
        let is_redirect = self.routers.is_expo(module, tag, "Redirect");
        if is_redirect || self.routers.is_expo(module, tag, "Link") {
            let kind = if is_redirect {
                NavigationKind::Redirect
            } else {
                NavigationKind::Link
            };
            if let Some(target) = attribute(tree, element, "href") {
                self.record(element, kind, target, conditions, relations);
            }
        } else if tag.is_some_and(|tag| is_component_tag(tree, tag))
            && let Some(child) = component.graph.local_decl(module, tag)
        {
            let via = component.via_next(&child.name);
            queue.push((child, via, component.static_props(element)));
        }
    }

    fn call(
        &self,
        node: NodeId,
        conditions: &Conditions,
        relations: &mut Relations,
        queue: &mut Queue,
    ) {
        let component = self.component;
        let module = &component.module;
        let tree = &module.tree;
        if !tree.is(node, Kind::CallExpression) {
            return;
        }
        let Some(callee) = tree.unwrap(tree.one(node, Field::Expression)) else {
            return;
        };
        let is_property = tree.is(callee, Kind::PropertyAccessExpression);
        let is_method = matches!(
            tree.name(callee),
            Some("push" | "replace" | "navigate" | "dismissTo")
        );
        if is_property && is_method {
            let receiver = tree.unwrap(tree.one(callee, Field::Expression));
            if receiver.is_some_and(|receiver| self.is_router(receiver))
                && let Some(target) = tree.one(node, Field::Arguments)
            {
                self.record(
                    node,
                    NavigationKind::Navigate,
                    target,
                    conditions,
                    relations,
                );
            }
        } else if (is_property || tree.is(callee, Kind::Identifier))
            && let Some(helper) = component.graph.local_decl(module, Some(callee))
            && helper.module.tree.is_function(helper.node)
        {
            let via = component.via_next(&helper.name);
            queue.push((helper, via, Props::new()));
        }
    }

    fn is_router(&self, receiver: NodeId) -> bool {
        let module = &self.component.module;
        match module.tree.identifier(receiver) {
            Some(name) => {
                self.bindings.routers.contains(name)
                    || self.routers.is_expo(module, Some(receiver), "router")
            }
            None => self.bindings.has_property(module, receiver),
        }
    }

    fn record(
        &self,
        node: NodeId,
        kind: NavigationKind,
        target: NodeId,
        conditions: &Conditions,
        relations: &mut Relations,
    ) {
        let component = self.component;
        let call = Call {
            from: &self.entry.screen,
            component,
            kind,
            node,
        };
        let targets = match component.prop(Some(target)) {
            Some(Prop::Text(text)) => vec![Target {
                goal: Meaning::Path.exact(text.clone()),
                conditions: conditions.clone(),
            }],
            Some(Prop::Flag(_)) | None => {
                component
                    .graph
                    .targets(&component.scope, Some(target), conditions, Meaning::Path)
            }
        };
        for Target { goal, conditions } in targets {
            let shown = match &goal {
                Goal::External => continue,
                Goal::Dynamic(text) => {
                    let edge = call.dynamic(&conditions, "dynamic-target", text);
                    relations.unresolved.push(edge);
                    continue;
                }
                Goal::Exact(raw) | Goal::Pattern(raw, _) => raw.clone(),
            };
            let matches = matching(&goal, self.entries, &self.entry.screen.path);
            relations.connect(&call, &conditions, ("Route", shown), &matches, |screen| {
                &screen.path
            });
        }
    }
}
