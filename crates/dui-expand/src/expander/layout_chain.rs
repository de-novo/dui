//! Layout routes wrapped around a screen, joined at their outlets.

use super::state::{ComponentExpansionContext, ComponentProps, Expander};
use crate::inputs::static_scope;
use crate::options::Viewport;
use crate::runtime::value::{Eval, NodeContent, RouteOutlet, RuntimeValue, Scope};
use dui_core::source_model as sm;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

impl<'a> Expander<'a> {
    pub(crate) fn is_route_outlet_element(
        role: Option<sm::ElementRole>,
        children: &[sm::Node],
    ) -> bool {
        role == Some(sm::ElementRole::RouteOutlet) && children.is_empty()
    }

    pub(crate) fn nodes_contain_placeholder(nodes: &[sm::Node]) -> bool {
        nodes.iter().any(|node| match node {
            sm::Node::Placeholder(_) => true,
            sm::Node::Element(element) => Self::nodes_contain_placeholder(&element.children),
            sm::Node::Fragment(fragment) => Self::nodes_contain_placeholder(&fragment.children),
            sm::Node::Layer(layer) => Self::nodes_contain_placeholder(&layer.children),
            sm::Node::Text(_)
            | sm::Node::Instance(_)
            | sm::Node::Branch(_)
            | sm::Node::List(_)
            | sm::Node::Outlet(_)
            | sm::Node::RenderFunction(_)
            | sm::Node::Invoke(_)
            | sm::Node::CreateElement(_) => false,
        })
    }

    pub(crate) fn content_carries_route_outlet(
        content: &NodeContent,
        target: &Rc<RouteOutlet>,
        depth: usize,
    ) -> bool {
        if depth > 16 {
            return false;
        }
        if content
            .route_outlet
            .as_ref()
            .is_some_and(|outlet| Rc::ptr_eq(outlet, target))
        {
            return true;
        }
        Self::nodes_reference_route_outlet(&content.nodes, &content.scope, target, depth + 1)
    }

    pub(crate) fn nodes_reference_route_outlet(
        nodes: &[sm::Node],
        scope: &Scope,
        target: &Rc<RouteOutlet>,
        depth: usize,
    ) -> bool {
        nodes.iter().any(|node| match node {
            sm::Node::Outlet(outlet) => matches!(
                scope.slots.get(&outlet.slot),
                Some(RuntimeValue::NodeContent(content))
                    if Self::content_carries_route_outlet(content, target, depth)
            ),
            sm::Node::Element(element) => {
                Self::is_route_outlet_element(element.role, &element.children)
                    || Self::nodes_reference_route_outlet(&element.children, scope, target, depth)
            }
            sm::Node::Fragment(fragment) => {
                Self::nodes_reference_route_outlet(&fragment.children, scope, target, depth)
            }
            sm::Node::Layer(layer) => {
                Self::nodes_reference_route_outlet(&layer.children, scope, target, depth)
            }
            sm::Node::Branch(branch) => branch
                .arms
                .iter()
                .any(|arm| Self::nodes_reference_route_outlet(&arm.children, scope, target, depth)),
            sm::Node::List(list) => {
                Self::nodes_reference_route_outlet(&list.children, scope, target, depth)
            }
            sm::Node::RenderFunction(function) => {
                Self::nodes_reference_route_outlet(&function.children, scope, target, depth)
            }
            sm::Node::CreateElement(create) => {
                Self::nodes_reference_route_outlet(&create.children, scope, target, depth)
            }
            sm::Node::Instance(instance) => {
                Self::nodes_reference_route_outlet(&instance.children, scope, target, depth)
            }
            sm::Node::Text(_) | sm::Node::Invoke(_) | sm::Node::Placeholder(_) => false,
        })
    }

