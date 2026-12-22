//! Links the outcome of a resource to the state of the component that listens for it.

use super::{
    super::{
        symbols::{Files, symbol},
        syntax::{File, children, unwrap_expr},
    },
    resource_effects::{ResourceEffect, scan_resource_effects},
    settlements::{apply_resource_settlement, callback_state_updates},
    syntax_queries::nth,
};
use crate::syntax::{field, first};
use dui_core::source_model as m;
use std::{collections::BTreeMap, path::Path};
use tree_sitter::Node as Ast;

pub(super) fn link_resource_effects(project: &Path, files: &Files, model: &mut m::SourceModel) {
    const MAX_EFFECTS_PER_COMPONENT: usize = 8;
    let catalogs = crate::message_namespace::Catalog::reachable(project, files);
    let mut effects = Vec::new();
    for component in &model.components {
        let mut found = scan_resource_effects(files, component);
        found.truncate(MAX_EFFECTS_PER_COMPONENT);
        effects.append(&mut found);
    }
    for effect in effects {
        link_resource_effect(files, model, &effect, &catalogs);
    }
}

fn json_instances(
    value: &serde_json::Value,
    component: &str,
    out: &mut Vec<(String, serde_json::Value)>,
    owner: &str,
) {
    if let Some(object) = value.as_object() {
        if object.get("kind").and_then(|kind| kind.as_str()) == Some("instance")
            && object.get("component").and_then(|id| id.as_str()) == Some(component)
        {
            out.push((owner.to_owned(), value.clone()));
        }
        for child in object.values() {
            json_instances(child, component, out, owner)
        }
    } else if let Some(array) = value.as_array() {
        for child in array {
            json_instances(child, component, out, owner)
        }
    }
}

fn link_resource_effect(
    files: &Files,
    model: &mut m::SourceModel,
    effect: &ResourceEffect,
    catalogs: &[crate::message_namespace::Catalog],
) {
    let mut matches = Vec::new();
    for component in &model.components {
        if let Ok(value) = serde_json::to_value(component) {
            json_instances(&value, &effect.child, &mut matches, &component.id);
        }
    }
    if matches.len() != 1 {
        return;
    }
    let (owner_id, instance) = matches.remove(0);
    let Some(owner_index) = model
        .components
        .iter()
        .position(|component| component.id == owner_id)
    else {
        return;
    };
    let location = instance
        .get("location")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let file_name = location
        .get("file")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_owned();
    let line = location
        .get("line")
        .and_then(|value| value.as_u64())
        .unwrap_or(0) as usize;
    let Some(file) = files.get(&file_name) else {
        return;
    };

    let mut success_settle: BTreeMap<String, m::Expr> = BTreeMap::new();
    if let Some(prop) = &effect.failure_prop {
        if instance
            .get("props")
            .and_then(|props| props.get(prop))
            .is_none()
        {
            return;
        }
        let Some((element, callback)) = jsx_prop_at(files, file, line, &effect.child, prop) else {
            return;
        };
        let Some(mount) = mount_condition(file, element, &model.components[owner_index]) else {
            return;
        };
        let Some(updates) = callback_state_updates(
            files,
            file,
            &model.components[owner_index],
            callback,
            catalogs,
        ) else {
            return;
        };
        if updates.is_empty() || updates.len() > 8 {
            return;
        }
        let settle = updates;
        if let Some(success_prop) = &effect.success_prop
            && instance
                .get("props")
                .and_then(|props| props.get(success_prop))
                .is_some()
            && let Some((_, success_callback)) =
                jsx_prop_at(files, file, line, &effect.child, success_prop)
            && let Some(updates) = callback_state_updates(
                files,
                file,
                &model.components[owner_index],
                success_callback,
                catalogs,
            )
        {
            success_settle = updates;
        }
        apply_resource_settlement(model, owner_index, effect, mount, settle, success_settle);
    }
}

fn resolved_component_id(files: &Files, file: &File, open: Ast<'_>) -> Option<String> {
    let tag = file.name(open, "name")?;
    if file.functions().iter().any(|(name, _)| *name == tag) {
        return Some(format!("{}#{tag}", file.path));
    }
    let (target, export) = symbol(files, file, tag)?;
    Some(format!("{}#{export}", target.path))
}

fn jsx_attribute_named<'a>(file: &File, open: Ast<'a>, prop: &str) -> Option<Ast<'a>> {
    children(open).into_iter().find(|node| {
        node.kind() == "jsx_attribute" && first(*node).is_some_and(|name| file.text(name) == prop)
    })
}

fn jsx_prop_at<'a>(
    files: &Files,
    file: &'a File,
    line: usize,
    component: &str,
    prop: &str,
) -> Option<(Ast<'a>, Ast<'a>)> {
    let mut elements = Vec::new();
    collect_jsx_elements(file.tree.root_node(), &mut elements);
    for element in elements {
        if file.loc(element).line != line as u32 {
            continue;
        }
        let tag = if element.kind() == "jsx_self_closing_element" {
            element
        } else {
            field(element, "open_tag")?
        };
        if resolved_component_id(files, file, tag).as_deref() != Some(component) {
            continue;
        }
        let attribute = jsx_attribute_named(file, tag, prop)?;
        let value = field(attribute, "value")
            .or_else(|| nth(attribute, 1))
            .map(unwrap_expr)?;
        return Some((element, value));
    }
    None
}

fn collect_jsx_elements<'a>(node: Ast<'a>, out: &mut Vec<Ast<'a>>) {
    if matches!(node.kind(), "jsx_element" | "jsx_self_closing_element") {
        out.push(node)
    }
    for child in children(node) {
        collect_jsx_elements(child, out)
    }
}

fn mount_condition(file: &File, element: Ast<'_>, component: &m::Component) -> Option<m::Expr> {
    let mut condition = None;
    let mut node = element;
    while let Some(parent) = node.parent() {
        if parent.kind() == "ternary_expression" {
            let consequence = field(parent, "consequence")?;
            if consequence.end_byte() < element.start_byte()
                || consequence.start_byte() > element.start_byte()
            {
                // Effects in the negative arm are outside the documented proof.
                return None;
            }
            let part = slot_condition(file, field(parent, "condition")?, component)?;
            condition = Some(match condition {
                None => part,
                Some(existing) => m::Expr::Binary {
                    operator: "&&".into(),
                    left: Box::new(part),
                    right: Box::new(existing),
                },
            });
        }
        if matches!(
            parent.kind(),
            "function_declaration" | "arrow_function" | "function"
        ) {
            break;
        }
        node = parent;
    }
    condition
}

fn slot_condition(file: &File, node: Ast<'_>, component: &m::Component) -> Option<m::Expr> {
    let node = unwrap_expr(node);
    if node.kind() == "binary_expression"
        && field(node, "operator").map(|op| file.text(op)) == Some("&&")
    {
        return Some(m::Expr::Binary {
            operator: "&&".into(),
            left: Box::new(slot_condition(file, field(node, "left")?, component)?),
            right: Box::new(slot_condition(file, field(node, "right")?, component)?),
        });
    }
    let mut path = Vec::new();
    let mut current = node;
    while current.kind() == "member_expression" {
        path.push(file.name(current, "property")?.to_owned());
        current = unwrap_expr(field(current, "object")?);
    }
    if current.kind() != "identifier" {
        return None;
    }
    let root = file.text(current);
    if !component.slots.iter().any(|slot| slot.name == root) {
        return None;
    }
    path.reverse();
    Some(m::Expr::Slot {
        slot: format!("{}.{root}", component.id),
        path,
    })
}
