//! Owns the proof that an executed tree belongs to a mapped component.

use super::routes::{bound_screens_for_url, settled_url_matches_route};
use dui_core::source_model::{self as sm, Node, SourceModel};
use serde_json::{Map, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn normalized_evidence_file(file: &str, project: Option<&Path>) -> String {
    let mut text = file.replace('\\', "/");
    if let Some(project) = project {
        let mut prefixes = vec![project.to_string_lossy().replace('\\', "/")];
        if let Ok(canonical) = fs::canonicalize(project) {
            prefixes.push(canonical.to_string_lossy().replace('\\', "/"));
        }
        for prefix in prefixes {
            let prefix = prefix.trim_end_matches('/');
            if text == prefix {
                return String::new();
            }
            if let Some(stripped) = text.strip_prefix(&format!("{prefix}/")) {
                text = stripped.to_owned();
                break;
            }
        }
    }
    text.trim_start_matches("./")
        .trim_start_matches('/')
        .to_owned()
}

pub(super) fn normalized_model_file(file: &str, project: Option<&Path>) -> String {
    let raw = file.replace('\\', "/");
    let Some(project) = project else {
        return raw.trim_start_matches("./").to_owned();
    };
    if project.join(&raw).is_file() {
        return raw.trim_start_matches("./").to_owned();
    }
    let project_text = project.to_string_lossy().replace('\\', "/");
    let mut best: Option<String> = None;
    let parts: Vec<&str> = project_text
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    for width in 1..=parts.len().min(4) {
        let suffix = parts[parts.len() - width..].join("/");
        if raw == suffix {
            best = Some(String::new());
        } else if let Some(stripped) = raw.strip_prefix(&format!("{suffix}/")) {
            best = Some(stripped.to_owned());
        }
    }
    best.unwrap_or(raw).trim_start_matches("./").to_owned()
}

fn source_path_in_project(
    project: Option<&Path>,
    location: &dui_core::source_model::Location,
) -> Option<PathBuf> {
    let project = project?;
    let direct = project.join(&location.file);
    if direct.is_file() {
        return Some(direct);
    }
    let normalized = normalized_model_file(&location.file, Some(project));
    let path = project.join(normalized);
    path.is_file().then_some(path)
}

pub(super) fn location_end_line(
    project: Option<&Path>,
    location: &dui_core::source_model::Location,
) -> u32 {
    let Some(path) = source_path_in_project(project, location) else {
        return location.line;
    };
    let Ok(bytes) = fs::read(path) else {
        return location.line;
    };
    let start = (location.start as usize).min(bytes.len());
    let end = (location.end as usize).min(bytes.len()).max(start);
    location.line
        + bytes[start..end]
            .iter()
            .filter(|byte| **byte == b'\n')
            .count() as u32
}

fn source_map_matches(
    provenance: &Map<String, Value>,
    location: &dui_core::source_model::Location,
    end_line: u32,
    project: Option<&Path>,
) -> bool {
    let Some(original) = provenance.get("original").and_then(Value::as_object) else {
        return false;
    };
    let (Some(file), Some(line)) = (
        original.get("file").and_then(Value::as_str),
        original.get("line").and_then(Value::as_u64),
    ) else {
        return false;
    };
    normalized_evidence_file(file, project) == normalized_model_file(&location.file, project)
        && line >= u64::from(location.line)
        && line <= u64::from(end_line)
}

fn data_source_location(value: &str) -> Option<(&str, u64)> {
    let (before_column, column) = value.rsplit_once(':')?;
    if column.parse::<u64>().is_err() {
        return None;
    }
    let (file, line) = before_column.rsplit_once(':')?;
    Some((file, line.parse::<u64>().ok()?))
}

fn component_name_is_unique(model: &SourceModel, component: &str) -> bool {
    let Some(component) = model.components.iter().find(|entry| entry.id == component) else {
        return false;
    };
    model
        .components
        .iter()
        .filter(|entry| entry.name == component.name)
        .count()
        == 1
}

fn component_marker_matches(
    provenance: &Map<String, Value>,
    model: &SourceModel,
    component_id: &str,
) -> bool {
    let Some(marker) = provenance.get("marker").and_then(Value::as_object) else {
        return false;
    };
    if marker.get("distance").and_then(Value::as_u64) != Some(0) {
        return false;
    }
    let (Some(attribute), Some(value)) = (
        marker.get("attribute").and_then(Value::as_str),
        marker.get("value").and_then(Value::as_str),
    ) else {
        return false;
    };
    let Some(component) = model
        .components
        .iter()
        .find(|entry| entry.id == component_id)
    else {
        return false;
    };
    matches!(attribute, "data-dui-component" | "data-component")
        && (value == component.id
            || value == format!("{}#{}", component.location.file, component.name)
            || (component_name_is_unique(model, component_id) && value == component.name))
}

fn marker_matches(
    provenance: &Map<String, Value>,
    model: &SourceModel,
    component_id: &str,
    location: &dui_core::source_model::Location,
    end_line: u32,
    project: Option<&Path>,
) -> bool {
    let Some(marker) = provenance.get("marker").and_then(Value::as_object) else {
        return false;
    };
    if marker.get("distance").and_then(Value::as_u64) != Some(0) {
        return false;
    }
    let (Some(attribute), Some(value)) = (
        marker.get("attribute").and_then(Value::as_str),
        marker.get("value").and_then(Value::as_str),
    ) else {
        return false;
    };
    let Some(component) = model
        .components
        .iter()
        .find(|entry| entry.id == component_id)
    else {
        return false;
    };
    if matches!(attribute, "data-dui-component" | "data-component") {
        return value == component.id
            || value == format!("{}#{}", component.location.file, component.name)
            || (component_name_is_unique(model, component_id) && value == component.name);
    }
    if attribute == "data-source"
        && let Some((file, line)) = data_source_location(value)
    {
        return normalized_evidence_file(file, project)
            == normalized_model_file(&location.file, project)
            && line >= u64::from(location.line)
            && line <= u64::from(end_line);
    }
    false
}

pub(super) fn execution_tree_has_root_proof(
    node: &Value,
    model: &SourceModel,
    component_id: &str,
    tag: Option<&str>,
    location: &dui_core::source_model::Location,
    end_line: u32,
    project: Option<&Path>,
) -> bool {
    if node.get("kind").and_then(Value::as_str) == Some("element")
        && tag.is_none_or(|expected| node.get("tag").and_then(Value::as_str) == Some(expected))
        && let Some(provenance) = node.get("provenance").and_then(Value::as_object)
        && ((tag.is_some()
            && marker_matches(provenance, model, component_id, location, end_line, project))
            || (tag.is_none() && component_marker_matches(provenance, model, component_id))
            || (tag.is_some() && source_map_matches(provenance, location, end_line, project)))
    {
        return true;
    }
    node.get("children")
        .and_then(Value::as_array)
        .is_some_and(|children| {
            children.iter().any(|child| {
                execution_tree_has_root_proof(
                    child,
                    model,
                    component_id,
                    tag,
                    location,
                    end_line,
                    project,
                )
            })
        })
}

fn tree_contains_element_tag(node: &Value, expected_tag: &str) -> bool {
    if node.get("kind").and_then(Value::as_str) == Some("element")
        && node.get("tag").and_then(Value::as_str) == Some(expected_tag)
    {
        return true;
    }
    node.get("children")
        .and_then(Value::as_array)
        .is_some_and(|children| {
            children
                .iter()
                .any(|child| tree_contains_element_tag(child, expected_tag))
        })
}

pub(super) fn intrinsic_dom_tag(element: &sm::Element) -> Option<&str> {
    if element.module.is_some()
        || element
            .tag
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_uppercase())
    {
        None
    } else {
        Some(element.tag.as_str())
    }
}

