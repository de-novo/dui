//! React Navigation: the screens that navigator objects and `Navigator` elements register.
use super::{
    super::edges::ScreenRef,
    component::{attribute, opening},
    factories::is_factory,
    files::read,
    host::Stop,
    modules::{Graph, Module},
    report::Report,
    text::has_infix,
    tree::{Field, Kind, NodeId, Tree},
    values::{Conditions, head, joined, not, spans, with},
};
use regex::Regex;
use std::{collections::BTreeSet, rc::Rc};

/// Nested groups beyond this depth come from an object that contains itself. The report then
/// says what it has always said about such an app.
const MAX_GROUPS: usize = 1000;
const TOO_DEEP: &str = "Maximum call stack size exceeded";

type Seen = Rc<BTreeSet<NodeId>>;

/// One file with navigator declarations.
struct Declarations<'a> {
    graph: &'a Graph,
    report: &'a mut Report,
    module: Rc<Module>,
}

/// What a registration says about one screen.
struct Screen<'a> {
    node: NodeId,
    name: &'a str,
    linking: Option<String>,
    conditions: &'a Conditions,
    component: Option<NodeId>,
    navigator: &'a str,
}

/// One part of a registration object that is still to read.
enum Item {
    Value(Option<NodeId>, Conditions, Seen),
    Property(NodeId, Conditions),
}

pub(super) fn discover(files: &[String], graph: &Graph, report: &mut Report) -> Result<(), Stop> {
    let relevant = Regex::new(
        r"Navigator|\.Screen(?-u:\b)|@react-navigation/|(?-u:\b)screens[[\s\x{FEFF}]--\x{85}]*:",
    )
    .map_err(|error| Stop::Limitation(error.to_string()))?;
    for file in files {
        // A file that only re-exports a factory is read when another file needs it.
        if !relevant.is_match(&read(file).map_err(Stop::Limitation)?) {
            continue;
        }
        let Some(module) = graph.module(file) else {
            continue;
        };
        let platform = ["ios", "android"]
            .into_iter()
            .find(|platform| has_infix(file, &[platform]));
        let scope: Conditions = platform
            .map(|platform| Rc::from(format!("Platform.OS === \"{platform}\"")))
            .into_iter()
            .collect();
        Declarations {
            graph,
            report,
            module,
        }
        .read(&scope);
    }
    Ok(())
}

