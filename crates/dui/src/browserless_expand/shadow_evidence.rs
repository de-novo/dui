//! Owns the bounds and shape checks on the shadow roots an executor reports.

use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

// The worker witnesses object identity and slot order. Check the selected
// tree independently before using it for either proof or layout feedback.
const SHADOW_ROOT_NODE_LIMIT: u64 = 2048;
const SHADOW_DOCUMENT_NODE_LIMIT: u64 = 16384;
const SHADOW_LIGHT_CHILD_LIMIT: u64 = 16384;
const SHADOW_TEXT_CHAR_LIMIT: usize = 65536;
const SHADOW_SHEET_LIMIT: u64 = 64;
const SHADOW_SHEET_CHAR_LIMIT: usize = 1024 * 1024;
const SHADOW_SHEET_TOTAL_CHAR_LIMIT: usize = 4 * 1024 * 1024;

pub(super) fn shadow_evidence_invalid() -> String {
    "execution-proof-missing: shadow boundary evidence is inconsistent with the selected document"
        .to_owned()
}

fn shadow_object<'a>(value: &'a Value, allowed: &[&str]) -> Option<&'a Map<String, Value>> {
    let object = value.as_object()?;
    object
        .keys()
        .all(|key| allowed.contains(&key.as_str()))
        .then_some(object)
}

pub(super) fn shadow_u64(object: &Map<String, Value>, key: &str) -> Option<u64> {
    object.get(key).and_then(Value::as_u64)
}

pub(super) fn shadow_string<'a>(object: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    object.get(key).and_then(Value::as_str)
}

#[derive(Default)]
struct ShadowTreeFacts {
    nodes: u64,
    slots: u64,
    nested_hosts: u64,
    style_owners: u64,
    paths: BTreeMap<String, ShadowNodeInfo>,
    slot_paths: Vec<String>,
    sheet_owner_paths: Vec<String>,
}

struct ShadowNodeInfo {
    tag: String,
    slot_name: Option<String>,
}

fn shadow_stylesheet_owner(tag: &str, attributes: Option<&Map<String, Value>>) -> bool {
    if tag == "style" {
        return true;
    }
    if tag != "link" {
        return false;
    }
    attributes
        .and_then(|attributes| attributes.get("rel"))
        .and_then(Value::as_str)
        .is_some_and(|rel| {
            rel.split_ascii_whitespace()
                .any(|part| part.eq_ignore_ascii_case("stylesheet"))
        })
}

fn validate_shadow_text(
    node: &Value,
    facts: &mut ShadowTreeFacts,
    document_nodes: &mut u64,
) -> Result<(), String> {
    if shadow_object(node, &["kind", "value", "childIndex"]).is_none()
        || node["kind"] != "text"
        || !node["value"].is_string()
        || node["childIndex"].as_u64().is_none()
        || node["value"]
            .as_str()
            .is_none_or(|value| value.chars().count() > SHADOW_TEXT_CHAR_LIMIT)
    {
        return Err(shadow_evidence_invalid());
    }
    facts.nodes += 1;
    *document_nodes += 1;
    if facts.nodes > SHADOW_ROOT_NODE_LIMIT || *document_nodes > SHADOW_DOCUMENT_NODE_LIMIT {
        return Err(shadow_evidence_invalid());
    }
    Ok(())
}

fn validate_shadow_node_list(
    children: &[Value],
    parent_path: &str,
    facts: &mut ShadowTreeFacts,
    document_nodes: &mut u64,
) -> Result<(), String> {
    let mut ordinals = BTreeMap::<String, u64>::new();
    let mut previous_child_index = None;
    for child in children {
        let child_index = child["childIndex"]
            .as_u64()
            .ok_or_else(shadow_evidence_invalid)?;
        if previous_child_index.is_some_and(|previous| child_index <= previous) {
            return Err(shadow_evidence_invalid());
        }
        previous_child_index = Some(child_index);
        match child["kind"].as_str() {
            Some("text") => validate_shadow_text(child, facts, document_nodes)?,
            Some("element") => {
                let tag = child["tag"]
                    .as_str()
                    .filter(|tag| !tag.is_empty())
                    .ok_or_else(shadow_evidence_invalid)?;
                let ordinal = ordinals.entry(tag.to_owned()).or_insert(0);
                *ordinal += 1;
                let path = if parent_path.is_empty() {
                    format!("/{tag}[{ordinal}]")
                } else {
                    format!("{parent_path}/{tag}[{ordinal}]")
                };
                validate_shadow_element(child, &path, facts, document_nodes)?;
            }
            _ => return Err(shadow_evidence_invalid()),
        }
    }
    Ok(())
}

