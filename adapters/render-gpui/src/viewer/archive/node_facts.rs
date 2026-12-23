//! Finds the choices and lists that a component's nodes declare.

use super::controls::{ListControl, is_scalar};
use crate::viewer::value_sets::ListCount;
use dui_core::source_model::{Expr, ItemSchema, Match, Node, Slot, TypeRef};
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

pub(super) fn collect_node_facts(
    node: &Node,
    slots: &[Slot],
    schemas: &BTreeMap<String, ItemSchema>,
    branch_vals: &mut BTreeMap<String, Vec<Value>>,
    outlet_slots: &mut BTreeSet<String>,
    lists: &mut Vec<ListControl>,
) {
    match node {
        Node::Branch(branch) => {
            if let Expr::Slot { slot, path } = &branch.on
                && path.is_empty()
            {
                let entry = branch_vals.entry(slot.clone()).or_default();
                for arm in &branch.arms {
                    match &arm.when {
                        Match::Equals(v) => {
                            if is_scalar(v) && !entry.contains(v) {
                                entry.push(v.clone());
                            }
                        }
                        Match::Truthy(_) | Match::Otherwise => {}
                    }
                }
            }
            for arm in &branch.arms {
                for child in &arm.children {
                    collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
                }
            }
        }
        Node::Outlet(outlet) => {
            outlet_slots.insert(outlet.slot.clone());
        }
        Node::List(list) => {
            if !lists.iter().any(|existing| existing.id == list.id) {
                let source_slot = match &list.source {
                    Expr::Slot { slot, path } if path.is_empty() => Some(slot.clone()),
                    _ => None,
                };
                let slot_decl = source_slot
                    .as_deref()
                    .and_then(|id| slots.iter().find(|s| s.id == id));
                let name = slot_decl
                    .map(|s| s.name.clone())
                    .unwrap_or_else(|| list.item.clone());
                let item_type = if !matches!(list.item_type, TypeRef::Unknown { .. }) {
                    list.item_type.clone()
                } else if let Some(TypeRef::Array { item }) = slot_decl.map(|s| &s.ty) {
                    (**item).clone()
                } else {
                    list.item_type.clone()
                };
                let initial_items = match &list.source {
                    Expr::Literal {
                        value: Value::Array(items),
                    } => Some(items.clone()),
                    _ => match slot_decl.and_then(|s| s.initial.as_ref()) {
                        Some(Expr::Literal {
                            value: Value::Array(items),
                        }) => Some(items.clone()),
                        _ => None,
                    },
                };
                let initial_count = ListCount::from_len(initial_items.as_ref().map_or(1, Vec::len));
                let schema_known = is_type_known(&item_type, schemas, 0);
                lists.push(ListControl {
                    id: list.id.clone(),
                    name,
                    source_slot,
                    item_name: list.item.clone(),
                    item_type,
                    schema_known,
                    count: initial_count,
                    initial_items,
                    user_override: false,
                });
            }
            for child in &list.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::Element(el) => {
            for child in &el.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::Fragment(frag) => {
            for child in &frag.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::Layer(layer) => {
            for child in &layer.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::Instance(inst) => {
            for child in &inst.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::CreateElement(create) => {
            for child in &create.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::RenderFunction(rf) => {
            for child in &rf.children {
                collect_node_facts(child, slots, schemas, branch_vals, outlet_slots, lists);
            }
        }
        Node::Text(_) | Node::Invoke(_) | Node::Placeholder(_) => {}
    }
}
