//! Route declarations of one source file: TanStack file routes, React Router objects and JSX,
//! and links built from a literal table.
use super::{
    Found, Redirect, Route, RouteRule,
    syntax::{Node, Tree},
    url_path::{self, or_root},
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Router creators that take an array of route objects.
const CREATORS: [&str; 3] = [
    "createBrowserRouter",
    "createHashRouter",
    "createMemoryRouter",
];

struct File<'a> {
    source: &'a str,
    /// Top-level constants.
    constants: BTreeMap<&'a str, Node<'a>>,
    navigate: BTreeSet<&'a str>,
    route_components: BTreeSet<&'a str>,
    /// Route arrays being read, to stop at one that contains itself.
    open: Vec<usize>,
    visited: BTreeSet<usize>,
    found: &'a mut Found,
}

/// What a route's element says about the screen.
enum Element {
    Redirect(String),
    Screen,
}

pub(super) fn read<'a>(
    tree: &'a Tree,
    source: &'a str,
    rules: &[RouteRule],
    registered: bool,
    profile: &Value,
    found: &'a mut Found,
) -> Result<(), String> {
    let mut file = File {
        source,
        constants: BTreeMap::new(),
        navigate: BTreeSet::new(),
        route_components: BTreeSet::new(),
        open: Vec::new(),
        visited: BTreeSet::new(),
        found,
    };
    let mut factories = BTreeSet::new();
    let mut creators = BTreeSet::new();
    for statement in tree.body() {
        if statement.kind() == "ImportDeclaration" {
            let package = statement.child("source").and_then(|s| s.text("value"));
            let package = package.unwrap_or_default();
            for specifier in statement.list("specifiers").into_iter().flatten() {
                let name = |field| specifier.child(field).and_then(|n| n.text("name"));
                let (Some(imported), Some(local)) = (name("imported"), name("local")) else {
                    continue;
                };
                if imported == "Navigate" && ["react-router", "react-router-dom"].contains(&package)
                {
                    file.navigate.insert(local);
                }
                let is_route =
                    |rule: &RouteRule| rule.package == package && rule.symbol == imported;
                if !rules.iter().any(is_route) {
                    continue;
                }
                if CREATORS.contains(&imported) {
                    creators.insert(local);
                } else if imported == "Route" {
                    file.route_components.insert(local);
                } else if !registered {
                    factories.insert(local);
                }
            }
        }
        let declaration = statement.child("declaration").unwrap_or(statement);
        if declaration.text("kind") != Some("const") {
            continue;
        }
        for item in declaration.list("declarations").into_iter().flatten() {
            if let (Some(id), Some(init)) = (item.child("id"), item.child("init"))
                && id.kind() == "Identifier"
                && let Some(name) = id.text("name")
            {
                file.constants.insert(name, init);
            }
        }
    }
    for node in tree.visit() {
        match node.kind() {
            "CallExpression" => {
                let Some(callee) = node.child("callee") else {
                    continue;
                };
                if callee.kind() == "Identifier"
                    && callee.text("name").is_some_and(|n| creators.contains(n))
                {
                    file.route_objects(argument(node), "")?;
                } else if let Some(pattern) = factory_route(node, callee, &factories) {
                    file.route(pattern);
                }
            }
            "JSXElement" if file.is_route(node) => file.jsx_route(node, ""),
            "TemplateLiteral" => file.table_links(node, profile),
            _ => {}
        }
    }
    Ok(())
}

fn argument(call: Node<'_>) -> Option<Node<'_>> {
    call.list("arguments").into_iter().next().flatten()
}

/// `createFileRoute("/path")({ component })`. Without a component the route has no screen.
fn factory_route<'a>(
    call: Node<'a>,
    factory: Node<'a>,
    factories: &BTreeSet<&str>,
) -> Option<&'a str> {
    let name = factory.child("callee")?.text("name")?;
    if factory.kind() != "CallExpression" || !factories.contains(name) {
        return None;
    }
    let pattern = argument(factory)?.text("value")?;
    argument(call)?
        .list("properties")
        .into_iter()
        .flatten()
        .any(|p| p.child("key").and_then(|key| key.text("name")) == Some("component"))
        .then_some(pattern)
}

fn full_path(parent: &str, path: Option<&str>, index: bool) -> String {
    match path {
        _ if index => or_root(parent).to_owned(),
        Some(path) => url_path::join(parent, path),
        None => parent.to_owned(),
    }
}

