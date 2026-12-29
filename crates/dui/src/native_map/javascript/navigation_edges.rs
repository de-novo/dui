//! Navigation of React Navigation: links, calls on a navigation object and dispatched actions.
use super::{
    super::edges::{NavigationKind, ScreenRef},
    component::{Component, Prop, Props, attribute, is_component_tag, opening},
    modules::Graph,
    navigation_hooks::{Bindings, Hooks},
    report::{Call, Entry, Relations},
    resolve::Decl,
    text::collapse,
    tree::{Field, Kind, NodeId},
    values::{Conditions, Goal, Meaning, Target},
};
use std::collections::BTreeSet;

/// Follow each screen through the components and helpers that it uses.
pub(super) fn relate(entries: &[Entry], graph: &Graph) -> Relations {
    let hooks = Hooks::new(graph);
    let mut relations = Relations::default();
    for entry in entries {
        let Some(root) = &entry.root else { continue };
        let mut visited = BTreeSet::new();
        let mut queue = vec![(root.clone(), Vec::new(), Props::new(), true)];
        let mut next = 0;
        while let Some((decl, via, props, is_screen)) = queue.get(next).cloned() {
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
                bindings: hooks.bindings(&component.module, component.node, is_screen),
                hooks: &hooks,
                component: &component,
                entry,
                entries,
            };
            component
                .scan(|node, conditions| walk.visit(node, conditions, &mut relations, &mut queue));
        }
    }
    relations
}

type Queue = Vec<(Decl, Vec<String>, Props, bool)>;

struct Walk<'a> {
    hooks: &'a Hooks<'a>,
    component: &'a Component<'a>,
    bindings: Bindings,
    entry: &'a Entry,
    entries: &'a [Entry],
}

