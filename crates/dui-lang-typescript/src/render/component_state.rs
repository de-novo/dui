//! Renders the parts of headless components whose state is modelled.

use super::Context;
use crate::{
    registry_package::{ComponentStateRule, component_state_rules},
    syntax::{children, first},
};
use dui_core::source_model as m;
use std::collections::BTreeMap;
use tree_sitter::Node as Ast;

/// The presence role a component-state rule assigns to an export of its module. A namespace
/// prefix (`{symbol}.`) is required when the rule targets a namespaced export and is stripped
/// before looking up the part name.
fn component_state_part<'a>(rule: &'a ComponentStateRule, export: &str) -> Option<&'a str> {
    let part = match &rule.symbol {
        Some(symbol) => export
            .strip_prefix(symbol.as_str())
            .and_then(|rest| rest.strip_prefix('.'))?,
        None => export,
    };
    rule.parts
        .iter()
        .find(|(_, exports)| exports.iter().any(|name| name == part))
        .map(|(role, _)| role.as_str())
}

fn component_state_context(rule: &ComponentStateRule) -> String {
    format!("component-state:{}:open", rule.id)
}

fn component_state_value_context(rule: &ComponentStateRule) -> String {
    format!("component-state:{}:value", rule.id)
}

fn component_state_force_mount_context(rule: &ComponentStateRule) -> String {
    format!("component-state:{}:force-mount", rule.id)
}

