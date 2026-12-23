//! Rewrites a component's nodes to what they show for the values a card has now.

use super::expressions::{
    EvalOutcome, ProjectionContext, arm_matches, eval_expr, expr_subject, substitute_expr_values,
};
use serde_json::{Value, json};

fn is_ast_node_kind(kind: &str) -> bool {
    matches!(
        kind,
        "element"
            | "fragment"
            | "layer"
            | "text"
            | "branch"
            | "list"
            | "outlet"
            | "placeholder"
            | "instance"
            | "renderFunction"
            | "invoke"
            | "createElement"
    )
}

fn suffix_node_ids(node: &mut Value, suffix: &str) {
    let Some(obj) = node.as_object_mut() else {
        return;
    };
    let is_node = obj
        .get("kind")
        .and_then(Value::as_str)
        .is_some_and(is_ast_node_kind);
    if is_node && let Some(id) = obj.get("id").and_then(Value::as_str) {
        obj.insert("id".into(), Value::String(format!("{id}{suffix}")));
    }
    if let Some(children) = obj.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            suffix_node_ids(child, suffix);
        }
    }
    if let Some(child) = obj.get_mut("child") {
        suffix_node_ids(child, suffix);
    }
    if let Some(arms) = obj.get_mut("arms").and_then(Value::as_array_mut) {
        for arm in arms {
            if let Some(children) = arm.get_mut("children").and_then(Value::as_array_mut) {
                for child in children {
                    suffix_node_ids(child, suffix);
                }
            }
        }
    }
}

fn placeholder_node(id: Value, reason: String, subject: String, location: Value) -> Value {
    json!({
        "kind": "placeholder",
        "id": id,
        "reason": reason,
        "subject": subject,
        "location": location
    })
}

// Deterministically substitute explicit slot bindings, list items, outlet presence,
// style conditions, and declared branches. Unknown or unproven values stay explicit
// placeholder nodes; never evaluate arbitrary app code or invent missing types.
pub(super) fn project_node(node: &mut Value, ctx: &ProjectionContext<'_>) {
    match node["kind"].as_str() {
        Some("list") => return project_list(node, ctx),
        Some("outlet") => return project_outlet(node, ctx),
        Some("text") => return project_text(node, ctx),
        // The children of the matching arm are projected with the other children below.
        Some("branch") => project_branch(node, ctx),
        _ => {}
    }
    if let Some(styles) = node.get_mut("style").and_then(Value::as_array_mut) {
        for decl in styles {
            if let Some(when) = decl.get_mut("when")
                && let Some(expr) = when.get_mut("expr")
            {
                substitute_expr_values(expr, ctx);
            }
        }
    }
    for child in node
        .get_mut("children")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        project_node(child, ctx);
    }
    if let Some(child) = node.get_mut("child") {
        project_node(child, ctx);
    }
}

fn fragment_node(id: Value, children: Value, location: Value) -> Value {
    json!({
        "kind": "fragment",
        "id": id,
        "children": children,
        "location": location
    })
}

/// A list becomes its template once per item, or a placeholder without items.
fn project_list(node: &mut Value, ctx: &ProjectionContext<'_>) {
    let id = node["id"].clone();
    let list_id = node["id"].as_str().unwrap_or_default().to_owned();
    let location = node["location"].clone();
    let Some(items) = ctx.list_items.get(&list_id) else {
        let subject = node
            .get("item")
            .and_then(Value::as_str)
            .unwrap_or("list")
            .to_owned();
        *node = placeholder_node(id, format!("unproven list: {subject}"), subject, location);
        return;
    };
    let template = node
        .get("children")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut expanded = Vec::with_capacity(items.len() * template.len());
    for (idx, item_val) in items.iter().enumerate() {
        let mut nested_env = ctx.item_env.clone();
        nested_env.insert(list_id.clone(), item_val.clone());
        let nested_ctx = ProjectionContext {
            item_env: nested_env,
            ..*ctx
        };
        let suffix = format!("#{idx}");
        for child_template in &template {
            let mut child = child_template.clone();
            project_node(&mut child, &nested_ctx);
            suffix_node_ids(&mut child, &suffix);
            expanded.push(child);
        }
    }
    *node = fragment_node(id, Value::Array(expanded), location);
}

