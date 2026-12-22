//! Owns keeping a model valid by replacing components it cannot represent.

use super::diagnostics::push_unique_diagnostics;
use dui_core::source_model as m;
use std::collections::{BTreeMap, BTreeSet};

fn component_index_from_pointer(pointer: &str) -> Option<usize> {
    let rest = pointer.strip_prefix("/components/")?;
    let (index, suffix) = rest.split_once('/')?;
    if suffix.is_empty() {
        return None;
    }
    index.parse().ok()
}

fn collect_node_ids(node: &m::Node, out: &mut BTreeSet<String>) {
    out.insert(node.id().to_owned());
    for child in node.children() {
        collect_node_ids(child, out);
    }
}

pub fn validate_or_degrade_components(
    model: &mut m::SourceModel,
    label: &str,
) -> Result<(), String> {
    let max_rounds = model.components.len().saturating_add(1);
    let mut degraded = BTreeSet::new();
    for _ in 0..max_rounds {
        let errs = match m::validate(model) {
            Ok(()) => return Ok(()),
            Err(errs) => errs,
        };
        let mut offending: BTreeMap<usize, Vec<String>> = BTreeMap::new();
        for err in &errs {
            if let Some(index) = component_index_from_pointer(&err.pointer)
                && index < model.components.len()
                && !degraded.contains(&index)
            {
                offending.entry(index).or_default().push(err.to_string());
            }
        }
        if offending.is_empty() {
            return Err(format!("{label}: {errs:?}"));
        }
        let known_files: BTreeSet<String> =
            model.files.iter().map(|file| file.path.clone()).collect();
        for (index, messages) in offending {
            degraded.insert(index);
            let summary = messages
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join("; ");
            let mut old_nodes = BTreeSet::new();
            let component = &mut model.components[index];
            collect_node_ids(&component.root, &mut old_nodes);
            let placeholder_id = format!("{}@0", component.id);
            old_nodes.remove(&placeholder_id);
            component.root = m::Node::Placeholder(m::Placeholder {
                id: placeholder_id,
                reason: format!("Unrepresentable component model: {summary}"),
                subject: Some(component.name.clone()),
                location: component.location.clone(),
            });
            let component_location = component.location.clone();
            let mut seen_ids = BTreeSet::new();
            let mut seen_names = BTreeSet::new();
            component.slots.retain_mut(|slot| {
                if slot.kind != m::SlotKind::Prop
                    || slot.id.trim().is_empty()
                    || slot.name.trim().is_empty()
                    || !seen_ids.insert(slot.id.clone())
                    || !seen_names.insert(slot.name.clone())
                {
                    return false;
                }
                slot.initial = None;
                slot.first_visit = None;
                slot.measurement = None;
                slot.ty = m::TypeRef::Unknown { text: None };
                if !known_files.contains(&slot.location.file) {
                    slot.location = component_location.clone();
                }
                true
            });
            let name = component.name.clone();
            let prefix = format!("{}@", component.id);
            model
                .edges
                .retain(|edge| !old_nodes.contains(&edge.from) && !edge.from.starts_with(&prefix));
            push_unique_diagnostics(
                &mut model.diagnostics,
                vec![m::Diagnostic {
                    code: "invalid-component-model".into(),
                    message: format!(
                        "Component `{name}` could not be represented in the source model and was replaced with a placeholder: {summary}"
                    ),
                    location: Some(component_location),
                }],
            );
        }
    }
    m::validate(model).map_err(|errs| format!("{label}: {errs:?}"))
}
