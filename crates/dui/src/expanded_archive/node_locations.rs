//! Finds nodes by their place in the source.

use dui_core::source_model as sm;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct LocationKey {
    file: String,
    line: u32,
    column: u32,
    start: u32,
    end: u32,
}

impl LocationKey {
    pub(super) fn from_location(location: &sm::Location) -> Self {
        Self {
            file: location.file.clone(),
            line: location.line,
            column: location.column,
            start: location.start,
            end: location.end,
        }
    }
}

pub(super) fn collect_node_locations(node: &sm::Node, out: &mut BTreeMap<LocationKey, String>) {
    match node {
        sm::Node::Element(element) => {
            out.entry(LocationKey::from_location(&element.location))
                .or_insert_with(|| element.id.clone());
            for child in &element.children {
                collect_node_locations(child, out);
            }
            if let Some(shadow) = &element.shadow_root
                && let Some(children) = &shadow.children
            {
                for child in children {
                    collect_node_locations(child, out);
                }
            }
        }
        sm::Node::Fragment(fragment) => {
            out.entry(LocationKey::from_location(&fragment.location))
                .or_insert_with(|| fragment.id.clone());
            for child in &fragment.children {
                collect_node_locations(child, out);
            }
        }
        sm::Node::Layer(layer) => {
            out.entry(LocationKey::from_location(&layer.location))
                .or_insert_with(|| layer.id.clone());
            for child in &layer.children {
                collect_node_locations(child, out);
            }
        }
        sm::Node::Text(text) => {
            out.entry(LocationKey::from_location(&text.location))
                .or_insert_with(|| text.id.clone());
        }
        sm::Node::Placeholder(placeholder) => {
            out.entry(LocationKey::from_location(&placeholder.location))
                .or_insert_with(|| placeholder.id.clone());
        }
        sm::Node::Instance(instance) => {
            out.entry(LocationKey::from_location(&instance.location))
                .or_insert_with(|| instance.id.clone());
            for child in &instance.children {
                collect_node_locations(child, out);
            }
        }
        sm::Node::Branch(branch) => {
            out.entry(LocationKey::from_location(&branch.location))
                .or_insert_with(|| branch.id.clone());
            for arm in &branch.arms {
                for child in &arm.children {
                    collect_node_locations(child, out);
                }
            }
        }
        sm::Node::List(list) => {
            out.entry(LocationKey::from_location(&list.location))
                .or_insert_with(|| list.id.clone());
            for child in &list.children {
                collect_node_locations(child, out);
            }
        }
        sm::Node::RenderFunction(function) => {
            out.entry(LocationKey::from_location(&function.location))
                .or_insert_with(|| function.id.clone());
            for child in &function.children {
                collect_node_locations(child, out);
            }
        }
        sm::Node::CreateElement(create) => {
            out.entry(LocationKey::from_location(&create.location))
                .or_insert_with(|| create.id.clone());
            for child in &create.children {
                collect_node_locations(child, out);
            }
        }
        sm::Node::Outlet(outlet) => {
            out.entry(LocationKey::from_location(&outlet.location))
                .or_insert_with(|| outlet.id.clone());
        }
        sm::Node::Invoke(invoke) => {
            out.entry(LocationKey::from_location(&invoke.location))
                .or_insert_with(|| invoke.id.clone());
        }
    }
}