fn validate_shadow_element(
    node: &Value,
    expected_path: &str,
    facts: &mut ShadowTreeFacts,
    document_nodes: &mut u64,
) -> Result<(), String> {
    let object = shadow_object(
        node,
        &[
            "kind",
            "tag",
            "attributes",
            "control",
            "popover",
            "shadowPath",
            "shadowBoundary",
            "timeDependent",
            "children",
            "childIndex",
        ],
    )
    .ok_or_else(shadow_evidence_invalid)?;
    let tag = shadow_string(object, "tag")
        .filter(|tag| !tag.is_empty())
        .ok_or_else(shadow_evidence_invalid)?;
    let attributes = object
        .get("attributes")
        .and_then(Value::as_object)
        .filter(|attributes| attributes.values().all(Value::is_string))
        .ok_or_else(shadow_evidence_invalid)?;
    if object.get("shadowPath").and_then(Value::as_str) != Some(expected_path)
        || object
            .get("timeDependent")
            .is_some_and(|value| !value.is_boolean())
        || object
            .get("control")
            .is_some_and(|value| !value.is_object())
        || object
            .get("popover")
            .is_some_and(|value| !value.is_object())
    {
        return Err(shadow_evidence_invalid());
    }
    facts.nodes += 1;
    *document_nodes += 1;
    if facts.nodes > SHADOW_ROOT_NODE_LIMIT || *document_nodes > SHADOW_DOCUMENT_NODE_LIMIT {
        return Err(shadow_evidence_invalid());
    }
    if tag == "slot" {
        facts.slots += 1;
        facts.slot_paths.push(expected_path.to_owned());
    }
    if matches!(tag, "style" | "link") {
        facts.style_owners += 1;
    }
    if shadow_stylesheet_owner(tag, Some(attributes)) {
        facts.sheet_owner_paths.push(expected_path.to_owned());
    }
    if facts
        .paths
        .insert(
            expected_path.to_owned(),
            ShadowNodeInfo {
                tag: tag.to_owned(),
                slot_name: attributes
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            },
        )
        .is_some()
    {
        return Err(shadow_evidence_invalid());
    }
    if let Some(boundary) = object.get("shadowBoundary") {
        facts.nested_hosts += 1;
        validate_shadow_boundary(node, boundary, document_nodes)?;
    }
    let children = object
        .get("children")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    validate_shadow_node_list(children, expected_path, facts, document_nodes)
}

struct ShadowLightChild {
    kind: String,
    slot_name: Option<String>,
}