impl Walk<'_> {
    /// A nested navigator has screens of its own, so the walk stops there.
    fn visit(
        &self,
        node: NodeId,
        conditions: &Conditions,
        relations: &mut Relations,
        queue: &mut Queue,
    ) -> bool {
        let component = self.component;
        let module = &component.module;
        let tree = &module.tree;
        if let Some(element) = opening(tree, node) {
            let tag = tree.one(element, Field::TagName);
            if tag.and_then(|tag| tree.name(tag)) == Some("Navigator") {
                return false;
            }
            if self.hooks.is_navigation(module, tag, "Link") {
                if let Some(target) = attribute(tree, element, "screen") {
                    let call = self.call_at(element, NavigationKind::Link);
                    self.record(&call, target, conditions, relations);
                }
            } else if tag.is_some_and(|tag| is_component_tag(tree, tag))
                && let Some(child) = component.graph.local_decl(module, tag)
            {
                let via = component.via_next(&child.name);
                queue.push((child, via, component.static_props(element), false));
            }
        }
        if tree.is(node, Kind::CallExpression) {
            self.call(node, conditions, relations, queue);
        }
        true
    }

    fn call_at(&self, node: NodeId, kind: NavigationKind) -> Call<'_> {
        Call {
            from: &self.entry.screen,
            component: self.component,
            kind,
            node,
        }
    }

    fn is_receiver(&self, expr: Option<NodeId>) -> bool {
        let module = &self.component.module;
        module.tree.unwrap(expr).is_some_and(|expr| {
            module.tree.identifier(expr).map_or_else(
                || self.bindings.is_navigation_prop(module, expr),
                |name| {
                    self.bindings.navigations.contains(name)
                        || self.hooks.is_container_ref(module, expr)
                },
            )
        })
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
        let Some(callee) = tree.unwrap(tree.one(node, Field::Expression)) else {
            return;
        };
        let is_property = tree.is(callee, Kind::PropertyAccessExpression);
        if is_property && self.is_receiver(tree.one(callee, Field::Expression)) {
            let Some(argument) = tree.one(node, Field::Arguments) else {
                return;
            };
            let call = self.call_at(node, NavigationKind::Navigate);
            match tree.name(callee) {
                Some("navigate" | "push" | "replace" | "popTo" | "jumpTo") => {
                    self.record(&call, self.named(argument), conditions, relations);
                }
                Some("reset") => self.reset(&call, argument, conditions, relations),
                Some("dispatch") => self.dispatch(&call, argument, conditions, relations),
                Some(_) | None => {}
            }
        } else if (is_property || tree.is(callee, Kind::Identifier))
            && let Some(helper) = component.graph.local_decl(module, Some(callee))
            && helper.module.tree.is_function(helper.node)
        {
            let via = component.via_next(&helper.name);
            queue.push((helper, via, Props::new(), false));
        }
    }

    /// The name inside `{ name: "Home" }`, or the argument itself.
    fn named(&self, argument: NodeId) -> NodeId {
        let tree = &self.component.module.tree;
        let argument = tree.unwrap(Some(argument)).unwrap_or(argument);
        Some(argument)
            .filter(|object| tree.is(*object, Kind::ObjectLiteralExpression))
            .and_then(|object| tree.member(Some(object), "name"))
            .unwrap_or(argument)
    }

    fn matching(&self, name: &str) -> Vec<&ScreenRef> {
        let named = |entry: &&Entry| entry.screen.name == name;
        let mut found: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|entry| {
                self.entry.navigator.is_some() && entry.navigator == self.entry.navigator
            })
            .filter(named)
            .collect();
        if found.is_empty() {
            found = self.entries.iter().filter(named).collect();
        }
        found.into_iter().map(|entry| &entry.screen).collect()
    }

    fn record(
        &self,
        call: &Call<'_>,
        target: NodeId,
        conditions: &Conditions,
        relations: &mut Relations,
    ) {
        let component = self.component;
        let targets = match component.prop(Some(target)) {
            Some(Prop::Text(text)) => vec![Target {
                goal: Goal::Exact(text.clone()),
                conditions: conditions.clone(),
            }],
            Some(Prop::Flag(_)) | None => component.graph.targets(
                &component.scope,
                Some(target),
                conditions,
                Meaning::ScreenName,
            ),
        };
        for Target { goal, conditions } in targets {
            match goal {
                Goal::Exact(name) => {
                    let matches = self.matching(&name);
                    relations.connect(call, &conditions, ("Screen", name), &matches, |screen| {
                        &screen.name
                    });
                }
                Goal::Dynamic(text) => {
                    relations
                        .unresolved
                        .push(call.dynamic(&conditions, "dynamic-target", &text))
                }
                Goal::External | Goal::Pattern(..) => {}
            }
        }
    }

    fn reset(
        &self,
        call: &Call<'_>,
        config: NodeId,
        conditions: &Conditions,
        relations: &mut Relations,
    ) {
        let tree = &self.component.module.tree;
        let last = tree
            .unwrap(tree.member(Some(config), "routes"))
            .filter(|routes| tree.is(*routes, Kind::ArrayLiteralExpression))
            .and_then(|routes| tree.many(routes, Field::Elements).last().copied());
        if let Some(name) = tree.member(last, "name") {
            self.record(call, name, conditions, relations);
            return;
        }
        relations.unresolved.push(call.unresolved(
            conditions,
            "dynamic-target",
            "Reset route list cannot be statically resolved.".to_owned(),
        ));
    }

    fn dispatch(
        &self,
        call: &Call<'_>,
        action: NodeId,
        conditions: &Conditions,
        relations: &mut Relations,
    ) {
        let tree = &self.component.module.tree;
        if self.action(call, action, conditions, relations).is_some() {
            return;
        }
        let shown = collapse(&tree.source(action), 80);
        relations.unresolved.push(call.unresolved(
            conditions,
            "dynamic-action",
            format!("Dispatched navigation action `{shown}` cannot be statically resolved."),
        ));
    }

    /// Record a known action. `None` means that nothing is known about it.
    fn action(
        &self,
        call: &Call<'_>,
        action: NodeId,
        conditions: &Conditions,
        relations: &mut Relations,
    ) -> Option<()> {
        let module = &self.component.module;
        let tree = &module.tree;
        let action = tree
            .unwrap(Some(action))
            .filter(|action| tree.is(*action, Kind::CallExpression))?;
        let callee = tree
            .unwrap(tree.one(action, Field::Expression))
            .filter(|callee| tree.is(*callee, Kind::PropertyAccessExpression))?;
        let creator = tree.one(callee, Field::Expression);
        let creator = self.hooks.export(module, creator);
        let from = |name: &str| creator.as_deref() == Some(name);
        let argument = tree.one(action, Field::Arguments);
        let target = match tree.name(callee)? {
            "push" | "replace" | "popTo" if from("StackActions") => argument?,
            "jumpTo" if from("TabActions") || from("DrawerActions") => argument?,
            "navigate" if from("CommonActions") => self.named(argument?),
            "reset" if from("CommonActions") => {
                self.reset(call, argument?, conditions, relations);
                return Some(());
            }
            "pop" | "popToTop" => return from("StackActions").then_some(()),
            "goBack" | "setParams" => return from("CommonActions").then_some(()),
            "openDrawer" | "closeDrawer" | "toggleDrawer" => {
                return from("DrawerActions").then_some(());
            }
            _ => return None,
        };
        self.record(call, target, conditions, relations);
        Some(())
    }
}