fn component_root_tag<'a>(model: &'a SourceModel, component_id: &str) -> Option<Option<&'a str>> {
    let component = model
        .components
        .iter()
        .find(|entry| entry.id == component_id)?;
    Some(match &component.root {
        Node::Element(root) => intrinsic_dom_tag(root),
        _ => None,
    })
}

pub(super) struct MountProofTarget<'a> {
    pub(super) component_id: &'a str,
    pub(super) tag: Option<&'a str>,
    pub(super) location: &'a dui_core::source_model::Location,
    pub(super) end_line: u32,
}

pub(super) fn entry_mount_proof(
    execution: &Value,
    tree: &Value,
    model: &SourceModel,
    target: &MountProofTarget<'_>,
    project: Option<&Path>,
    base_url: &str,
) -> bool {
    let MountProofTarget {
        component_id,
        tag,
        location,
        end_line,
    } = *target;
    if !settled_url_matches_route(execution, base_url) {
        return false;
    }
    let (_requested, bound_screens) = bound_screens_for_url(model, component_id, base_url);
    let screen_bound = !bound_screens.is_empty();
    let leaf_tag_present = tag.is_none_or(|expected| tree_contains_element_tag(tree, expected));
    execution
        .get("mount")
        .and_then(|mount| mount.get("addedElements"))
        .and_then(Value::as_array)
        .is_some_and(|elements| {
            elements.iter().any(|element| {
                let mounted_into_shell = element.get("parentWasShell").and_then(Value::as_bool)
                    == Some(true)
                    && (element.get("parentInitiallyEmpty").and_then(Value::as_bool) == Some(true)
                        || element
                            .get("parentInitiallyScriptOnly")
                            .and_then(Value::as_bool)
                            == Some(true)
                        || element
                            .get("parentInitialMarkupReplaced")
                            .and_then(Value::as_bool)
                            == Some(true))
                    && element.get("presentAtSettle").and_then(Value::as_bool) == Some(true);
                if !mounted_into_shell {
                    return false;
                }
                let mounted_tag = element.get("tag").and_then(Value::as_str);
                if screen_bound {
                    let matches_bound_root = bound_screens.iter().any(|screen| {
                        let Some(expected_mount_tag) = screen
                            .layout_chain
                            .first()
                            .map(|outer| component_root_tag(model, outer))
                            .unwrap_or(Some(tag))
                        else {
                            return false;
                        };
                        expected_mount_tag.is_none_or(|expected| mounted_tag == Some(expected))
                            && (screen.layout_chain.is_empty() || leaf_tag_present)
                    });
                    return matches_bound_root;
                }
                let tag_matches = tag.is_none_or(|expected| mounted_tag == Some(expected));
                if !tag_matches {
                    return false;
                }
                let Some(provenance) = element.get("provenance").and_then(Value::as_object) else {
                    return false;
                };
                marker_matches(provenance, model, component_id, location, end_line, project)
                    || (tag.is_some()
                        && source_map_matches(provenance, location, end_line, project))
            })
        })
}

pub(super) fn conflicting_component_marker(
    node: &Value,
    model: &SourceModel,
    component_id: &str,
) -> Option<String> {
    fn collect_markers(node: &Value, out: &mut Vec<String>) {
        if node.get("kind").and_then(Value::as_str) != Some("element") {
            return;
        }
        if let Some(attrs) = node.get("attributes").and_then(Value::as_object) {
            for key in ["data-dui-component", "data-component"] {
                if let Some(value) = attrs.get(key).and_then(Value::as_str)
                    && !value.is_empty()
                {
                    out.push(value.to_owned());
                }
            }
        }
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            for child in children {
                collect_markers(child, out);
            }
        }
    }
    let mut markers = Vec::new();
    collect_markers(node, &mut markers);
    if markers.is_empty() {
        return None;
    }
    let component = model
        .components
        .iter()
        .find(|entry| entry.id == component_id)?;
    let unique_name = component_name_is_unique(model, component_id);
    let matches_requested = markers.iter().any(|value| {
        value == &component.id
            || value == &format!("{}#{}", component.location.file, component.name)
            || (unique_name && value == &component.name)
    });
    if matches_requested {
        None
    } else {
        markers.into_iter().next()
    }
}