impl Declarations<'_> {
    fn warn(&self, node: NodeId, message: &str) {
        let module = &self.module;
        self.graph.warn(format!(
            "{}:{} {message}",
            module.source,
            module.tree.line(node)
        ));
    }

    fn read(&mut self, scope: &Conditions) {
        let module = self.module.clone();
        let tree = &module.tree;
        let mut owners = BTreeSet::new();
        for node in tree.preorder(Tree::ROOT) {
            let is_navigator = tree.is(node, Kind::CallExpression)
                && tree
                    .one(node, Field::Expression)
                    .is_some_and(|callee| is_factory(self.graph, &module, callee));
            if !is_navigator {
                continue;
            }
            let owner = tree
                .parent(node)
                .filter(|parent| tree.is(*parent, Kind::VariableDeclaration))
                .and_then(|parent| tree.name(parent))
                .filter(|name| !name.is_empty());
            if let Some(input) = tree.one(node, Field::Arguments) {
                let navigator = owner.map_or_else(
                    || format!("{}#nav@{}", module.source, tree.line(node)),
                    |owner| format!("{}#{owner}", module.source),
                );
                self.config(Some(input), &navigator, scope, 0);
            }
            owners.extend(owner);
        }
        if !owners.is_empty() {
            self.elements(tree, &owners, scope);
        }
    }

    /// Text made of literals and constants of this file.
    fn literal(&self, node: Option<NodeId>, seen: &Seen) -> Option<String> {
        let tree = &self.module.tree;
        let node = tree.unwrap(node)?;
        if seen.contains(&node) {
            return None;
        }
        if let Some(name) = tree.identifier(node) {
            let value = self.module.vars.get(name).copied();
            return self.literal(value, &include(seen, node));
        }
        if !tree.is(node, Kind::TemplateExpression) {
            return tree.string(Some(node)).map(str::to_owned);
        }
        let mut text = head(tree, node);
        for (value, literal) in spans(tree, node) {
            text.push_str(&self.literal(value, seen)?);
            text.push_str(&literal);
        }
        Some(text)
    }

    fn add(&mut self, screen: &Screen<'_>) {
        let path = match &screen.linking {
            Some(linking) => format!("/{}", linking.trim_start_matches('/')),
            None => screen.name.to_owned(),
        };
        let dynamic = path.starts_with([':', '*']) || path.contains("/:") || path.contains("/*");
        let root = self.graph.local_decl(&self.module, screen.component);
        self.report.screen(
            ScreenRef {
                path,
                name: screen.name.to_owned(),
                source: self.module.source.clone(),
                line: Some(self.module.tree.line(screen.node)),
            },
            joined(screen.conditions),
            dynamic,
            root,
            Some(screen.navigator.to_owned()),
        );
    }

    /// The properties that an object can have, with the conditions of its conditional parts.
    fn properties(
        &self,
        input: Option<NodeId>,
        conditions: &Conditions,
    ) -> Vec<(NodeId, Conditions)> {
        let tree = &self.module.tree;
        let mut found = Vec::new();
        let mut open = vec![Item::Value(input, conditions.clone(), Seen::default())];
        while let Some(item) = open.pop() {
            let (value, conditions, seen) = match item {
                Item::Property(property, conditions) => {
                    if tree.name(property).is_some() {
                        found.push((property, conditions));
                    } else {
                        self.warn(property, "Computed registration key could not be resolved");
                    }
                    continue;
                }
                Item::Value(value, conditions, seen) => (value, conditions, seen),
            };
            let Some(node) = tree.unwrap(value) else {
                continue;
            };
            let variable = tree
                .identifier(node)
                .and_then(|name| self.module.vars.get(name))
                .filter(|_| !seen.contains(&node));
            let source = |field| {
                tree.one(node, field)
                    .map_or_else(String::new, |test| tree.source(test))
            };
            if let Some(value) = variable {
                let seen = include(&seen, node);
                open.push(Item::Value(Some(*value), conditions, seen));
            } else if tree.is(node, Kind::ConditionalExpression) {
                let test = source(Field::Condition);
                open.push(Item::Value(
                    tree.one(node, Field::WhenFalse),
                    with(&conditions, not(&test)),
                    seen.clone(),
                ));
                open.push(Item::Value(
                    tree.one(node, Field::WhenTrue),
                    with(&conditions, test),
                    seen,
                ));
            } else if tree.binary_operator(node) == Some(Kind::AmpersandAmpersandToken) {
                let conditions = with(&conditions, source(Field::Left));
                open.push(Item::Value(tree.one(node, Field::Right), conditions, seen));
            } else if tree.is(node, Kind::ObjectLiteralExpression) {
                let properties = tree.many(node, Field::Properties).iter().rev();
                open.extend(properties.map(|property| {
                    if tree.is(*property, Kind::SpreadAssignment) {
                        let spread = tree.one(*property, Field::Expression);
                        Item::Value(spread, conditions.clone(), seen.clone())
                    } else {
                        Item::Property(*property, conditions.clone())
                    }
                }));
            } else {
                self.warn(node, "Registration object could not be resolved statically");
            }
        }
        found
    }

    fn config(
        &mut self,
        input: Option<NodeId>,
        navigator: &str,
        conditions: &Conditions,
        depth: usize,
    ) {
        if depth > MAX_GROUPS {
            self.graph.give_up(Stop::Limitation(TOO_DEEP.to_owned()));
        }
        let module = self.module.clone();
        let tree = &module.tree;
        let value = |property| {
            let initializer = tree.one(property, Field::Initializer);
            initializer.or_else(|| tree.one(property, Field::Name))
        };
        let guarded = |guard: Option<NodeId>, conditions: &Conditions| match guard {
            Some(guard) => with(conditions, tree.source(guard)),
            None => conditions.clone(),
        };
        for (property, conditions) in self.properties(input, conditions) {
            let key = tree.name(property);
            if key == Some("screens") {
                for (screen, conditions) in self.properties(value(property), &conditions) {
                    self.registered(screen, value(screen), navigator, |guard| {
                        guarded(guard, &conditions)
                    });
                }
            } else if key == Some("groups") {
                for (group, conditions) in self.properties(value(property), &conditions) {
                    if self.graph.has_stopped() {
                        return;
                    }
                    let input = tree.one(group, Field::Initializer);
                    let conditions = guarded(tree.member(input, "if"), &conditions);
                    self.config(input, navigator, &conditions, depth + 1);
                }
            }
        }
    }

    fn registered(
        &mut self,
        property: NodeId,
        value: Option<NodeId>,
        navigator: &str,
        conditions: impl Fn(Option<NodeId>) -> Conditions,
    ) {
        let module = self.module.clone();
        let tree = &module.tree;
        let value = tree.unwrap(value);
        let body = match value {
            Some(call) if tree.is(call, Kind::CallExpression) => tree.one(call, Field::Arguments),
            Some(_) | None => value,
        };
        let link = tree.member(body, "linking");
        let none = Seen::default();
        let linking = self
            .literal(link, &none)
            .or_else(|| self.literal(tree.member(link, "path"), &none));
        if let Some(link) = link
            && linking.is_none()
        {
            self.warn(link, "Linking path could not be resolved statically");
        }
        let component = tree.member(body, "screen").or_else(|| {
            value.filter(|value| {
                [
                    Kind::Identifier,
                    Kind::ArrowFunction,
                    Kind::FunctionExpression,
                ]
                .contains(&tree.kind(*value))
            })
        });
        self.add(&Screen {
            node: property,
            name: tree.name(property).unwrap_or_default(),
            linking,
            conditions: &conditions(tree.member(body, "if")),
            component,
            navigator,
        });
    }

    /// `Owner.Screen` elements inside `Owner.Navigator` of a navigator made in this file.
    fn elements(&mut self, tree: &Tree, owners: &BTreeSet<&str>, scope: &Conditions) {
        let mut open: Vec<(NodeId, Option<&str>, Conditions)> =
            vec![(Tree::ROOT, None, scope.clone())];
        while let Some((node, mut owner, conditions)) = open.pop() {
            let source = |field| {
                tree.one(node, field)
                    .map_or_else(String::new, |test| tree.source(test))
            };
            let branch = if tree.is(node, Kind::IfStatement) {
                Some((
                    Field::Expression,
                    Field::ThenStatement,
                    Field::ElseStatement,
                ))
            } else if tree.is(node, Kind::ConditionalExpression) {
                Some((Field::Condition, Field::WhenTrue, Field::WhenFalse))
            } else {
                None
            };
            if let Some((test, when_true, when_false)) = branch {
                let test = source(test);
                open.extend(
                    tree.one(node, when_false)
                        .map(|next| (next, owner, with(&conditions, not(&test)))),
                );
                open.extend(
                    tree.one(node, when_true)
                        .map(|next| (next, owner, with(&conditions, test))),
                );
                continue;
            }
            if tree.binary_operator(node) == Some(Kind::AmpersandAmpersandToken) {
                let conditions = with(&conditions, source(Field::Left));
                open.extend(
                    tree.one(node, Field::Right)
                        .map(|next| (next, owner, conditions)),
                );
                continue;
            }
            if let Some(element) = opening(tree, node)
                && let Some(tag) = tree.one(element, Field::TagName)
            {
                let member = tree.name(tag);
                let object = tree
                    .one(tag, Field::Expression)
                    .and_then(|object| tree.text(object));
                if member == Some("Navigator") {
                    owner = object.filter(|object| owners.contains(object));
                }
                if member == Some("Screen")
                    && let Some(owner) = owner.filter(|owner| object == Some(*owner))
                {
                    self.element(tree, node, element, owner, &conditions);
                }
            }
            let children = tree.children(node).iter().rev();
            open.extend(children.map(|child| (*child, owner, conditions.clone())));
        }
    }

    fn element(
        &mut self,
        tree: &Tree,
        node: NodeId,
        element: NodeId,
        owner: &str,
        conditions: &Conditions,
    ) {
        let name = attribute(tree, element, "name");
        let Some(name) = self.literal(name, &Seen::default()) else {
            self.warn(element, "Dynamic screen name could not be resolved");
            return;
        };
        let component = attribute(tree, element, "component").or_else(|| {
            tree.many(node, Field::Children)
                .iter()
                .filter(|child| tree.is(**child, Kind::JsxExpression))
                .filter_map(|child| tree.one(*child, Field::Expression))
                .find(|child| {
                    tree.unwrap(Some(*child)).is_some_and(|child| {
                        [Kind::ArrowFunction, Kind::FunctionExpression].contains(&tree.kind(child))
                    })
                })
        });
        let navigator = format!("{}#{owner}", self.module.source);
        self.add(&Screen {
            node: element,
            name: &name,
            linking: None,
            conditions,
            component,
            navigator: &navigator,
        });
    }
}

fn include(seen: &Seen, node: NodeId) -> Seen {
    let mut seen = BTreeSet::clone(seen);
    seen.insert(node);
    Rc::new(seen)
}