impl Context<'_> {
    fn component_state_prop_expr(&self, open: Ast<'_>, key: &str) -> m::Expr {
        let mut value = m::Expr::Undefined;
        for attribute in open.children_by_field_name("attribute", &mut open.walk()) {
            if attribute.kind() == "jsx_attribute" {
                if first(attribute).is_some_and(|name| self.file.text(name) == key) {
                    value = children(attribute)
                        .get(1)
                        .map(|node| self.expr(*node))
                        .unwrap_or(m::Expr::Literal { value: true.into() });
                }
                continue;
            }
            let Some(object_node) = first(attribute)
                .filter(|node| node.kind() == "spread_element")
                .and_then(first)
            else {
                continue;
            };
            let object = if matches!(
                object_node.kind(),
                "identifier" | "shorthand_property_identifier"
            ) && let Some(slot) = self.slots.iter().find(|slot| {
                slot.kind == m::SlotKind::Prop
                    && slot.name.strip_prefix("...") == Some(self.file.text(object_node))
            }) {
                m::Expr::Slot {
                    slot: slot.id.clone(),
                    path: vec![],
                }
            } else {
                self.expr(object_node)
            };
            let key_expr = m::Expr::Literal { value: key.into() };
            let contains = m::Expr::Binary {
                operator: "in".into(),
                left: Box::new(key_expr.clone()),
                right: Box::new(object.clone()),
            };
            let selected = m::Expr::Index {
                object: Box::new(object),
                key: Box::new(key_expr),
            };
            value = m::Expr::Conditional {
                condition: Box::new(contains),
                consequent: Box::new(selected),
                alternate: Box::new(value),
            };
        }
        value
    }

    /// The open-state value a component-state root or sub-root provides to its parts: the
    /// controlled prop when present, otherwise the uncontrolled initial-state prop (or `false`
    /// when the rule declares no initial-state prop).
    fn component_state_open_expr(
        &self,
        rule: &ComponentStateRule,
        open: Ast<'_>,
        is_sub: bool,
    ) -> m::Expr {
        let Some(open_prop) = &rule.open_prop else {
            return m::Expr::Literal {
                value: false.into(),
            };
        };
        let controlled = self.component_state_prop_expr(open, open_prop);
        let default_prop = if is_sub {
            rule.sub_default_open_prop
                .as_deref()
                .or(rule.default_open_prop.as_deref())
        } else {
            rule.default_open_prop.as_deref()
        };
        let initial = match default_prop {
            Some(prop) => self.component_state_prop_expr(open, prop),
            None => m::Expr::Literal {
                value: false.into(),
            },
        };
        m::Expr::Conditional {
            condition: Box::new(m::Expr::Binary {
                operator: "===".into(),
                left: Box::new(controlled.clone()),
                right: Box::new(m::Expr::Undefined),
            }),
            consequent: Box::new(initial),
            alternate: Box::new(controlled),
        }
    }

    /// The selected-value state a value-selected root provides to its parts: the controlled value
    /// prop when present, otherwise the uncontrolled initial-value prop, defaulting to `""`.
    fn component_state_value_expr(&self, rule: &ComponentStateRule, open: Ast<'_>) -> m::Expr {
        let Some(value_prop) = &rule.value_prop else {
            return m::Expr::Literal { value: "".into() };
        };
        let controlled = self.component_state_prop_expr(open, value_prop);
        let initial = match &rule.default_value_prop {
            Some(prop) => {
                let raw = self.component_state_prop_expr(open, prop);
                m::Expr::Conditional {
                    condition: Box::new(m::Expr::Binary {
                        operator: "===".into(),
                        left: Box::new(raw.clone()),
                        right: Box::new(m::Expr::Undefined),
                    }),
                    consequent: Box::new(m::Expr::Literal { value: "".into() }),
                    alternate: Box::new(raw),
                }
            }
            None => m::Expr::Literal { value: "".into() },
        };
        m::Expr::Conditional {
            condition: Box::new(m::Expr::Binary {
                operator: "===".into(),
                left: Box::new(controlled.clone()),
                right: Box::new(m::Expr::Undefined),
            }),
            consequent: Box::new(initial),
            alternate: Box::new(controlled),
        }
    }

    /// The active-state expression for an item wrapper or value-matched gated part comparing its
    /// own value prop against the enclosing root's selected value.
    fn component_state_item_open_expr(&self, rule: &ComponentStateRule, open: Ast<'_>) -> m::Expr {
        let root_value = m::Expr::Context {
            context: component_state_value_context(rule),
            path: vec![],
            default: None,
        };
        let Some(item_value_prop) = &rule.item_value_prop else {
            return root_value;
        };
        let raw_item_value = self.component_state_prop_expr(open, item_value_prop);
        if rule.item_value_auto_generated {
            let effective_item_value = m::Expr::Conditional {
                condition: Box::new(raw_item_value.clone()),
                consequent: Box::new(raw_item_value),
                alternate: Box::new(m::Expr::Opaque {
                    text: "auto-generated item value".into(),
                    reads: vec![],
                }),
            };
            m::Expr::Conditional {
                condition: Box::new(root_value.clone()),
                consequent: Box::new(m::Expr::Binary {
                    operator: "===".into(),
                    left: Box::new(effective_item_value),
                    right: Box::new(root_value),
                }),
                alternate: Box::new(m::Expr::Literal {
                    value: false.into(),
                }),
            }
        } else {
            m::Expr::Binary {
                operator: "===".into(),
                left: Box::new(raw_item_value),
                right: Box::new(root_value),
            }
        }
    }

    /// What a boolean component-state root or sub-root provides to the parts beneath it. Rules
    /// with a modal prop provide a record so modal-gated parts can read both facts from the same
    /// provider.
    fn component_state_provided_expr(
        &self,
        rule: &ComponentStateRule,
        open: Ast<'_>,
        is_sub: bool,
    ) -> m::Expr {
        let open_expr = self.component_state_open_expr(rule, open, is_sub);
        let Some(modal_prop) = &rule.modal_prop else {
            return open_expr;
        };
        let modal = self.component_state_prop_expr(open, modal_prop);
        let modal_or_default = m::Expr::Conditional {
            condition: Box::new(m::Expr::Binary {
                operator: "===".into(),
                left: Box::new(modal.clone()),
                right: Box::new(m::Expr::Undefined),
            }),
            consequent: Box::new(m::Expr::Literal { value: true.into() }),
            alternate: Box::new(modal),
        };
        m::Expr::Object {
            properties: BTreeMap::from([
                ("open".to_owned(), open_expr),
                ("modal".to_owned(), modal_or_default),
            ]),
        }
    }

    /// The presence condition of a state-gated part. A mounted-always override prop on the part
    /// itself wins over the provided state, and modal-gated parts additionally require the root's
    /// modal fact to hold.
    fn component_state_presence_expr(
        &self,
        rule: &ComponentStateRule,
        role: &str,
        open: Ast<'_>,
    ) -> m::Expr {
        let context = component_state_context(rule);
        let record = rule.modal_prop.is_some();
        let mut presence = if rule.gates_by_value() {
            if rule.item_scoped_roles.iter().any(|scoped| scoped == role) {
                if rule.parts.contains_key("item") {
                    m::Expr::Context {
                        context: context.clone(),
                        path: vec![],
                        default: None,
                    }
                } else {
                    self.component_state_item_open_expr(rule, open)
                }
            } else {
                m::Expr::Context {
                    context: component_state_value_context(rule),
                    path: vec![],
                    default: None,
                }
            }
        } else {
            m::Expr::Context {
                context: context.clone(),
                path: if record {
                    vec!["open".to_owned()]
                } else {
                    vec![]
                },
                default: None,
            }
        };
        if let Some(force_mount_prop) = &rule.force_mount_prop {
            let own = self.component_state_prop_expr(open, force_mount_prop);
            let forced = if rule
                .force_mount_inheriting_roles
                .iter()
                .any(|inheriting| inheriting == role)
            {
                let inherited = m::Expr::Context {
                    context: component_state_force_mount_context(rule),
                    path: vec![],
                    default: Some(Box::new(m::Expr::Undefined)),
                };
                m::Expr::Conditional {
                    condition: Box::new(m::Expr::Binary {
                        operator: "===".into(),
                        left: Box::new(own.clone()),
                        right: Box::new(m::Expr::Undefined),
                    }),
                    consequent: Box::new(inherited),
                    alternate: Box::new(own),
                }
            } else {
                own
            };
            presence = m::Expr::Conditional {
                condition: Box::new(forced),
                consequent: Box::new(m::Expr::Literal { value: true.into() }),
                alternate: Box::new(presence),
            };
        }
        if record && rule.modal_parts.iter().any(|part| part == role) {
            let modal_read = m::Expr::Context {
                context,
                path: vec!["modal".to_owned()],
                default: None,
            };
            presence = m::Expr::Conditional {
                condition: Box::new(modal_read),
                consequent: Box::new(presence),
                alternate: Box::new(m::Expr::Literal {
                    value: false.into(),
                }),
            };
        }
        presence
    }

    fn transparent_children(&self, el: &m::Element) -> Vec<m::Node> {
        if !el.children.is_empty() {
            return el.children.clone();
        }
        let mut children = None;
        for source in &el.prop_sources {
            let fields = match source {
                m::Expr::Object { properties } => Some(properties),
                m::Expr::Record { fields, .. } => Some(fields),
                _ => None,
            };
            if let Some(value) = fields.and_then(|fields| fields.get("children")) {
                children = Some(value);
            }
        }
        if let Some(value) = el.props.get("children") {
            children = Some(value);
        }
        match children {
            None | Some(m::Expr::Undefined) => vec![],
            Some(m::Expr::Slot { slot, path }) if path.is_empty() => {
                vec![m::Node::Outlet(m::Outlet {
                    id: format!("{}.children", el.id),
                    slot: slot.clone(),
                    location: el.location.clone(),
                })]
            }
            _ => vec![m::Node::Element(el.clone())],
        }
    }

    /// Conditional presence of rule-pack component parts. The rule data names the module, the
    /// state props and the part exports; the semantics here are generic: the root provides its
    /// open or selected-value state, optional `item` and `subRoot` parts provide scoped open
    /// state. A forceMountProvider forwards its override without gating children. Parts the rule
    /// does not list fall through to ordinary external elements.
    pub(super) fn component_state_node(
        &self,
        open: Ast<'_>,
        el: &m::Element,
        resolved_external: Option<(&str, &str)>,
    ) -> Option<m::Node> {
        let (module, export) = resolved_external
            .or_else(|| el.module.as_deref().map(|module| (module, el.tag.as_str())))?;
        let registry = self.registry?;
        let mut matched = None;
        for rule in component_state_rules() {
            if rule.module != module {
                continue;
            }
            let Some(role) = component_state_part(rule, export) else {
                continue;
            };
            if !registry.component_state_rule_applies(&self.file.path, rule) {
                continue;
            }
            matched = Some((rule, role.to_owned()));
            break;
        }
        let (rule, role) = matched?;
        let location = first(open)
            .map(|name| self.file.loc(name))
            .unwrap_or_else(|| self.file.loc(open));
        if role == "host" {
            let host = rule.default_host.as_deref()?;
            if rule.host_override_props.is_empty() {
                return None;
            }
            return Some(m::Node::Fragment(m::Fragment {
                id: format!("{}.default-host", el.id),
                provides: Some(m::ProvidedValue {
                    context: format!("default-host:{host}:{}", rule.id),
                    value: m::Expr::Object {
                        properties: rule
                            .host_override_props
                            .iter()
                            .map(|key| (key.clone(), self.component_state_prop_expr(open, key)))
                            .collect(),
                    },
                }),
                children: vec![m::Node::Element(el.clone())],
                location,
            }));
        }
        let selection = |part: &str, value, children| {
            m::Node::Fragment(m::Fragment {
                id: format!("{}.selection-{part}", el.id),
                provides: Some(m::ProvidedValue {
                    context: format!("selection:{part}:{}", rule.id),
                    value,
                }),
                children,
                location: location.clone(),
            })
        };
        if matches!(
            role.as_str(),
            "selectionItem" | "selectionDisplay" | "selectionLabel"
        ) {
            let value = if role == "selectionItem" {
                self.component_state_prop_expr(open, rule.item_value_prop.as_deref()?)
            } else {
                m::Expr::Undefined
            };
            return Some(selection(&role, value, vec![m::Node::Element(el.clone())]));
        }
        if role == "root" {
            let (context, value, suffix) = if rule.gates_by_value() {
                (
                    component_state_value_context(rule),
                    self.component_state_value_expr(rule, open),
                    "value-state",
                )
            } else {
                (
                    component_state_context(rule),
                    self.component_state_provided_expr(rule, open, false),
                    "open-state",
                )
            };
            let children = if rule.root_renders_element {
                vec![m::Node::Element(el.clone())]
            } else {
                self.transparent_children(el)
            };
            let children = if rule.parts.contains_key("selectionDisplay") {
                vec![selection(
                    "root",
                    self.component_state_value_expr(rule, open),
                    children,
                )]
            } else {
                children
            };
            return Some(m::Node::Fragment(m::Fragment {
                provides: Some(m::ProvidedValue { context, value }),
                id: format!("{}.{suffix}", el.id),
                children,
                location,
            }));
        }
        if role == "subRoot" {
            return Some(m::Node::Fragment(m::Fragment {
                provides: Some(m::ProvidedValue {
                    context: component_state_context(rule),
                    value: self.component_state_provided_expr(rule, open, true),
                }),
                id: format!("{}.open-state", el.id),
                children: self.transparent_children(el),
                location,
            }));
        }
        if role == "item" {
            let children = if rule.item_renders_element {
                vec![m::Node::Element(el.clone())]
            } else {
                self.transparent_children(el)
            };
            return Some(m::Node::Fragment(m::Fragment {
                provides: Some(m::ProvidedValue {
                    context: component_state_context(rule),
                    value: self.component_state_item_open_expr(rule, open),
                }),
                id: format!("{}.item-state", el.id),
                children,
                location,
            }));
        }
        if role == "forceMountProvider" {
            let prop = rule.force_mount_prop.as_deref()?;
            return Some(m::Node::Fragment(m::Fragment {
                provides: Some(m::ProvidedValue {
                    context: component_state_force_mount_context(rule),
                    value: self.component_state_prop_expr(open, prop),
                }),
                id: format!("{}.force-mount-state", el.id),
                children: self.transparent_children(el),
                location,
            }));
        }
        let branch = m::Node::Branch(m::Branch {
            id: format!("{}.open", el.id),
            on: self.component_state_presence_expr(rule, &role, open),
            arms: vec![
                m::Arm {
                    when: m::Match::Truthy(true),
                    children: vec![m::Node::Element(el.clone())],
                },
                m::Arm {
                    when: m::Match::Truthy(false),
                    children: vec![],
                },
            ],
            location: location.clone(),
        });
        // Parts beneath a portal can inherit its mounted-always override, so the portal provides
        // its own value to its subtree before the presence gate applies.
        if role == "portal"
            && let Some(force_mount_prop) = &rule.force_mount_prop
            && !rule.force_mount_inheriting_roles.is_empty()
        {
            return Some(m::Node::Fragment(m::Fragment {
                provides: Some(m::ProvidedValue {
                    context: component_state_force_mount_context(rule),
                    value: self.component_state_prop_expr(open, force_mount_prop),
                }),
                id: format!("{}.force-mount-state", el.id),
                children: vec![branch],
                location,
            }));
        }
        if role == "popup" && rule.parts.contains_key("selectionDisplay") {
            return Some(selection("options", m::Expr::Undefined, vec![branch]));
        }
        Some(branch)
    }
}
