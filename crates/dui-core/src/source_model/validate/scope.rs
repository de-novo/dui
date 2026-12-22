//! What a node may refer to: its slots, list items and lexical stack, and the static nodes of a
//! document.

use crate::source_model::component::Component;
use crate::source_model::slot::Slot;
use crate::source_model::tree::Node;
use std::collections::{BTreeMap, BTreeSet};

/// Where a node sits: its component and the lists around it, innermost last.
#[derive(Clone)]
pub(super) struct Scope<'a> {
    pub(super) component: &'a Component,
    pub(super) slots: BTreeMap<&'a str, &'a Slot>,
    pub(super) lists: Vec<&'a str>,
    pub(super) bindings: BTreeSet<&'a str>,
}

/// Node ancestry retained for edge validation. The component's slot map can be rebuilt from
/// the component on demand, so storing it once per node would repeat the largest part of the
/// scope for every element in the model.
pub(super) struct NodeScope<'a> {
    pub(super) component: &'a Component,
    pub(super) lists: Vec<&'a str>,
    pub(super) bindings: BTreeSet<&'a str>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum StaticNodeKind {
    Element,
    Other,
}

#[derive(Clone, Copy)]
pub(super) struct StaticNodeInfo<'a> {
    pub(super) kind: StaticNodeKind,
    pub(super) parent: Option<&'a str>,
    pub(super) element: Option<&'a crate::source_model::Element>,
}

pub(super) fn retain_static_node<'a>(
    node: &'a Node,
    parent: Option<&'a str>,
    out: &mut BTreeMap<&'a str, StaticNodeInfo<'a>>,
) {
    let (kind, element) = match node {
        Node::Element(element) => (StaticNodeKind::Element, Some(element)),
        Node::Fragment(_)
        | Node::Layer(_)
        | Node::Instance(_)
        | Node::Text(_)
        | Node::Branch(_)
        | Node::List(_)
        | Node::Outlet(_)
        | Node::RenderFunction(_)
        | Node::Invoke(_)
        | Node::CreateElement(_)
        | Node::Placeholder(_) => (StaticNodeKind::Other, None),
    };
    out.insert(
        node.id(),
        StaticNodeInfo {
            kind,
            parent,
            element,
        },
    );
    let id = node.id();
    match node {
        Node::Element(element) => {
            for child in &element.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::Fragment(fragment) => {
            for child in &fragment.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::Layer(layer) => {
            for child in &layer.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::Instance(instance) => {
            for child in &instance.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::Branch(branch) => {
            for arm in &branch.arms {
                for child in &arm.children {
                    retain_static_node(child, Some(id), out);
                }
            }
        }
        Node::List(list) => {
            for child in &list.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::RenderFunction(function) => {
            for child in &function.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::CreateElement(create) => {
            for child in &create.children {
                retain_static_node(child, Some(id), out);
            }
        }
        Node::Text(_) | Node::Outlet(_) | Node::Invoke(_) | Node::Placeholder(_) => {}
    }
}