fn tag(element: Node<'_>) -> Option<&str> {
    element.child("openingElement")?.child("name")?.text("name")
}

/// JSX attributes with their names. Spread attributes are left out.
fn attributes<'a>(element: Node<'a>) -> impl Iterator<Item = (&'a str, Option<Node<'a>>)> {
    let opening = element.child("openingElement");
    let list = opening.map(|o| o.list("attributes")).unwrap_or_default();
    list.into_iter().flatten().filter_map(|attribute| {
        let name = attribute.child("name")?.text("name")?;
        (attribute.kind() == "JSXAttribute").then_some((name, attribute.child("value")))
    })
}

impl<'a> File<'a> {
    fn route(&mut self, pattern: &str) {
        self.found.routes.push(Route {
            pattern: pattern.to_owned(),
            source: self.source.to_owned(),
        });
    }

    fn layout(&mut self, path: &str) {
        let layouts = &mut self.found.layouts;
        layouts.insert(or_root(path).to_owned(), self.source.to_owned());
    }

    fn is_route(&self, element: Node<'_>) -> bool {
        tag(element).is_some_and(|name| self.route_components.contains(name))
    }

    /// Follow constants, type assertions, parentheses and JSX braces to the value itself.
    fn unwrap(&self, node: Option<Node<'a>>) -> Option<Node<'a>> {
        let mut seen = BTreeSet::new();
        let mut current = node?;
        while seen.insert(current.id) {
            current = match current.kind() {
                "Identifier" => {
                    let next = current.text("name").and_then(|n| self.constants.get(n));
                    let Some(next) = next else { break };
                    *next
                }
                "TSAsExpression"
                | "TSSatisfiesExpression"
                | "ParenthesizedExpression"
                | "JSXExpressionContainer" => current.child("expression")?,
                _ => break,
            };
        }
        Some(current)
    }

    fn literal(&self, node: Option<Node<'a>>) -> Option<&'a str> {
        let node = self.unwrap(node)?;
        match node.kind() {
            "Literal" => node.text("value"),
            // A template without expressions is a string as well.
            "TemplateLiteral" if node.list("expressions").is_empty() => {
                node.list("quasis").first().copied()??.cooked()
            }
            _ => None,
        }
    }

    fn is_true(&self, node: Option<Node<'a>>) -> bool {
        self.unwrap(node)
            .is_some_and(|node| node.kind() == "Literal" && node.is("value"))
    }

    fn element(&mut self, node: Option<Node<'a>>, path: &str) -> Element {
        let target = self.unwrap(node).and_then(|element| {
            let name = (element.kind() == "JSXElement").then(|| tag(element))??;
            if !self.navigate.contains(name) {
                return None;
            }
            let (_, to) = attributes(element).find(|(name, _)| *name == "to")?;
            url_path::redirect(self.literal(to)?, or_root(path))
        });
        target.map_or(Element::Screen, Element::Redirect)
    }

    fn redirect(&mut self, path: &str, to: String) {
        let source = self.source.to_owned();
        let redirects = &mut self.found.redirects;
        redirects.insert(or_root(path).to_owned(), Redirect { to, source });
    }

    fn route_objects(&mut self, node: Option<Node<'a>>, parent: &str) -> Result<(), String> {
        let Some(array) = self.unwrap(node).filter(|n| n.kind() == "ArrayExpression") else {
            return Ok(());
        };
        if self.open.contains(&array.id) {
            return Err(format!("{}: a route contains itself", self.source));
        }
        self.open.push(array.id);
        for item in array.list("elements") {
            if let Some(object) = self.unwrap(item)
                && object.kind() == "ObjectExpression"
            {
                self.route_object(object, parent)?;
            }
        }
        self.open.pop();
        Ok(())
    }

    fn route_object(&mut self, object: Node<'a>, parent: &str) -> Result<(), String> {
        let mut path = None;
        let mut index = false;
        let mut children = None;
        let mut element = None;
        let mut renders = false;
        for property in object.list("properties").into_iter().flatten() {
            if property.kind() != "Property" || property.is("computed") {
                continue;
            }
            let value = property.child("value");
            match property.child("key").and_then(|key| key.text("name")) {
                Some("path") => path = self.literal(value),
                Some("index") => index = self.is_true(value),
                Some("children") => children = value,
                Some("element") => {
                    element = value;
                    renders = true;
                }
                Some("Component" | "lazy") => renders = true,
                Some(_) | None => {}
            }
        }
        let full = full_path(parent, path, index);
        let list = self
            .unwrap(children)
            .filter(|n| n.kind() == "ArrayExpression");
        let has_children = list.is_some_and(|list| !list.list("elements").is_empty());
        if has_children {
            self.route_objects(list, &full)?;
        } else if children.is_some() && list.is_none() {
            // Children defined elsewhere: their routes cannot be read here.
            self.found.unresolved.insert(format!("{full}/*"));
        }
        if let Element::Redirect(to) = self.element(element, &full) {
            self.redirect(&full, to);
            return Ok(());
        }
        // A route with children renders them; without an element or index it is only a group.
        if children.is_some() && !renders && !index {
            self.layout(&full);
        }
        // A rendering parent whose children cannot be read still shows its own screen.
        if index || (path.is_some() && (children.is_none() || (!has_children && renders))) {
            self.route(or_root(&full));
        }
        Ok(())
    }

    fn jsx_route(&mut self, route: Node<'a>, parent: &str) {
        if !self.visited.insert(route.id) {
            return;
        }
        let mut path = None;
        let mut index = false;
        let mut element = None;
        for (name, value) in attributes(route) {
            match name {
                "element" => element = value,
                "path" => path = self.literal(value),
                "index" => index = value.is_none() || self.is_true(value),
                _ => {}
            }
        }
        let full = full_path(parent, path, index);
        let children: Vec<_> = route
            .list("children")
            .into_iter()
            .flatten()
            .filter(|child| child.kind() == "JSXElement" && self.is_route(*child))
            .collect();
        for child in &children {
            self.jsx_route(*child, &full);
        }
        if let Element::Redirect(to) = self.element(element, &full) {
            self.redirect(&full, to);
            return;
        }
        if !children.is_empty() && element.is_none() && !index {
            self.layout(&full);
        }
        if index || (path.is_some() && children.is_empty()) {
            self.route(or_root(&full));
        }
    }

    /// `/prefix/${id}/${tabs[tab]}` names one URL for each value of the literal table `tabs`.
    fn table_links(&mut self, template: Node<'a>, profile: &Value) {
        let quasis: Vec<_> = template
            .list("quasis")
            .into_iter()
            .map(|part| part?.cooked())
            .collect();
        let expressions = template.list("expressions");
        let (Some(Some(first)), Some(Some(""))) = (quasis.first(), quasis.last()) else {
            return;
        };
        let Some((Some(last), before)) = expressions.split_last() else {
            return;
        };
        if !first.starts_with('/') || last.kind() != "MemberExpression" || !last.is("computed") {
            return;
        }
        let mut prefix = (*first).to_owned();
        for (expression, text) in before.iter().zip(&quasis[1..]) {
            let Some(expression) = expression else { return };
            let name = if expression.kind() == "Identifier" {
                expression.text("name")
            } else if expression.child("callee").and_then(|c| c.text("name"))
                == Some("encodeURIComponent")
            {
                argument(*expression).and_then(|a| a.text("name"))
            } else {
                None
            };
            let value = name.and_then(|name| url_path::parameter(profile, name));
            let (Some(value), Some(text)) = (value, text) else {
                return;
            };
            prefix.push_str(&value);
            prefix.push_str(text);
        }
        for tail in self.literal_table(last.child("object")) {
            let plain = |b: u8| b.is_ascii_alphanumeric() || b"_/-".contains(&b);
            if tail.starts_with('/') || !tail.bytes().all(plain) {
                continue;
            }
            let url = format!("{prefix}{tail}");
            let source = self.source.to_owned();
            let candidates = &mut self.found.candidates;
            match candidates.iter_mut().find(|(known, _)| *known == url) {
                Some(known) => known.1 = source,
                None => candidates.push((url, source)),
            }
        }
    }

    /// The values of an object whose properties are all string literals.
    fn literal_table(&self, node: Option<Node<'a>>) -> Vec<&'a str> {
        let Some(table) = self.unwrap(node).filter(|n| n.kind() == "ObjectExpression") else {
            return Vec::new();
        };
        let value = |property: Option<Node<'a>>| {
            let property = property?;
            let value = property.child("value")?;
            (property.kind() == "Property" && !property.is("computed") && value.kind() == "Literal")
                .then(|| value.text("value"))?
        };
        let values: Option<Vec<_>> = table.list("properties").into_iter().map(value).collect();
        values.unwrap_or_default()
    }
}
