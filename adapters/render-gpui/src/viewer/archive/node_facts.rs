//! Finds the choices and lists that a component's nodes declare.

use super::controls::{ListControl, is_scalar};
use crate::viewer::value_sets::ListCount;
use dui_core::source_model::{
    Branch, Component, Expr, ItemSchema, List, Match, Node, Slot, TypeRef,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn is_type_known(ty: &TypeRef, schemas: &BTreeMap<String, ItemSchema>, depth: usize) -> bool {
    if depth > 6 {
        return false;
    }
    match ty {
        TypeRef::Boolean | TypeRef::String | TypeRef::Number => true,
        TypeRef::Enum { values } => !values.is_empty(),
        TypeRef::Array { item } => is_type_known(item, schemas, depth + 1),
        TypeRef::Object { schema } => schemas.contains_key(schema),
        TypeRef::Node | TypeRef::Function | TypeRef::Unknown { .. } => false,
    }
}

/// What the nodes of one component say about its slots and lists.
#[derive(Default)]
pub(super) struct NodeFacts {
    /// The values that branches compare each slot with.
    pub(super) branch_values: BTreeMap<String, Vec<Value>>,
    pub(super) outlet_slots: BTreeSet<String>,
    pub(super) lists: Vec<ListControl>,
}

impl NodeFacts {
    pub(super) fn of(component: &Component, schemas: &BTreeMap<String, ItemSchema>) -> Self {
        let mut facts = Self::default();
        facts.collect(&component.root, &component.slots, schemas);
        facts
    }

    fn collect(&mut self, node: &Node, slots: &[Slot], schemas: &BTreeMap<String, ItemSchema>) {
        match node {
            Node::Branch(branch) => self.collect_branch(branch),
            Node::Outlet(outlet) => {
                self.outlet_slots.insert(outlet.slot.clone());
            }
            Node::List(list) => {
                if !self.lists.iter().any(|existing| existing.id == list.id) {
                    self.lists.push(list_control(list, slots, schemas));
                }
            }
            Node::Element(_)
            | Node::Fragment(_)
            | Node::Layer(_)
            | Node::Instance(_)
            | Node::CreateElement(_)
            | Node::RenderFunction(_)
            | Node::Text(_)
            | Node::Invoke(_)
            | Node::Placeholder(_) => {}
        }
        for child in node.children() {
            self.collect(child, slots, schemas);
        }
    }

    fn collect_branch(&mut self, branch: &Branch) {
        let Expr::Slot { slot, path } = &branch.on else {
            return;
        };
        if !path.is_empty() {
            return;
        }
        let values = self.branch_values.entry(slot.clone()).or_default();
        for arm in &branch.arms {
            match &arm.when {
                Match::Equals(value) => {
                    if is_scalar(value) && !values.contains(value) {
                        values.push(value.clone());
                    }
                }
                Match::Truthy(_) | Match::Otherwise => {}
            }
        }
    }
}

fn list_control(
    list: &List,
    slots: &[Slot],
    schemas: &BTreeMap<String, ItemSchema>,
) -> ListControl {
    let source_slot = match &list.source {
        Expr::Slot { slot, path } if path.is_empty() => Some(slot.clone()),
        _ => None,
    };
    let declared = source_slot
        .as_deref()
        .and_then(|id| slots.iter().find(|slot| slot.id == id));
    let item_type = match (&list.item_type, declared.map(|slot| &slot.ty)) {
        (TypeRef::Unknown { .. }, Some(TypeRef::Array { item })) => (**item).clone(),
        _ => list.item_type.clone(),
    };
    let initial_items = literal_items(&list.source).or_else(|| {
        declared
            .and_then(|slot| slot.initial.as_ref())
            .and_then(literal_items)
    });
    ListControl {
        id: list.id.clone(),
        name: declared.map_or_else(|| list.item.clone(), |slot| slot.name.clone()),
        source_slot,
        item_name: list.item.clone(),
        schema_known: is_type_known(&item_type, schemas, 0),
        item_type,
        count: ListCount::from_len(initial_items.as_ref().map_or(1, Vec::len)),
        initial_items,
        user_override: false,
    }
}

fn literal_items(expr: &Expr) -> Option<Vec<Value>> {
    match expr {
        Expr::Literal {
            value: Value::Array(items),
        } => Some(items.clone()),
        _ => None,
    }
}
