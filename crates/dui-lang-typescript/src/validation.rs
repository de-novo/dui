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

/// Moves the style values that the model does not accept for their property out of the typed
/// style, so that one of them does not cost its component. They stay on the element as
/// declarations without a model value.
fn set_aside_rejected_styles(node: &mut m::Node) {
    if let m::Node::Element(element) = node {
        let (accepted, rejected) = std::mem::take(&mut element.style)
            .into_iter()
            .partition::<Vec<_>, _>(|declaration| {
                takes_style_value(declaration.property, &declaration.value)
            });
        element.style = accepted;
        element
            .unmodeled_style
            .extend(rejected.into_iter().map(unmodeled));
    }
    for child in node.children_mut() {
        set_aside_rejected_styles(child);
    }
}

/// Whether the model takes this value for the property, read as `m::validate` reads it: a token
/// by what it resolves to, an unresolved value by its refinement.
pub(crate) fn takes_style_value(property: m::StyleProperty, value: &m::StyleValue) -> bool {
    match value {
        m::StyleValue::Token { resolved, .. } => resolved.as_deref(),
        m::StyleValue::Unresolved { refinement, .. } => refinement.as_deref(),
        value => Some(value),
    }
    .is_none_or(|value| m::accepts_style_value(property, value))
}

fn unmodeled(declaration: m::StyleDeclaration) -> m::UnmodeledStyle {
    let from = declaration.from;
    let css_property = dui_css::css_property(declaration.property)
        .or_else(|| Some(from.text.split_once(':')?.0.trim()))
        .unwrap_or(&from.text)
        .to_owned();
    let effect = dui_css::property_effects::classify(&css_property);
    m::UnmodeledStyle {
        substituted_value: None,
        css_property,
        syntax: from.syntax,
        text: from.text,
        affects_paint: effect.affects_paint,
        affects_layout: effect.affects_layout,
        location: from.location,
    }
}

pub fn validate_or_degrade_components(
    model: &mut m::SourceModel,
    label: &str,
) -> Result<(), String> {
    if m::validate(model).is_ok() {
        return Ok(());
    }
    for component in &mut model.components {
        set_aside_rejected_styles(&mut component.root);
    }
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
