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

fn open_context(rule: &ComponentStateRule) -> String {
    format!("component-state:{}:open", rule.id)
}

fn value_context(rule: &ComponentStateRule) -> String {
    format!("component-state:{}:value", rule.id)
}

fn force_mount_context(rule: &ComponentStateRule) -> String {
    format!("component-state:{}:force-mount", rule.id)
}

fn context_read(context: String) -> m::Expr {
    m::Expr::Context {
        context,
        path: vec![],
        default: None,
    }
}

/// `value === undefined ? fallback : value`.
fn unless_undefined(value: m::Expr, fallback: m::Expr) -> m::Expr {
    m::Expr::Conditional {
        condition: Box::new(m::Expr::Binary {
            operator: "===".into(),
            left: Box::new(value.clone()),
            right: Box::new(m::Expr::Undefined),
        }),
        consequent: Box::new(fallback),
        alternate: Box::new(value),
    }
}

/// One use of a component part whose state a rule models.
struct StatePart<'p> {
    rule: &'p ComponentStateRule,
    open: Ast<'p>,
    element: &'p m::Element,
    location: m::Location,
}

impl StatePart<'_> {
    /// The part's children, or the element itself, beneath a value it provides.
    fn provider(
        &self,
        suffix: &str,
        context: String,
        value: m::Expr,
        children: Vec<m::Node>,
    ) -> m::Node {
        m::Node::Fragment(m::Fragment {
            id: format!("{}.{suffix}", self.element.id),
            provides: Some(m::ProvidedValue { context, value }),
            children,
            location: self.location.clone(),
        })
    }

    fn selection(&self, part: &str, value: m::Expr, children: Vec<m::Node>) -> m::Node {
        self.provider(
            &format!("selection-{part}"),
            format!("selection:{part}:{}", self.rule.id),
            value,
            children,
        )
    }

    fn itself(&self) -> Vec<m::Node> {
        vec![m::Node::Element(self.element.clone())]
    }

    /// The element where the rule says the part renders one, otherwise only what is inside it.
    fn content(&self, renders_element: bool) -> Vec<m::Node> {
        if renders_element {
            self.itself()
        } else {
            transparent_children(self.element)
        }
    }
}