fn shadow_light_children(host: &Value) -> Result<BTreeMap<u64, ShadowLightChild>, String> {
    let children = host["children"]
        .as_array()
        .ok_or_else(shadow_evidence_invalid)?;
    let mut out = BTreeMap::new();
    let mut previous_child_index = None;
    for child in children {
        let index = child["childIndex"]
            .as_u64()
            .ok_or_else(shadow_evidence_invalid)?;
        if previous_child_index.is_some_and(|previous| index <= previous) {
            return Err(shadow_evidence_invalid());
        }
        previous_child_index = Some(index);
        let kind = child["kind"]
            .as_str()
            .filter(|kind| matches!(*kind, "element" | "text"))
            .ok_or_else(shadow_evidence_invalid)?;
        let slot_name = if kind == "element" {
            child["attributes"]
                .as_object()
                .and_then(|attributes| attributes.get("slot"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        } else {
            None
        };
        if out
            .insert(
                index,
                ShadowLightChild {
                    kind: kind.to_owned(),
                    slot_name,
                },
            )
            .is_some()
        {
            return Err(shadow_evidence_invalid());
        }
    }
    Ok(out)
}

fn validate_shadow_slots(
    boundary: &Map<String, Value>,
    facts: &ShadowTreeFacts,
    light_children: &BTreeMap<u64, ShadowLightChild>,
) -> Result<(), String> {
    let slots = boundary
        .get("slotAssignments")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    if slots.len() as u64 != facts.slots || slots.len() != facts.slot_paths.len() {
        return Err(shadow_evidence_invalid());
    }
    let slot_assignment =
        shadow_string(boundary, "slotAssignment").ok_or_else(shadow_evidence_invalid)?;
    let mut actual: Vec<Vec<u64>> = Vec::with_capacity(slots.len());
    let mut assigned_once = BTreeSet::new();
    for (position, slot) in slots.iter().enumerate() {
        let object = shadow_object(slot, &["path", "name", "assigned"])
            .ok_or_else(shadow_evidence_invalid)?;
        let path = shadow_string(object, "path").ok_or_else(shadow_evidence_invalid)?;
        let info = facts.paths.get(path).ok_or_else(shadow_evidence_invalid)?;
        if facts.slot_paths[position] != path || info.tag != "slot" {
            return Err(shadow_evidence_invalid());
        }
        let name = shadow_string(object, "name").ok_or_else(shadow_evidence_invalid)?;
        if name != info.slot_name.as_deref().unwrap_or("") {
            return Err(shadow_evidence_invalid());
        }
        let assigned = object
            .get("assigned")
            .and_then(Value::as_array)
            .ok_or_else(shadow_evidence_invalid)?;
        let mut indexes = Vec::with_capacity(assigned.len());
        let mut previous = None;
        for entry in assigned {
            let entry = shadow_object(entry, &["kind", "lightIndex"])
                .ok_or_else(shadow_evidence_invalid)?;
            let kind = shadow_string(entry, "kind").ok_or_else(shadow_evidence_invalid)?;
            let index = shadow_u64(entry, "lightIndex").ok_or_else(shadow_evidence_invalid)?;
            if index >= SHADOW_LIGHT_CHILD_LIMIT
                || previous.is_some_and(|previous| index <= previous)
                || !assigned_once.insert(index)
            {
                return Err(shadow_evidence_invalid());
            }
            previous = Some(index);
            let child = light_children
                .get(&index)
                .ok_or_else(shadow_evidence_invalid)?;
            if child.kind != kind {
                return Err(shadow_evidence_invalid());
            }
            indexes.push(index);
        }
        actual.push(indexes);
    }

    if slot_assignment == "manual" {
        return Ok(());
    }
    if slot_assignment != "named" {
        return Err(shadow_evidence_invalid());
    }
    let mut first_by_name = BTreeMap::<String, usize>::new();
    for (position, slot) in slots.iter().enumerate() {
        let name = slot["name"].as_str().ok_or_else(shadow_evidence_invalid)?;
        first_by_name.entry(name.to_owned()).or_insert(position);
    }
    let mut expected = vec![Vec::new(); slots.len()];
    for (index, child) in light_children {
        let target = if child.kind == "text" {
            first_by_name.get("")
        } else {
            match child.slot_name.as_deref().filter(|name| !name.is_empty()) {
                Some(name) => first_by_name.get(name),
                None => first_by_name.get(""),
            }
        };
        if let Some(target) = target {
            expected[*target].push(*index);
        }
    }
    if expected != actual {
        return Err(shadow_evidence_invalid());
    }
    Ok(())
}

fn validate_shadow_stylesheets(
    boundary: &Map<String, Value>,
    facts: &ShadowTreeFacts,
) -> Result<(), String> {
    let sheets = boundary
        .get("styleSheets")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    if sheets.len() as u64 > SHADOW_SHEET_LIMIT {
        return Err(shadow_evidence_invalid());
    }
    let adopted = shadow_u64(boundary, "adoptedSheets").ok_or_else(shadow_evidence_invalid)?;
    let mut adopted_seen = 0u64;
    let mut tree_owners = Vec::new();
    let mut total_chars = 0usize;
    let mut adopted_started = false;
    for sheet in sheets {
        let object = shadow_object(
            sheet,
            &[
                "kind",
                "ownerPath",
                "href",
                "media",
                "disabled",
                "status",
                "cssText",
                "reason",
            ],
        )
        .ok_or_else(shadow_evidence_invalid)?;
        let kind = shadow_string(object, "kind").ok_or_else(shadow_evidence_invalid)?;
        if !matches!(kind, "style" | "link" | "adopted")
            || !object.get("disabled").is_some_and(Value::is_boolean)
            || object.get("media").is_some_and(|media| !media.is_string())
        {
            return Err(shadow_evidence_invalid());
        }
        if kind == "adopted" {
            adopted_started = true;
            adopted_seen += 1;
            if object.contains_key("ownerPath") || object.contains_key("href") {
                return Err(shadow_evidence_invalid());
            }
        } else {
            if adopted_started {
                return Err(shadow_evidence_invalid());
            }
            let owner = shadow_string(object, "ownerPath").ok_or_else(shadow_evidence_invalid)?;
            let info = facts.paths.get(owner).ok_or_else(shadow_evidence_invalid)?;
            if info.tag != kind {
                return Err(shadow_evidence_invalid());
            }
            if kind == "link" {
                if !object.get("href").is_some_and(Value::is_string) {
                    return Err(shadow_evidence_invalid());
                }
            } else if object.contains_key("href") {
                return Err(shadow_evidence_invalid());
            }
            tree_owners.push(owner.to_owned());
        }
        match shadow_string(object, "status").ok_or_else(shadow_evidence_invalid)? {
            "readable" => {
                let css = shadow_string(object, "cssText").ok_or_else(shadow_evidence_invalid)?;
                let chars = css.chars().count();
                if chars > SHADOW_SHEET_CHAR_LIMIT || object.contains_key("reason") {
                    return Err(shadow_evidence_invalid());
                }
                total_chars += chars;
                if total_chars > SHADOW_SHEET_TOTAL_CHAR_LIMIT {
                    return Err(shadow_evidence_invalid());
                }
            }
            "failed" | "unreadable" => {
                if object.contains_key("cssText")
                    || object
                        .get("reason")
                        .and_then(Value::as_str)
                        .is_none_or(str::is_empty)
                {
                    return Err(shadow_evidence_invalid());
                }
            }
            _ => return Err(shadow_evidence_invalid()),
        }
    }
    if adopted_seen != adopted || tree_owners != facts.sheet_owner_paths {
        return Err(shadow_evidence_invalid());
    }
    Ok(())
}

/// The root is one unnamed slot that shows every light child.
fn validate_default_slot(
    boundary: &Map<String, Value>,
    facts: &ShadowTreeFacts,
    light_children: &BTreeMap<u64, ShadowLightChild>,
) -> Result<(), String> {
    if facts.nodes != 1
        || facts.slots != 1
        || facts.nested_hosts != 0
        || facts.style_owners != 0
        || shadow_u64(boundary, "adoptedSheets") != Some(0)
        || !boundary
            .get("styleSheets")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
    {
        return Err(shadow_evidence_invalid());
    }
    let children = boundary["children"]
        .as_array()
        .ok_or_else(shadow_evidence_invalid)?;
    let [slot] = children.as_slice() else {
        return Err(shadow_evidence_invalid());
    };
    if slot["tag"] != "slot"
        || !slot["attributes"].as_object().is_some_and(Map::is_empty)
        || !slot["children"].as_array().is_some_and(Vec::is_empty)
    {
        return Err(shadow_evidence_invalid());
    }
    let light_count =
        shadow_u64(boundary, "lightChildCount").ok_or_else(shadow_evidence_invalid)?;
    if light_count as usize != light_children.len()
        || light_count > SHADOW_LIGHT_CHILD_LIMIT
        || !light_children
            .keys()
            .enumerate()
            .all(|(index, child_index)| *child_index == index as u64)
    {
        return Err(shadow_evidence_invalid());
    }
    let assignments = boundary["slotAssignments"]
        .as_array()
        .ok_or_else(shadow_evidence_invalid)?;
    let [assignment] = assignments.as_slice() else {
        return Err(shadow_evidence_invalid());
    };
    let assigned = assignment["assigned"]
        .as_array()
        .ok_or_else(shadow_evidence_invalid)?;
    if assignment["name"] != ""
        || assigned.len() as u64 != light_count
        || assigned.len() != light_children.len()
        || !assigned
            .iter()
            .zip(light_children.iter())
            .all(|(entry, (index, child))| {
                entry["lightIndex"].as_u64() == Some(*index)
                    && (child.kind == "text"
                        || child.slot_name.as_deref().is_none_or(str::is_empty))
            })
        || boundary
            .get("assigned")
            .is_some_and(|count| count.as_u64() != Some(assigned.len() as u64))
    {
        return Err(shadow_evidence_invalid());
    }
    Ok(())
}

/// The root is one empty live region, and the host has no content.
fn validate_empty_live_region(
    host: &Value,
    boundary: &Map<String, Value>,
    facts: &ShadowTreeFacts,
    light_children: &BTreeMap<u64, ShadowLightChild>,
) -> Result<(), String> {
    if facts.nodes != 1
        || facts.slots != 0
        || facts.nested_hosts != 0
        || facts.style_owners != 0
        || shadow_u64(boundary, "adoptedSheets") != Some(0)
        || shadow_u64(boundary, "lightChildCount") != Some(0)
        || !light_children.is_empty()
        || host["children"]
            .as_array()
            .is_none_or(|children| !children.is_empty())
    {
        return Err(shadow_evidence_invalid());
    }
    let region = shadow_object(
        boundary.get("region").ok_or_else(shadow_evidence_invalid)?,
        &["live", "role", "empty", "absolute", "zeroClip", "contained"],
    )
    .ok_or_else(shadow_evidence_invalid)?;
    if !matches!(shadow_string(region, "live"), Some("polite" | "assertive"))
        || !matches!(shadow_string(region, "role"), Some("status" | "alert"))
        || ["empty", "absolute", "zeroClip", "contained"]
            .iter()
            .any(|key| region[*key] != true)
    {
        return Err(shadow_evidence_invalid());
    }
    Ok(())
}

fn validate_shadow_projection(
    host: &Value,
    boundary: &Map<String, Value>,
    facts: &ShadowTreeFacts,
    light_children: &BTreeMap<u64, ShadowLightChild>,
) -> Result<(), String> {
    match shadow_string(boundary, "projection").ok_or_else(shadow_evidence_invalid)? {
        "represented" => Ok(()),
        "default-slot" => validate_default_slot(boundary, facts, light_children),
        "empty-live-region" => validate_empty_live_region(host, boundary, facts, light_children),
        _ => Err(shadow_evidence_invalid()),
    }
}

/// A closed root shows only that it exists.
fn validate_closed_boundary(object: &Map<String, Value>) -> Result<(), String> {
    if shadow_string(object, "projection") != Some("omitted")
        || shadow_string(object, "omittedCause") != Some("closed")
        || object.keys().any(|key| {
            !matches!(
                key.as_str(),
                "version" | "mode" | "slotAssignment" | "projection" | "omittedCause" | "reason"
            )
        })
    {
        return Err(shadow_evidence_invalid());
    }
    Ok(())
}

/// An open root the worker left out has counts and the cause, but no content.
fn validate_omitted_boundary(object: &Map<String, Value>) -> Result<(), String> {
    let has_content = [
        "children",
        "slotAssignments",
        "styleSheets",
        "region",
        "assigned",
    ]
    .iter()
    .any(|key| object.contains_key(*key));
    let cause_agrees = match shadow_string(object, "omittedCause") {
        Some("truncated") => object.get("truncated") == Some(&Value::Bool(true)),
        Some("unsupported") => !object.contains_key("truncated"),
        _ => false,
    };
    if has_content || !cause_agrees {
        return Err(shadow_evidence_invalid());
    }
    Ok(())
}

fn validate_shadow_boundary(
    host: &Value,
    boundary: &Value,
    document_nodes: &mut u64,
) -> Result<(), String> {
    let object = shadow_object(
        boundary,
        &[
            "version",
            "mode",
            "slotAssignment",
            "projection",
            "omittedCause",
            "reason",
            "nodes",
            "slots",
            "nestedHosts",
            "styleOwners",
            "adoptedSheets",
            "lightChildCount",
            "children",
            "slotAssignments",
            "styleSheets",
            "assigned",
            "region",
            "truncated",
        ],
    )
    .ok_or_else(shadow_evidence_invalid)?;
    if shadow_u64(object, "version") != Some(1)
        || !matches!(
            shadow_string(object, "slotAssignment"),
            Some("named" | "manual")
        )
    {
        return Err(shadow_evidence_invalid());
    }
    match shadow_string(object, "mode") {
        Some("closed") => return validate_closed_boundary(object),
        Some("open") => {}
        _ => return Err(shadow_evidence_invalid()),
    }
    let projection = shadow_string(object, "projection").ok_or_else(shadow_evidence_invalid)?;
    for key in [
        "nodes",
        "slots",
        "nestedHosts",
        "styleOwners",
        "adoptedSheets",
        "lightChildCount",
    ] {
        if shadow_u64(object, key).is_none() {
            return Err(shadow_evidence_invalid());
        }
    }
    if shadow_u64(object, "lightChildCount").is_some_and(|count| count > SHADOW_LIGHT_CHILD_LIMIT) {
        return Err(shadow_evidence_invalid());
    }
    if projection == "omitted" {
        return validate_omitted_boundary(object);
    }
    if object.contains_key("omittedCause")
        || object.contains_key("reason")
        || object.get("truncated") == Some(&Value::Bool(true))
    {
        return Err(shadow_evidence_invalid());
    }
    let children = object
        .get("children")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    let mut facts = ShadowTreeFacts::default();
    validate_shadow_node_list(children, "", &mut facts, document_nodes)?;
    if facts.nodes != shadow_u64(object, "nodes").ok_or_else(shadow_evidence_invalid)?
        || facts.slots != shadow_u64(object, "slots").ok_or_else(shadow_evidence_invalid)?
        || facts.nested_hosts
            != shadow_u64(object, "nestedHosts").ok_or_else(shadow_evidence_invalid)?
        || facts.style_owners
            != shadow_u64(object, "styleOwners").ok_or_else(shadow_evidence_invalid)?
    {
        return Err(shadow_evidence_invalid());
    }
    let light_children = shadow_light_children(host)?;
    if shadow_u64(object, "lightChildCount").ok_or_else(shadow_evidence_invalid)?
        != light_children.len() as u64
    {
        return Err(shadow_evidence_invalid());
    }
    validate_shadow_slots(object, &facts, &light_children)?;
    validate_shadow_stylesheets(object, &facts)?;
    validate_shadow_projection(host, object, &facts, &light_children)
}

fn validate_light_shadow_boundaries(
    node: &Value,
    light_hosts: &mut u64,
    document_nodes: &mut u64,
) -> Result<(), String> {
    if node["kind"] != "element" {
        return Ok(());
    }
    if let Some(boundary) = node.get("shadowBoundary") {
        *light_hosts += 1;
        validate_shadow_boundary(node, boundary, document_nodes)?;
    }
    if let Some(children) = node["children"].as_array() {
        for child in children {
            validate_light_shadow_boundaries(child, light_hosts, document_nodes)?;
        }
    }
    Ok(())
}

pub(super) fn validate_shadow_boundaries(execution: &Value) -> Result<(), String> {
    let mut light_hosts = 0u64;
    let mut document_nodes = 0u64;
    validate_light_shadow_boundaries(&execution["tree"], &mut light_hosts, &mut document_nodes)?;
    if let Some(count) = execution.pointer("/documentScripts/shadowHostCount")
        && count.as_u64() != Some(light_hosts)
    {
        return Err(
            "execution-proof-missing: shadow tree omitted from the selected document".to_owned(),
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_shadow_boundaries;
    use serde_json::{Value, json};

    #[test]
    fn shadow_witness_matches_the_selected_children_and_document_count() {
        let valid = json!({
            "documentScripts":{"shadowHostCount":1},
            "tree":{"kind":"element","children":[
                {"kind":"element","tag":"main","attributes":{},"children":[
                    {"kind":"text","value":"A","childIndex":0},
                    {"kind":"element","tag":"span","attributes":{},"children":[],"childIndex":1}
                ],
                "shadowBoundary":{
                    "version":1,"mode":"open","slotAssignment":"named","projection":"default-slot",
                    "nodes":1,"slots":1,"nestedHosts":0,"adoptedSheets":0,"styleOwners":0,"lightChildCount":2,
                    "children":[{"kind":"element","tag":"slot","attributes":{},"shadowPath":"/slot[1]","children":[],"childIndex":0}],
                    "slotAssignments":[{"path":"/slot[1]","name":"","assigned":[
                        {"kind":"text","lightIndex":0},
                        {"kind":"element","lightIndex":1}
                    ]}],
                    "styleSheets":[],"assigned":2
                }}
            ]}
        });
        assert!(validate_shadow_boundaries(&valid).is_ok());
        let mut weaker = valid.clone();
        weaker["tree"]["children"][0]["shadowBoundary"]["projection"] = json!("represented");
        assert!(validate_shadow_boundaries(&weaker).is_ok());
        for (field, value) in [
            ("version", json!(2)),
            ("assigned", json!(1)),
            ("mode", json!("closed")),
            ("nestedHosts", json!(1)),
            ("adoptedSheets", json!(1)),
            ("styleOwners", json!(1)),
            ("nodes", json!(2)),
            ("slots", json!(0)),
            ("lightChildCount", json!(3)),
            ("truncated", json!(true)),
        ] {
            let mut bad = valid.clone();
            bad["tree"]["children"][0]["shadowBoundary"][field] = value;
            assert!(validate_shadow_boundaries(&bad).is_err(), "{field}");
        }
        for (path, value) in [("/slot[2]", Value::Null), ("/slot[1]", json!("named"))] {
            let mut bad = valid.clone();
            if value.is_null() {
                bad["tree"]["children"][0]["shadowBoundary"]["slotAssignments"][0]["path"] =
                    json!(path);
            } else {
                bad["tree"]["children"][0]["shadowBoundary"]["slotAssignments"][0]["name"] = value;
            }
            assert!(validate_shadow_boundaries(&bad).is_err());
        }
        let mut bad = valid.clone();
        bad["tree"]["children"][0]["shadowBoundary"]["slotAssignments"][0]["assigned"]
            .as_array_mut()
            .expect("assigned")
            .reverse();
        assert!(validate_shadow_boundaries(&bad).is_err());
        let mut bad = valid.clone();
        bad["tree"]["children"][0]["shadowBoundary"]["children"][0]["shadowPath"] =
            json!("/slot[2]");
        assert!(validate_shadow_boundaries(&bad).is_err());
        let mut bad = valid.clone();
        bad["tree"]["children"][0]["shadowBoundary"]["children"][0]["shippedXpath"] =
            json!("/html[1]/body[1]/main[1]");
        assert!(validate_shadow_boundaries(&bad).is_err());
        // The root lost an element, or a text, that the worker counted.
        for lost in [
            json!({"kind":"element","tag":"b","attributes":{},"shadowPath":"/b[1]","children":[],"childIndex":1}),
            json!({"kind":"text","value":"","childIndex":1}),
        ] {
            let mut full = weaker.clone();
            let boundary = &mut full["tree"]["children"][0]["shadowBoundary"];
            boundary["nodes"] = json!(2);
            let mut bad = full.clone();
            let boundary = &mut full["tree"]["children"][0]["shadowBoundary"];
            boundary["children"]
                .as_array_mut()
                .expect("children")
                .push(lost);
            assert!(validate_shadow_boundaries(&full).is_ok());
            assert!(validate_shadow_boundaries(&bad).is_err());
            bad["tree"]["children"][0]["shadowBoundary"]["nodes"] = json!(1);
            assert!(validate_shadow_boundaries(&bad).is_ok());
        }
        let mut bad = valid.clone();
        bad["documentScripts"]["shadowHostCount"] = json!(2);
        assert!(validate_shadow_boundaries(&bad).is_err());
        let mut bad = valid;
        bad["tree"]["children"][0]["children"][1]["attributes"]["slot"] = json!("named");
        assert!(validate_shadow_boundaries(&bad).is_err());
    }

    #[test]
    fn closed_and_omitted_shadow_boundaries_are_explicitly_unknown_without_content() {
        let host = json!({"kind":"element","tag":"main","attributes":{},"children":[]});
        for boundary in [
            json!({"version":1,"mode":"closed","slotAssignment":"named","projection":"omitted","omittedCause":"closed"}),
            json!({"version":1,"mode":"open","slotAssignment":"named","projection":"omitted","omittedCause":"truncated","truncated":true,
                "nodes":2048,"slots":0,"nestedHosts":0,"styleOwners":0,"adoptedSheets":0,"lightChildCount":0}),
        ] {
            let mut bounded_host = host.clone();
            bounded_host["shadowBoundary"] = boundary;
            let report = json!({
                "documentScripts":{"shadowHostCount":1},
                "tree":{"kind":"element","children":[bounded_host]}
            });
            assert!(validate_shadow_boundaries(&report).is_ok(), "{report}");
        }
        let mut leaked_host = host;
        leaked_host["shadowBoundary"] = json!({
            "version":1,"mode":"closed","slotAssignment":"named","projection":"omitted","omittedCause":"closed",
            "children":[{"kind":"text","value":"secret","childIndex":0}]
        });
        let mut leaked = json!({
            "documentScripts":{"shadowHostCount":1},
            "tree":{"kind":"element","children":[leaked_host]}
        });
        assert!(validate_shadow_boundaries(&leaked).is_err());
        leaked["tree"]["children"][0]["shadowBoundary"] =
            json!({"version":1,"mode":"closed","slotAssignment":"named","projection":"omitted"});
        assert!(validate_shadow_boundaries(&leaked).is_err());
    }
}
