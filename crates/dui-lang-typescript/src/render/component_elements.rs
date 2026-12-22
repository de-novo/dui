//! Renders an element whose tag names an intrinsic, a project component or a package export.

use super::{
    Context,
    external_exports::external_wrapper,
    syntax_values::{attr, tag},
};
use crate::{
    style,
    symbols::{literal, symbol},
    syntax::{children, field, first, unwrap_expr},
};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

/// Flush the attributes before a spread as one ordered object source. JSX props apply
/// left-to-right, while the trailing `props` map is only the unordered tail after the last spread.
fn flush_ordered_props(props: &mut BTreeMap<String, m::Expr>, sources: &mut Vec<m::Expr>) {
    if !props.is_empty() {
        sources.push(m::Expr::Object {
            properties: std::mem::take(props),
        });
    }
}

impl Context<'_> {
    pub(super) fn component(&self, name: &str) -> Option<String> {
        if let Some((file, export)) = symbol(self.files, self.file, name) {
            let id = format!("{}#{export}", file.path);
            if self.signatures.contains_key(&id) {
                return Some(id);
            }
        }
        let dynamic = super::super::query_views::dynamic_bindings(self.file);
        let (module, export) = dynamic.get(name)?;
        let file = self.files.get(module)?;
        let id = format!("{}#{export}", file.path);
        self.signatures.contains_key(&id).then_some(id)
    }

    pub(super) fn named_element(&mut self, n: Ast<'_>, id: String, name: &str) -> m::Node {
        let open = tag(n);
        let resolved_name =
            if name.starts_with(char::is_uppercase) && self.component(name).is_none() {
                self.constants
                    .get(name)
                    .and_then(|value| value.as_str())
                    .unwrap_or(name)
            } else {
                name
            };
        let resolved_name = resolved_name.to_owned();
        let name = resolved_name.as_str();
        let component = self.component(name);
        let binding = self.file.bindings.get(name);
        // This primitive's public default host is a button. Its render override replaces that
        // host; keep a polymorphic or unknown override explicit instead of assigning it a tag.
        if binding
            .is_some_and(|(module, symbol)| module == "@base-ui/react/button" && symbol == "Button")
        {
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
                    let Some(slot) = self.slots.iter().find(|s| s.name == wanted) else {
                        return self.placeholder(n, id, "Unknown primitive render override");
                    };
                    render = Some(m::Expr::Slot {
                        slot: slot.id.clone(),
                        path: vec!["render".into()],
                    });
                }
            }
            if let Some(on) = render {
                return m::Node::Branch(m::Branch {
                    on,
                    arms: vec![
                        m::Arm {
                            when: m::Match::Truthy(true),
                            children: vec![self.placeholder(
                                n,
                                format!("{id}.0.0"),
                                "Polymorphic control render override",
                            )],
                        },
                        m::Arm {
                            when: m::Match::Otherwise,
                            children: vec![self.named_element(n, format!("{id}.1.0"), "button")],
                        },
                    ],
                    id,
                    location: self.file.loc(n),
                });
            }
            return self.named_element(n, id, "button");
        }
        let router = binding
            .filter(|(module, _)| matches!(module.as_str(), "react-router" | "react-router-dom"))
            .map(|(_, symbol)| symbol.as_str());
        let location = self.file.loc(n);
        if router == Some("Route")
            && let Some(route) = attr(self.file, open, "path")
                .and_then(|n| literal(self.file, n))
                .and_then(|v| v.as_str().map(str::to_owned))
                .filter(|s| s.starts_with('/'))
            && let Some(target) = attr(self.file, open, "element")
                .and_then(|v| self.file.name(tag(unwrap_expr(v)), "name"))
            && let Some(component) = self.component(target)
        {
            if self
                .model
                .screens
                .iter()
                .any(|s| s.route.as_ref() == Some(&route))
            {
                self.model.diagnostics.push(m::Diagnostic {
                    code: "duplicate-route".into(),
                    message: route,
                    location: Some(location.clone()),
                })
            } else {
                self.model.screens.push(m::Screen {
                    route_template: None,
                    id: format!("route:{route}"),
                    name: target.into(),
                    route: Some(route),
                    component,
                    layout_chain: Vec::new(),
                    origin: m::Origin::Syntax,
                    location: location.clone(),
                });
            }
        } else if router == Some("Route") {
            self.model.diagnostics.push(m::Diagnostic {
                code: "unresolved-route".into(),
                message: "Route requires a literal absolute path and a statically resolved element component".into(),
                location: Some(location.clone()),
            });
        }
        if binding.is_some_and(|(module, export)| {
            module == "react" && matches!(export.as_str(), "Suspense" | "Fragment")
        }) {
            return m::Node::Fragment(m::Fragment {
                provides: None,
                children: self.child_nodes(n, &id),
                id,
                location,
            });
        }
        let next_link =
            binding.is_some_and(|(module, symbol)| module == "next/link" && symbol == "default");
        if name == "a" || next_link || matches!(router, Some("Link" | "NavLink")) {
            let key = if name == "a" || next_link {
                "href"
            } else {
                "to"
            };
            if let Some(v) = attr(self.file, open, key) {
                let expr = self.expr(v);
                let to = if let m::Expr::Literal { value } = &expr
                    && let Some(route) = value
                        .as_str()
                        .filter(|s| s.starts_with('/') && !s.starts_with("//"))
                {
                    m::EdgeTarget::Route {
                        route: route.into(),
                    }
                } else {
                    m::EdgeTarget::Opaque { expr }
                };
                self.model.edges.push(m::Edge {
                    id: format!("{id}:link"),
                    from: id.clone(),
                    kind: m::EdgeKind::Link,
                    to,
                    origin: m::Origin::Syntax,
                    location: location.clone(),
                });
            }
        }
        if let Some(table_name) = name.strip_suffix(".FlexRender")
            && !table_name.is_empty()
            && table_name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
            && let Some(table_expr) = self.named_read(table_name)
        {
            let render_value = attr(self.file, open, "cell")
                .map(|node| ("cell", node))
                .or_else(|| attr(self.file, open, "header").map(|node| ("header", node)));
            if let Some((kind, value_node)) = render_value {
                let value = self.expr(value_node);
                let template_key = if kind == "cell" {
                    "cellNode"
                } else {
                    "headerNode"
                };
                let callee = Self::append_static_key(value.clone(), template_key.into());
                let mut argument = BTreeMap::new();
                argument.insert(kind.into(), value.clone());
                if kind == "cell" {
                    argument.insert("row".into(), Self::append_static_key(value, "row".into()));
                }
                argument.insert("table".into(), table_expr);
                return m::Node::Invoke(m::Invoke {
                    id,
                    callee,
                    arguments: vec![m::Expr::Object {
                        properties: argument,
                    }],
                    location,
                });
            }
            return self.placeholder(n, id, "Missing table render input");
        }
        let forwards_slot = name.ends_with(".Provider");
        if forwards_slot || self.is_react_context(name) {
            let context_name = name.strip_suffix(".Provider").unwrap_or(name);
            let provides = self
                .is_react_context(context_name)
                .then(|| super::super::provider::identity(self.files, self.file, context_name))
                .flatten()
                .map(|context| {
                    let mut value = m::Expr::Opaque {
                        text: "provider value".into(),
                        reads: vec![],
                    };
                    for attribute in children(open) {
                        if attribute.kind() == "jsx_expression" {
                            value = m::Expr::Opaque {
                                text: self.file.text(attribute).into(),
                                reads: vec![],
                            };
                        } else if attribute.kind() == "jsx_attribute"
                            && first(attribute).is_some_and(|k| self.file.text(k) == "value")
                            && let Some(node) = children(attribute).get(1).copied()
                        {
                            value = self.expr(if node.kind() == "jsx_expression" {
                                first(node).unwrap_or(node)
                            } else {
                                node
                            });
                        }
                    }
                    m::ProvidedValue { context, value }
                });
            let mut children = self.child_nodes(n, &id);
            if forwards_slot
                && children.is_empty()
                && let Some(slot) = self
                    .slots
                    .iter()
                    .find(|slot| slot.kind == m::SlotKind::Prop && slot.name == "children")
            {
                children.push(m::Node::Outlet(m::Outlet {
                    id: format!("{id}.children"),
                    slot: slot.id.clone(),
                    location: location.clone(),
                }));
            }
            return m::Node::Fragment(m::Fragment {
                provides,
                children,
                id,
                location,
            });
        }
        let shadowed = self.named_read(name).is_some();
        let compiler_external = if component.is_none() && !shadowed {
            field(open, "name")
                .map(|node| node.start_byte() as u32)
                .and_then(|start| self.file.compiler_jsx_symbols.get(&start))
                .map(|resolved| (resolved.module.clone(), resolved.symbol.clone()))
        } else {
            None
        };
        let alias = if component.is_none()
            && name.starts_with(char::is_uppercase)
            && !shadowed
            && binding.is_none_or(|(module, _)| self.files.contains_key(module))
        {
            external_wrapper(self.files, self.file, name, 0).filter(|(_, export)| export != "*")
        } else {
            None
        };
        let resolved_external = if component.is_some() || shadowed {
            None
        } else if let Some((module, symbol)) = compiler_external {
            Some((module, symbol, m::Origin::Compiler))
        } else {
            binding
                .filter(|(module, _)| {
                    !module.starts_with('.')
                        && !module.starts_with('/')
                        && !module.starts_with("@/")
                        && !self.files.contains_key(module)
                })
                .map(|(module, export)| (module.clone(), export.clone(), m::Origin::Syntax))
                .or_else(|| {
                    alias
                        .as_ref()
                        .map(|(module, export)| (module.clone(), export.clone(), m::Origin::Syntax))
                })
        };
        let route_outlet_match = resolved_external
            .as_ref()
            .and_then(|(module, symbol, origin)| {
                crate::route_outlets::match_default(module, symbol)
                    .map(|rule| (rule, module.clone(), symbol.clone(), *origin))
            });
        let mut el = m::Element {
            prop_sources: vec![],
            id: id.clone(),
            tag: if route_outlet_match.is_some() {
                name.into()
            } else {
                alias
                    .as_ref()
                    .map_or_else(|| name.into(), |(_, export)| export.clone())
            },
            role: route_outlet_match
                .as_ref()
                .map(|_| m::ElementRole::RouteOutlet),
            role_provenance: route_outlet_match
                .as_ref()
                .map(|(rule, module, symbol, origin)| {
                    Box::new(m::ElementRoleProvenance {
                        origin: *origin,
                        rule: Some(rule.id.clone()),
                        module: Some(module.clone()),
                        symbol: Some(symbol.clone()),
                    })
                }),
            module: route_outlet_match
                .as_ref()
                .map(|(_, module, _, _)| module.clone())
                .or_else(|| alias.map(|(module, _)| module))
                .or_else(|| {
                    binding
                        .filter(|(module, _)| {
                            !module.starts_with('.') && !self.files.contains_key(module)
                        })
                        .map(|(module, _)| module.clone())
                }),
            package: None,
            props: BTreeMap::new(),
            class_evidence: None,
            style: vec![],
            unresolved_style: vec![],
            unmodeled_style: vec![],
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            children: vec![],
            shadow_root: None,
            location: location.clone(),
        };
        let package_callee = if el.role != Some(m::ElementRole::RouteOutlet)
            && name.starts_with(char::is_uppercase)
            && component.is_none()
            && !name.contains('.')
        {
            field(open, "name")
                .filter(|name_node| name_node.kind() == "identifier")
                .and_then(|name_node| {
                    symbol(self.files, self.file, name).and_then(|(target, _)| {
                        (target.path.contains("node_modules/")
                            && matches!(target.path.rsplit('.').next(), Some("mjs" | "js")))
                        .then(|| self.pure_expression_lazy(name_node))
                        .flatten()
                    })
                })
        } else {
            None
        };
        if name.starts_with(char::is_uppercase)
            && component.is_none()
            && el.module.is_none()
            && package_callee.is_none()
        {
            return self.placeholder(n, id, "Unresolved component");
        }
        let mut prop_sources = Vec::new();
        for attribute in open.children_by_field_name("attribute", &mut open.walk()) {
            if attribute.kind() != "jsx_attribute" {
                let spread = first(attribute).filter(|n| n.kind() == "spread_element");
                let object = spread
                    .and_then(first)
                    .and_then(|value| self.static_value(value))
                    .and_then(|value| value.as_object().cloned());
                if let Some(object) = object {
                    for key in object.keys() {
                        if let Some(target) = &component
                            && !self.signatures[target].iter().any(|s| {
                                s.kind == m::SlotKind::Prop
                                    && (s.name == *key || s.name.starts_with("..."))
                            })
                        {
                            if self.ignores_declared_prop(target, key) {
                                continue;
                            }
                            return self.placeholder(n, id, "Unsupported component prop");
                        }
                    }
                    flush_ordered_props(&mut el.props, &mut prop_sources);
                    prop_sources.push(m::Expr::Literal {
                        value: serde_json::Value::Object(object),
                    });
                    continue;
                }
                if let Some(value) = spread
                    .and_then(first)
                    .filter(|value| value.kind() == "identifier")
                {
                    let wanted = format!("...{}", self.file.text(value));
                    if let Some(slot) = self.slots.iter().find(|s| s.name == wanted) {
                        flush_ordered_props(&mut el.props, &mut prop_sources);
                        let base = m::Expr::Slot {
                            slot: slot.id.clone(),
                            path: vec![],
                        };
                        let child = self
                            .slots
                            .iter()
                            .find(|s| s.name == "children" && s.location == slot.location)
                            .filter(|_| {
                                component.as_ref().is_none_or(|target| {
                                    self.signatures[target].iter().any(|prop| {
                                        prop.kind == m::SlotKind::Prop
                                            && (prop.name == "children"
                                                || prop.name.starts_with("..."))
                                    })
                                })
                            })
                            .map(|child| {
                                (
                                    "children".to_owned(),
                                    m::Expr::Slot {
                                        slot: child.id.clone(),
                                        path: vec![],
                                    },
                                )
                            });
                        prop_sources.push(if let Some((key, value)) = child {
                            m::Expr::Record {
                                base: Some(Box::new(base)),
                                fields: BTreeMap::from([(key, value)]),
                            }
                        } else {
                            base
                        });
                        continue;
                    }
                    if Some(self.file.text(value)) == self.props_object {
                        let mut fields = BTreeMap::new();
                        for slot in self
                            .slots
                            .iter()
                            .filter(|slot| slot.kind == m::SlotKind::Prop)
                        {
                            let accepted = component.as_ref().is_none_or(|target| {
                                self.signatures[target].iter().any(|target_slot| {
                                    target_slot.kind == m::SlotKind::Prop
                                        && (*target_slot.name == *slot.name
                                            || target_slot.name.starts_with("..."))
                                })
                            });
                            if accepted {
                                fields.insert(
                                    slot.name.clone(),
                                    m::Expr::Slot {
                                        slot: slot.id.clone(),
                                        path: vec![],
                                    },
                                );
                            }
                        }
                        flush_ordered_props(&mut el.props, &mut prop_sources);
                        prop_sources.push(m::Expr::Object {
                            properties: fields.into_iter().collect(),
                        });
                        continue;
                    }
                }
                if let Some(target) = component.as_deref()
                    && let Some(props) = spread
                        .and_then(first)
                        .and_then(|usage| self.forwarded_record(usage, target))
                {
                    flush_ordered_props(&mut el.props, &mut prop_sources);
                    prop_sources.push(m::Expr::Object { properties: props });
                    continue;
                }
                // Closed arms contribute only their own keys, in source order. An unknown arm
                // stays an unresolved record. A same-block const of that shape is included.
                // Authored children are collected after attributes.
                if let Some(target) = component.as_deref()
                    && let Some(usage) = spread.and_then(first)
                    && let Some(outcome) = self.conditional_object_spread(usage, target)
                {
                    match outcome {
                        Ok(expr) => {
                            flush_ordered_props(&mut el.props, &mut prop_sources);
                            prop_sources.push(expr);
                            continue;
                        }
                        Err(()) => return self.placeholder(n, id, "Unsupported component prop"),
                    }
                }
                // A known slot can supply an object without the object keys being known at
                // extraction. Keep the position of the spread relative to named attributes.
                if component.is_some()
                    && let Some(usage) = spread.and_then(first).filter(|n| n.kind() == "identifier")
                    && let Some(slot) = self.slots.iter().find(|s| {
                        s.name == self.file.text(usage) && s.kind == m::SlotKind::External
                    })
                {
                    flush_ordered_props(&mut el.props, &mut prop_sources);
                    prop_sources.push(m::Expr::Slot {
                        slot: slot.id.clone(),
                        path: Vec::new(),
                    });
                    continue;
                }
                // JSX body children override any children key in the spread. External
                // component implementations stay opaque, but their authored subtree is
                // still model evidence, just as it is for known attributes on this tag.
                if el.module.is_some()
                    && n.kind() == "jsx_element"
                    && children(n).iter().any(|c| {
                        matches!(
                            c.kind(),
                            "jsx_element" | "jsx_self_closing_element" | "jsx_expression"
                        ) || c.kind() == "jsx_text" && !self.file.text(*c).trim().is_empty()
                    })
                {
                    self.model.diagnostics.push(m::Diagnostic {
                        code: "unresolved-external-props".into(),
                        message: self.file.text(attribute).into(),
                        location: Some(self.file.loc(attribute)),
                    });
                    continue;
                }
                if component.is_none()
                    && let Some(usage) = spread.and_then(first)
                    && let Some(expr) = self.conditional_spread_expr(usage)
                {
                    flush_ordered_props(&mut el.props, &mut prop_sources);
                    prop_sources.push(expr);
                    continue;
                }
                if component.is_none()
                    && let Some(usage) = spread.and_then(first)
                    && let Some(fields) = self.typed_spread_fields(usage)
                {
                    flush_ordered_props(&mut el.props, &mut prop_sources);
                    prop_sources.push(m::Expr::Object {
                        properties: fields.into_iter().collect(),
                    });
                    continue;
                }
                return self.placeholder(n, id, "Unsupported spread attributes");
            }
            let parts = children(attribute);
            let Some(k) = parts.first() else { continue };
            let key = self.file.text(*k);
            // React keys identify list instances; they are metadata rather than component inputs.
            if key == "key" {
                continue;
            }
            if let Some(target) = &component
                && !self.signatures[target].iter().any(|s| {
                    s.kind == m::SlotKind::Prop && (s.name == key || s.name.starts_with("..."))
                })
            {
                if self.ignores_declared_prop(target, key) {
                    continue;
                }
                return self.placeholder(n, id, "Unsupported component prop");
            }
            if key == "className"
                && let Some(value) = parts.get(1)
            {
                el.props.insert(key.into(), self.class_input(*value));
                if component.is_some() {
                    continue;
                }
            }
            if component.is_none() && matches!(key, "className" | "style") {
                if key == "className"
                    && let Some(value) = parts.get(1)
                    && self.modules.apply(self.file, *value, &mut el)
                {
                    continue;
                }
                if key == "style"
                    && let Some(value) = parts.get(1)
                {
                    el.props.insert(key.into(), self.expr(unwrap_expr(*value)));
                }
                style::attribute(self.file, attribute, self.stylesheet_needs_build, &mut el);
                continue;
            }
            let expr = parts
                .get(1)
                .map(|value| {
                    let value = unwrap_expr(*value);
                    if component.is_some() && !key.starts_with("on") {
                        if let Some(input) =
                            self.jsx_prop_template(value, format!("{id}.prop.{key}"))
                        {
                            return input;
                        }
                        if let Some(input) = self.callback_input(value, &format!("{id}.prop.{key}"))
                        {
                            return input;
                        }
                    }
                    self.expr(value)
                })
                .unwrap_or(m::Expr::Literal { value: true.into() });
            el.props.insert(key.into(), expr);
        }
        let class_text = attr(self.file, open, "className").map_or_else(
            || Some(String::new()),
            |value| match self.expr(value) {
                m::Expr::Literal { value } => value.as_str().map(str::to_owned),
                _ => None,
            },
        );
        if name.starts_with(char::is_lowercase) {
            let sheets: Vec<&style::built::Sheet<'_>> = if let Some(sheet) = self.built {
                vec![sheet]
            } else {
                self.sources.iter().collect()
            };
            for sheet in &sheets {
                sheet.apply_classes(
                    self.file,
                    open,
                    &mut el,
                    class_text.as_deref(),
                    self.model.built_css_cascade.as_mut(),
                );
            }
            self.mark_stylesheet_needs_build(&mut el);
            if class_text.is_some()
                && let Some(attribute) = attr(self.file, open, "className")
                && !attribute.is_error()
            {
                let source = self.file.loc(attribute.parent().unwrap_or(attribute));
                el.unresolved_style.retain(|item| {
                    !(item.syntax == m::StyleSyntax::Class && item.location == source)
                });
            }
        }
        // Inline declarations have higher precedence regardless of JSX attribute order.
        el.style
            .sort_by_key(|decl| decl.from.syntax == m::StyleSyntax::Inline);
        let authored_children = self.child_nodes(n, &id);
        el.children = authored_children;
        if let Some(callee) = package_callee {
            if !prop_sources.is_empty() {
                return self.placeholder(n, id, "Unsupported package component prop spread");
            }
            let mut properties = el.props;
            let children = el.children;
            if !children.is_empty() {
                let value = if children.len() == 1 {
                    let mut children = children;
                    m::Expr::NodeValue {
                        node: Box::new(children.remove(0)),
                    }
                } else {
                    m::Expr::Array {
                        items: children
                            .into_iter()
                            .map(|child| m::Expr::NodeValue {
                                node: Box::new(child),
                            })
                            .collect(),
                    }
                };
                properties.insert("children".into(), value);
            }
            return m::Node::Invoke(m::Invoke {
                id,
                callee,
                arguments: vec![m::Expr::Object { properties }],
                location,
            });
        }
        if let Some(component) = component {
            m::Node::Instance(m::Instance {
                prop_sources,
                id,
                component,
                props: el.props,
                children: el.children,
                location,
            })
        } else {
            el.prop_sources = prop_sources;
            let resolved_external = resolved_external
                .as_ref()
                .map(|(module, symbol, _)| (module.as_str(), symbol.as_str()));
            self.component_state_node(open, &el, resolved_external)
                .unwrap_or(m::Node::Element(el))
        }
    }
}