fn transparent_children(el: &m::Element) -> Vec<m::Node> {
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
        unless_undefined(controlled, initial)
    }

    /// The selected-value state a value-selected root provides to its parts: the controlled value
    /// prop when present, otherwise the uncontrolled initial-value prop, defaulting to `""`.
    fn component_state_value_expr(&self, rule: &ComponentStateRule, open: Ast<'_>) -> m::Expr {
        let Some(value_prop) = &rule.value_prop else {
            return m::Expr::Literal { value: "".into() };
        };
        let controlled = self.component_state_prop_expr(open, value_prop);
        let initial = match &rule.default_value_prop {
            Some(prop) => unless_undefined(
                self.component_state_prop_expr(open, prop),
                m::Expr::Literal { value: "".into() },
            ),
            None => m::Expr::Literal { value: "".into() },
        };
        unless_undefined(controlled, initial)
    }

    /// The active-state expression for an item wrapper or value-matched gated part comparing its
    /// own value prop against the enclosing root's selected value.
    fn component_state_item_open_expr(&self, rule: &ComponentStateRule, open: Ast<'_>) -> m::Expr {
        let root_value = context_read(value_context(rule));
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
        let modal_or_default = unless_undefined(modal, m::Expr::Literal { value: true.into() });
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
        let record = rule.modal_prop.is_some();
        let mut presence = if !rule.gates_by_value() {
            m::Expr::Context {
                context: open_context(rule),
                path: if record {
                    vec!["open".to_owned()]
                } else {
                    vec![]
                },
                default: None,
            }
        } else if !rule.item_scoped_roles.iter().any(|scoped| scoped == role) {
            context_read(value_context(rule))
        } else if rule.parts.contains_key("item") {
            context_read(open_context(rule))
        } else {
            self.component_state_item_open_expr(rule, open)
        };
        if let Some(force_mount_prop) = &rule.force_mount_prop {
            let own = self.component_state_prop_expr(open, force_mount_prop);
            let forced = if rule
                .force_mount_inheriting_roles
                .iter()
                .any(|inheriting| inheriting == role)
            {
                let inherited = m::Expr::Context {
                    context: force_mount_context(rule),
                    path: vec![],
                    default: Some(Box::new(m::Expr::Undefined)),
                };
                unless_undefined(own, inherited)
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
                context: open_context(rule),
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
        let (rule, role) = self.component_state_role(module, export)?;
        let part = StatePart {
            rule,
            open,
            element: el,
            location: self.file.loc(first(open).unwrap_or(open)),
        };
        match role {
            "host" => self.default_host(&part),
            "selectionItem" => {
                let value = self.component_state_prop_expr(open, rule.item_value_prop.as_deref()?);
                Some(part.selection(role, value, part.itself()))
            }
            "selectionDisplay" | "selectionLabel" => {
                Some(part.selection(role, m::Expr::Undefined, part.itself()))
            }
            "root" => Some(self.state_root(&part)),
            "subRoot" => Some(part.provider(
                "open-state",
                open_context(rule),
                self.component_state_provided_expr(rule, open, true),
                part.content(false),
            )),
            "item" => Some(part.provider(
                "item-state",
                open_context(rule),
                self.component_state_item_open_expr(rule, open),
                part.content(rule.item_renders_element),
            )),
            "forceMountProvider" => Some(self.force_mount_provider(
                &part,
                rule.force_mount_prop.as_deref()?,
                part.content(false),
            )),
            _ => Some(self.gated_part(&part, role)),
        }
    }

    /// The first rule that covers this export of the installed package, and the part it plays.
    fn component_state_role(
        &self,
        module: &str,
        export: &str,
    ) -> Option<(&'static ComponentStateRule, &'static str)> {
        let registry = self.registry?;
        component_state_rules()
            .iter()
            .filter(|rule| rule.module == module)
            .filter_map(|rule| Some((rule, component_state_part(rule, export)?)))
            .find(|(rule, _)| registry.component_state_rule_applies(&self.file.path, rule))
    }

    /// Tells the parts beneath which props replace the element this component renders.
    fn default_host(&self, part: &StatePart<'_>) -> Option<m::Node> {
        let host = part.rule.default_host.as_deref()?;
        if part.rule.host_override_props.is_empty() {
            return None;
        }
        let overrides = part
            .rule
            .host_override_props
            .iter()
            .map(|key| (key.clone(), self.component_state_prop_expr(part.open, key)))
            .collect();
        Some(part.provider(
            "default-host",
            format!("default-host:{host}:{}", part.rule.id),
            m::Expr::Object {
                properties: overrides,
            },
            part.itself(),
        ))
    }

    fn state_root(&self, part: &StatePart<'_>) -> m::Node {
        let rule = part.rule;
        let (suffix, context, value) = if rule.gates_by_value() {
            (
                "value-state",
                value_context(rule),
                self.component_state_value_expr(rule, part.open),
            )
        } else {
            (
                "open-state",
                open_context(rule),
                self.component_state_provided_expr(rule, part.open, false),
            )
        };
        let mut children = part.content(rule.root_renders_element);
        if rule.parts.contains_key("selectionDisplay") {
            let selected = self.component_state_value_expr(rule, part.open);
            children = vec![part.selection("root", selected, children)];
        }
        part.provider(suffix, context, value, children)
    }

    fn force_mount_provider(
        &self,
        part: &StatePart<'_>,
        prop: &str,
        children: Vec<m::Node>,
    ) -> m::Node {
        part.provider(
            "force-mount-state",
            force_mount_context(part.rule),
            self.component_state_prop_expr(part.open, prop),
            children,
        )
    }

    /// A part that is only there while the provided state says so.
    fn gated_part(&self, part: &StatePart<'_>, role: &str) -> m::Node {
        let rule = part.rule;
        let branch = m::Node::Branch(m::Branch {
            id: format!("{}.open", part.element.id),
            on: self.component_state_presence_expr(rule, role, part.open),
            arms: vec![
                m::Arm {
                    when: m::Match::Truthy(true),
                    children: part.itself(),
                },
                m::Arm {
                    when: m::Match::Truthy(false),
                    children: vec![],
                },
            ],
            location: part.location.clone(),
        });
        // Parts beneath a portal can inherit its mounted-always override, so the portal provides
        // its own value to its subtree before the presence gate applies.
        if role == "portal"
            && let Some(prop) = &rule.force_mount_prop
            && !rule.force_mount_inheriting_roles.is_empty()
        {
            return self.force_mount_provider(part, prop, vec![branch]);
        }
        if role == "popup" && rule.parts.contains_key("selectionDisplay") {
            return part.selection("options", m::Expr::Undefined, vec![branch]);
        }
        branch
    }
}