/// An outlet is nothing when its slot is empty, or else a placeholder of the slot.
fn project_outlet(node: &mut Value, ctx: &ProjectionContext<'_>) {
    let id = node["id"].clone();
    let location = node["location"].clone();
    let slot_id = node["slot"].as_str().unwrap_or_default();
    *node = if ctx.slot_presence.get(slot_id) == Some(&false) {
        fragment_node(id, json!([]), location)
    } else {
        let label = ctx
            .slot_names
            .get(slot_id)
            .cloned()
            .unwrap_or_else(|| slot_id.to_owned());
        placeholder_node(id, format!("slot {label} (present)"), label, location)
    };
}

/// A branch becomes the children of the arm its value selects, or a placeholder.
fn project_branch(node: &mut Value, ctx: &ProjectionContext<'_>) {
    let id = node["id"].clone();
    let location = node["location"].clone();
    let Some(outcome) = eval_expr(&node["on"], ctx) else {
        let subject = expr_subject(&node["on"], ctx);
        *node = placeholder_node(id, format!("unproven branch: {subject}"), subject, location);
        return;
    };
    let val = outcome.into_branch_value();
    let matched = node
        .get("arms")
        .and_then(Value::as_array)
        .and_then(|arms| {
            arms.iter()
                .find(|arm| arm_matches(&arm["when"], &val))
                .and_then(|arm| arm.get("children"))
                .cloned()
        })
        .unwrap_or_else(|| json!([]));
    *node = fragment_node(id, matched, location);
}

/// The parts of a text with a known value join; every unknown part becomes a placeholder.
fn project_text(node: &mut Value, ctx: &ProjectionContext<'_>) {
    let id = node["id"].clone();
    let id_str = node["id"].as_str().unwrap_or("text").to_owned();
    let location = node["location"].clone();
    let parts = node
        .get("parts")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut resolved_parts: Vec<Value> = Vec::with_capacity(parts.len());
    let mut segments: Vec<Value> = Vec::new();
    let mut has_unresolved = false;

    let flush_text = |segments: &mut Vec<Value>, resolved_parts: &mut Vec<Value>| {
        if !resolved_parts.is_empty() {
            let seg_id = format!("{id_str}#t{}", segments.len());
            segments.push(json!({
                "kind": "text",
                "id": seg_id,
                "parts": std::mem::take(resolved_parts),
                "location": location
            }));
        }
    };

    for part in parts {
        if part["kind"] == "literal" {
            resolved_parts.push(part);
        } else if let Some(val) = eval_expr(&part, ctx).and_then(EvalOutcome::into_scalar) {
            resolved_parts.push(json!({"kind": "literal", "value": val}));
        } else if matches!(eval_expr(&part, ctx), Some(EvalOutcome::Presence(false))) {
            // Empty slot produces no text and no placeholder.
        } else {
            has_unresolved = true;
            flush_text(&mut segments, &mut resolved_parts);
            let subject = expr_subject(&part, ctx);
            let seg_id = format!("{id_str}#p{}", segments.len());
            segments.push(placeholder_node(
                Value::String(seg_id),
                format!("unproven value: {subject}"),
                subject,
                location.clone(),
            ));
        }
    }

    if !has_unresolved {
        node["parts"] = Value::Array(resolved_parts);
    } else {
        flush_text(&mut segments, &mut resolved_parts);
        if segments.len() == 1 {
            let mut only = segments.remove(0);
            only["id"] = id;
            *node = only;
        } else {
            *node = fragment_node(id, Value::Array(segments), location);
        }
    }
}
