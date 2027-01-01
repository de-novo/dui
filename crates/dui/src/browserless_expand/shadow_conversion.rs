//! Owns turning proven shadow roots into source-model content.

use super::{
    evidence_props::literal,
    node_conversion::NodeConverter,
    shadow_evidence::{shadow_evidence_invalid, shadow_string, shadow_u64},
};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

fn report_node_has_model_content(node: &Value) -> bool {
    match node.get("kind").and_then(Value::as_str) {
        Some("element") => true,
        Some("text") => node
            .get("value")
            .and_then(Value::as_str)
            .is_some_and(|value| !value.is_empty()),
        _ => false,
    }
}

fn visible_report_children(children: &[Value]) -> Vec<&Value> {
    children
        .iter()
        .filter(|child| report_node_has_model_content(child))
        .collect()
}

fn strip_shadow_source_provenance(converted: &mut Value) {
    if let Some(props) = converted.get_mut("props").and_then(Value::as_object_mut) {
        props.remove("data-dui-provenance-source");
        props.insert(
            "data-dui-provenance".into(),
            literal(Value::String("unmapped-runtime".to_owned())),
        );
        props.insert(
            "data-dui-provenance-confidence".into(),
            literal(Value::String("none".to_owned())),
        );
    }
}

fn collect_shadow_path_ids(
    raw: &Value,
    converted: &Value,
    paths: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    if raw.get("kind").and_then(Value::as_str) != Some("element") {
        return Ok(());
    }
    let path = raw
        .get("shadowPath")
        .and_then(Value::as_str)
        .ok_or_else(shadow_evidence_invalid)?;
    let id = converted
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(shadow_evidence_invalid)?;
    if paths.insert(path.to_owned(), id.to_owned()).is_some() {
        return Err(shadow_evidence_invalid());
    }
    let raw_children = raw
        .get("children")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    let visible = visible_report_children(raw_children);
    let converted_children = converted
        .get("children")
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)?;
    if visible.len() != converted_children.len() {
        return Err(shadow_evidence_invalid());
    }
    for (raw_child, converted_child) in visible.into_iter().zip(converted_children) {
        collect_shadow_path_ids(raw_child, converted_child, paths)?;
    }
    Ok(())
}

fn convert_shadow_stylesheet(
    sheet: &Value,
    path_ids: &BTreeMap<String, String>,
) -> Result<Value, String> {
    let object = sheet.as_object().ok_or_else(shadow_evidence_invalid)?;
    let mut out = Map::new();
    let kind = shadow_string(object, "kind").ok_or_else(shadow_evidence_invalid)?;
    out.insert("kind".into(), Value::String(kind.to_owned()));
    if let Some(owner_path) = object.get("ownerPath").and_then(Value::as_str) {
        let owner = path_ids
            .get(owner_path)
            .ok_or_else(shadow_evidence_invalid)?;
        out.insert("owner".into(), Value::String(owner.clone()));
    }
    if let Some(href) = object.get("href").and_then(Value::as_str) {
        out.insert("href".into(), Value::String(href.to_owned()));
    }
    if let Some(media) = object.get("media").and_then(Value::as_str)
        && !media.is_empty()
    {
        out.insert("media".into(), Value::String(media.to_owned()));
    }
    out.insert(
        "disabled".into(),
        Value::Bool(
            object
                .get("disabled")
                .and_then(Value::as_bool)
                .ok_or_else(shadow_evidence_invalid)?,
        ),
    );
    out.insert(
        "status".into(),
        Value::String(
            shadow_string(object, "status")
                .ok_or_else(shadow_evidence_invalid)?
                .to_owned(),
        ),
    );
    if let Some(css_text) = object.get("cssText").and_then(Value::as_str) {
        out.insert("cssText".into(), Value::String(css_text.to_owned()));
    }
    if let Some(reason) = object.get("reason").and_then(Value::as_str) {
        out.insert("reason".into(), Value::String(reason.to_owned()));
    }
    Ok(Value::Object(out))
}

fn convert_shadow_boundary(
    boundary: &Value,
    light_ids: &BTreeMap<u64, String>,
    converter: &mut NodeConverter<'_>,
) -> Result<Value, String> {
    let object = boundary.as_object().ok_or_else(shadow_evidence_invalid)?;
    let mut out = Map::new();
    for key in ["version", "mode", "slotAssignment", "projection"] {
        out.insert(
            key.into(),
            object
                .get(key)
                .cloned()
                .ok_or_else(shadow_evidence_invalid)?,
        );
    }
    if let Some(cause) = object.get("omittedCause") {
        out.insert("omittedCause".into(), cause.clone());
    }
    if let Some(reason) = object.get("reason").and_then(Value::as_str) {
        out.insert("reason".into(), Value::String(reason.to_owned()));
    }
    if object.get("projection").and_then(Value::as_str) == Some("omitted") {
        return Ok(Value::Object(out));
    }

    let mut children = Vec::new();
    let mut path_ids = BTreeMap::new();
    for raw_child in visible_report_children(array(object, "children")?) {
        let converted = convert_with_shadow_roots(raw_child, converter, true)?
            .ok_or_else(shadow_evidence_invalid)?;
        collect_shadow_path_ids(raw_child, &converted, &mut path_ids)?;
        children.push(converted);
    }
    let slots = array(object, "slotAssignments")?
        .iter()
        .map(|slot| convert_slot(slot, &path_ids, light_ids))
        .collect::<Result<Vec<_>, _>>()?;
    let sheets = array(object, "styleSheets")?
        .iter()
        .map(|sheet| convert_shadow_stylesheet(sheet, &path_ids))
        .collect::<Result<Vec<_>, _>>()?;
    out.insert("children".into(), Value::Array(children));
    out.insert("slots".into(), Value::Array(slots));
    out.insert("styleSheets".into(), Value::Array(sheets));
    Ok(Value::Object(out))
}

