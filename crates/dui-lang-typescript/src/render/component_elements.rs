//! Renders an element whose tag names an intrinsic, a project component or a package export.

use super::{
    Context,
    nodes::truthy_branch,
    syntax_values::{attr, tag},
    table_templates::flex_render_table,
};
use crate::{
    query_views,
    symbols::symbol,
    syntax::{children, first},
};
use dui_core::source_model as m;
use tree_sitter::Node as Ast;

impl Context<'_> {
    pub(super) fn component(&self, name: &str) -> Option<String> {
        if let Some((file, export)) = symbol(self.files, self.file, name) {
            let id = format!("{}#{export}", file.path);
            if self.signatures.contains_key(&id) {
                return Some(id);
            }
        }
        let dynamic = query_views::dynamic_bindings(self.file);
        let (module, export) = dynamic.get(name)?;
        let file = self.files.get(module)?;
        let id = format!("{}#{export}", file.path);
        self.signatures.contains_key(&id).then_some(id)
    }

    /// The tag a name stands for: a constant string where the name is no component.
    fn constant_tag(&self, name: &str) -> String {
        if name.starts_with(char::is_uppercase) && self.component(name).is_none() {
            self.constants
                .get(name)
                .and_then(|value| value.as_str())
                .unwrap_or(name)
        } else {
            name
        }
        .to_owned()
    }

    pub(super) fn named_element(&mut self, n: Ast<'_>, id: String, name: &str) -> m::Node {
        let open = tag(n);
        let file = self.file;
        let name = self.constant_tag(name);
        let name = name.as_str();
        let (module, export) = file
            .bindings
            .get(name)
            .map_or(("", ""), |(module, export)| (module, export));
        if module == "@base-ui/react/button" && export == "Button" {
            return self.primitive_button(n, open, id);
        }
        let location = file.loc(n);
        let router = matches!(module, "react-router" | "react-router-dom");
        if router && export == "Route" {
            self.record_route(open, &location);
        }
        if module == "react" && matches!(export, "Suspense" | "Fragment") {
            return m::Node::Fragment(m::Fragment {
                provides: None,
                children: self.child_nodes(n, &id),
                id,
                location,
            });
        }
        if name == "a" || module == "next/link" && export == "default" {
            self.record_link(open, "href", &id, &location);
        } else if router && matches!(export, "Link" | "NavLink") {
            self.record_link(open, "to", &id, &location);
        }
        if let Some(table) = flex_render_table(name)
            && let Some(table) = self.named_read(table)
        {
            return self.flex_render_element(n, open, table, id);
        }
        if name.ends_with(".Provider") || self.is_react_context(name) {
            return self.context_provider(n, open, name, id);
        }
        self.host_element(n, open, name, id)
    }

    /// This primitive's public default host is a button. Its render override replaces that
    /// host; keep a polymorphic or unknown override explicit instead of assigning it a tag.
    fn primitive_button(&mut self, n: Ast<'_>, open: Ast<'_>, id: String) -> m::Node {
        match self.render_override(open) {
            Err(reason) => self.placeholder(n, id, reason),
            Ok(None) => self.named_element(n, id, "button"),
            Ok(Some(on)) => {
                let overridden = self.placeholder(
                    n,
                    format!("{id}.0.0"),
                    "Polymorphic control render override",
                );
                let button = self.named_element(n, format!("{id}.1.0"), "button");
                truthy_branch(id, self.file.loc(n), on, vec![overridden], vec![button])
            }
        }
    }

    /// The last `render` attribute, or the one a spread of rest props may carry.
    fn render_override(&self, open: Ast<'_>) -> Result<Option<m::Expr>, &'static str> {
        let mut render = None;
        for attribute in open.children_by_field_name("attribute", &mut open.walk()) {
            if attribute.kind() == "jsx_attribute" {
                if first(attribute).is_some_and(|v| self.file.text(v) == "render") {
                    render = Some(
                        children(attribute)
                            .get(1)
                            .map(|v| self.expr(*v))
                            .unwrap_or(m::Expr::Literal { value: true.into() }),
                    );
                }
            } else if let Some(value) = first(attribute)
                .filter(|n| n.kind() == "spread_element")
                .and_then(first)
            {
                let wanted = format!("...{}", self.file.text(value));
                let slot = self
                    .slots
                    .iter()
                    .find(|s| s.name == wanted)
                    .ok_or("Unknown primitive render override")?;
                render = Some(m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec!["render".into()],
                });
            }
        }
        Ok(render)
    }

    /// An intrinsic element, a component instance or a call of a package component.
    fn host_element(&mut self, n: Ast<'_>, open: Ast<'_>, name: &str, id: String) -> m::Node {
        let location = self.file.loc(n);
        let component = self.component(name);
        let external = self.external_tag(open, name, component.as_deref());
        let mut el = self.tagged_element(name, &external, id.clone(), location.clone());
        let package_component = if component.is_none() && !external.is_route_outlet() {
            self.package_component(open, name)
        } else {
            None
        };
        if name.starts_with(char::is_uppercase)
            && component.is_none()
            && el.module.is_none()
            && package_component.is_none()
        {
            return self.placeholder(n, id, "Unresolved component");
        }
        let prop_sources = match self.attributes(n, open, component.as_deref(), &mut el) {
            Ok(sources) => sources,
            Err(reason) => return self.placeholder(n, id, reason),
        };
        self.apply_authored_classes(open, name, &mut el);
        // Inline declarations have higher precedence regardless of JSX attribute order.
        el.style
            .sort_by_key(|decl| decl.from.syntax == m::StyleSyntax::Inline);
        el.children = self.child_nodes(n, &id);
        if let Some(callee) = package_component {
            if !prop_sources.is_empty() {
                return self.placeholder(n, id, "Unsupported package component prop spread");
            }
            return package_call(el, callee);
        }
        if let Some(component) = component {
            return m::Node::Instance(m::Instance {
                prop_sources,
                id,
                component,
                props: el.props,
                children: el.children,
                location,
            });
        }
        el.prop_sources = prop_sources;
        let export = external
            .export
            .as_ref()
            .map(|export| (export.module.as_str(), export.symbol.as_str()));
        self.component_state_node(open, &el, export)
            .unwrap_or(m::Node::Element(el))
    }

    /// Stylesheet rules for the classes an intrinsic element is written with.
    fn apply_authored_classes(&mut self, open: Ast<'_>, name: &str, el: &mut m::Element) {
        let attribute = attr(self.file, open, "className");
        let classes = match attribute.map(|value| self.expr(value)) {
            None => Some(String::new()),
            Some(m::Expr::Literal { value }) => value.as_str().map(str::to_owned),
            Some(_) => None,
        };
        if !name.starts_with(char::is_lowercase) {
            return;
        }
        self.apply_sheet_classes(open, el, classes.as_deref());
        if classes.is_some()
            && let Some(attribute) = attribute.filter(|attribute| !attribute.is_error())
        {
            let source = self.file.loc(attribute.parent().unwrap_or(attribute));
            el.unresolved_style
                .retain(|item| !(item.syntax == m::StyleSyntax::Class && item.location == source));
        }
    }
}

/// Calls `callee` with the props and children of `el`.
fn package_call(el: m::Element, callee: m::Expr) -> m::Node {
    let mut properties = el.props;
    let mut children: Vec<_> = el
        .children
        .into_iter()
        .map(|child| m::Expr::NodeValue {
            node: Box::new(child),
        })
        .collect();
    if children.len() > 1 {
        properties.insert("children".into(), m::Expr::Array { items: children });
    } else if let Some(child) = children.pop() {
        properties.insert("children".into(), child);
    }
    m::Node::Invoke(m::Invoke {
        id: el.id,
        callee,
        arguments: vec![m::Expr::Object { properties }],
        location: el.location,
    })
}