    pub(crate) fn nodes_contain_router_outlet(
        &self,
        nodes: &[sm::Node],
        visited: &mut BTreeSet<String>,
    ) -> bool {
        nodes.iter().any(|node| match node {
            sm::Node::Element(element) => {
                Self::is_route_outlet_element(element.role, &element.children)
                    || self.nodes_contain_router_outlet(&element.children, visited)
            }
            sm::Node::Fragment(fragment) => {
                self.nodes_contain_router_outlet(&fragment.children, visited)
            }
            sm::Node::Layer(layer) => self.nodes_contain_router_outlet(&layer.children, visited),
            sm::Node::Branch(branch) => branch
                .arms
                .iter()
                .any(|arm| self.nodes_contain_router_outlet(&arm.children, visited)),
            sm::Node::List(list) => self.nodes_contain_router_outlet(&list.children, visited),
            sm::Node::RenderFunction(function) => {
                self.nodes_contain_router_outlet(&function.children, visited)
            }
            sm::Node::CreateElement(create) => {
                self.nodes_contain_router_outlet(&create.children, visited)
            }
            sm::Node::Instance(instance) => {
                self.nodes_contain_router_outlet(&instance.children, visited)
                    || (visited.insert(instance.component.clone())
                        && self
                            .components
                            .get(instance.component.as_str())
                            .is_some_and(|component| {
                                self.nodes_contain_router_outlet(
                                    std::slice::from_ref(&component.root),
                                    visited,
                                )
                            }))
            }
            sm::Node::Outlet(_)
            | sm::Node::Text(_)
            | sm::Node::Invoke(_)
            | sm::Node::Placeholder(_) => false,
        })
    }

    pub(crate) fn nodes_contain_route_outlet(
        &self,
        nodes: &[sm::Node],
        scope: &Scope,
        target: &Rc<RouteOutlet>,
    ) -> bool {
        Self::nodes_reference_route_outlet(nodes, scope, target, 0)
            || self.nodes_contain_router_outlet(nodes, &mut BTreeSet::new())
    }

    pub(crate) fn expand_layout_chain(
        &mut self,
        chain: &[String],
        contexts: Option<Rc<BTreeMap<String, Eval>>>,
        viewport: Option<Viewport>,
        target_location: &sm::Location,
    ) -> Vec<sm::Node> {
        let Some((outer, rest)) = chain.split_first() else {
            return Vec::new();
        };
        if rest.is_empty() {
            return self.expand_component(
                outer,
                ComponentProps {
                    values: BTreeMap::new(),
                    unproven: BTreeMap::new(),
                    class_values: BTreeMap::new(),
                },
                &[],
                ComponentExpansionContext {
                    contexts,
                    open_props: false,
                    viewport,
                    route_outlet: None,
                },
            );
        }
        let Some(outer_component) = self.components.get(outer.as_str()).copied() else {
            return vec![self.placeholder_with_subject(
                format!("missing layout component {outer}"),
                "layout",
                target_location,
            )];
        };
        let route_outlet = Rc::new(RouteOutlet {
            chain: rest.to_vec(),
            viewport,
            target_location: target_location.clone(),
            consumed: Rc::new(Cell::new(false)),
            skipped_by_branch: Rc::new(Cell::new(false)),
        });
        let mut props = BTreeMap::new();
        let accepts_children = outer_component
            .slots
            .iter()
            .any(|slot| slot.name == "children" || slot.name.starts_with("..."));
        if accepts_children {
            props.insert(
                "children".to_owned(),
                RuntimeValue::NodeContent(Rc::new(NodeContent {
                    nodes: Vec::new(),
                    scope: static_scope(&BTreeMap::new()),
                    declaration_stack: Vec::new(),
                    route_outlet: Some(route_outlet.clone()),
                })),
            );
        }
        let mut nodes = self.expand_component(
            outer,
            ComponentProps {
                values: props,
                unproven: BTreeMap::new(),
                class_values: BTreeMap::new(),
            },
            &[],
            ComponentExpansionContext {
                contexts,
                open_props: false,
                viewport,
                route_outlet: Some(route_outlet.clone()),
            },
        );
        if !route_outlet.consumed.get()
            && !route_outlet.skipped_by_branch.get()
            && !Self::nodes_contain_placeholder(&nodes)
        {
            nodes.push(self.placeholder_with_subject(
                format!("missing route outlet in layout component {outer}"),
                "outlet",
                &outer_component.location,
            ));
        }
        nodes
    }
}