fn array<'v>(object: &'v Map<String, Value>, field: &str) -> Result<&'v Vec<Value>, String> {
    object
        .get(field)
        .and_then(Value::as_array)
        .ok_or_else(shadow_evidence_invalid)
}

/// Names the light nodes a slot shows. Text that has no model node is kept without a name.
fn convert_slot(
    slot: &Value,
    path_ids: &BTreeMap<String, String>,
    light_ids: &BTreeMap<u64, String>,
) -> Result<Value, String> {
    let slot = slot.as_object().ok_or_else(shadow_evidence_invalid)?;
    let path = shadow_string(slot, "path").ok_or_else(shadow_evidence_invalid)?;
    let slot_id = path_ids.get(path).ok_or_else(shadow_evidence_invalid)?;
    let mut assigned = Vec::new();
    for entry in array(slot, "assigned")? {
        let entry = entry.as_object().ok_or_else(shadow_evidence_invalid)?;
        let kind = shadow_string(entry, "kind").ok_or_else(shadow_evidence_invalid)?;
        let index = shadow_u64(entry, "lightIndex").ok_or_else(shadow_evidence_invalid)?;
        let mut converted = Map::new();
        converted.insert("kind".into(), Value::String(kind.to_owned()));
        if let Some(node_id) = light_ids.get(&index) {
            converted.insert("node".into(), Value::String(node_id.clone()));
        } else if kind == "element" {
            return Err(shadow_evidence_invalid());
        }
        assigned.push(Value::Object(converted));
    }
    Ok(json!({
        "slot": slot_id,
        "name": shadow_string(slot, "name").ok_or_else(shadow_evidence_invalid)?,
        "assigned": assigned,
    }))
}

/// Converts a node with the shadow roots inside it. A node without model content gives nothing.
pub(super) fn convert_with_shadow_roots(
    raw: &Value,
    converter: &mut NodeConverter<'_>,
    in_shadow: bool,
) -> Result<Option<Value>, String> {
    let Some(mut converted) = converter.convert(raw) else {
        return Ok(None);
    };
    attach_shadow_roots(raw, &mut converted, converter, in_shadow)?;
    Ok(Some(converted))
}

fn attach_shadow_roots(
    raw: &Value,
    converted: &mut Value,
    converter: &mut NodeConverter<'_>,
    in_shadow: bool,
) -> Result<(), String> {
    if in_shadow {
        strip_shadow_source_provenance(converted);
        if converter.styles_parts && !converted["props"]["part"].is_null() {
            converted["unresolvedStyle"] = json!([{
                "syntax": "stylesheet",
                "text": "::part()",
                "reason": "rules of the page for the parts of a shadow tree are not applied",
                "location": converted["location"],
            }]);
        }
    }
    if raw.get("kind").and_then(Value::as_str) != Some("element") {
        return Ok(());
    }
    let mut light_ids = BTreeMap::new();
    if let Some(raw_children) = raw.get("children").and_then(Value::as_array) {
        let visible = visible_report_children(raw_children);
        let converted_ids = converted
            .get("children")
            .and_then(Value::as_array)
            .ok_or_else(shadow_evidence_invalid)?
            .iter()
            .filter_map(|child| child.get("id").and_then(Value::as_str).map(str::to_owned))
            .collect::<Vec<_>>();
        if visible.len() != converted_ids.len() {
            return Err(shadow_evidence_invalid());
        }
        for (raw_child, converted_id) in visible.iter().zip(converted_ids.iter()) {
            if let Some(index) = raw_child.get("childIndex").and_then(Value::as_u64) {
                light_ids.insert(index, converted_id.clone());
            }
        }
        if let Some(converted_children) =
            converted.get_mut("children").and_then(Value::as_array_mut)
        {
            for (position, converted_child) in converted_children.iter_mut().enumerate() {
                attach_shadow_roots(visible[position], converted_child, converter, in_shadow)?;
            }
        }
    }
    if let Some(boundary) = raw.get("shadowBoundary") {
        let converted_boundary = convert_shadow_boundary(boundary, &light_ids, converter)?;
        converted
            .as_object_mut()
            .ok_or_else(shadow_evidence_invalid)?
            .insert("shadowRoot".into(), converted_boundary);
    }
    Ok(())
}
