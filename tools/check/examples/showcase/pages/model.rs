//! Select the reviewed routes before pruning their model dependencies.
use super::{list, omit, required, string, text};
use crate::Result;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn route(s: &str) -> &str {
    match s.trim().trim_end_matches('/') {
        "" if !s.trim().is_empty() => "/",
        path => path,
    }
}

/// How to choose the screens of a project that has more of them than its archive holds.
pub(super) struct Choice<'a> {
    pub limit: usize,
    /// A reviewed inventory. It must survive a changed capture order and missing captures.
    pub routes: Option<&'a [String]>,
    pub start: &'a str,
    pub cells: &'a [Value],
    /// Routes that navigation calls name. They do not prove an automatic redirect, so they only
    /// fill the places that captured screens leave.
    pub hints: &'a Value,
}

pub(super) fn select(screens: &[Value], choice: &Choice) -> Result<Vec<String>> {
    let limit = choice.limit;
    let mut ids = Vec::new();
    if let Some(routes) = choice.routes {
        for path in routes {
            let mut matches = screens.iter().filter(|screen| screen["route"] == **path);
            let screen = matches
                .next()
                .filter(|_| matches.next().is_none())
                .ok_or_else(|| format!("Missing or ambiguous model route {path}"))?;
            ids.push(string(screen, "id")?.to_owned());
        }
        ensure!(
            ids.len() == limit && ids.iter().collect::<BTreeSet<_>>().len() == limit,
            "Model routes do not match the archive limit"
        );
        return Ok(ids);
    }
    let start = route(choice.start);
    let captures: BTreeSet<_> = choice
        .cells
        .iter()
        .map(|c| route(text(c, "path")))
        .collect();
    let hints: BTreeSet<_> = choice
        .hints
        .as_object()
        .into_iter()
        .flat_map(|o| o.keys())
        .map(|k| route(k))
        .collect();
    for phase in 0..4 {
        for screen in screens {
            if ids.len() >= limit {
                return Ok(ids);
            }
            let path = route(text(screen, "route"));
            if phase == 3
                || (!path.is_empty()
                    && match phase {
                        0 => path == start,
                        1 => path == "/",
                        _ => captures.contains(path) && !hints.contains(path),
                    })
            {
                let id = string(screen, "id")?.to_owned();
                if !ids.contains(&id) {
                    ids.push(id)
                }
            }
        }
    }
    Ok(ids)
}

fn collect(v: &Value, nodes: &mut BTreeSet<String>, queue: &mut Vec<String>) {
    if v["kind"].is_string() && v["id"].is_string() {
        nodes.insert(text(v, "id").into());
        if v["kind"] == "instance" && v["component"].is_string() {
            queue.push(text(v, "component").into())
        }
    }
    match v {
        Value::Object(o) => o.values().for_each(|v| collect(v, nodes, queue)),
        Value::Array(a) => a.iter().for_each(|v| collect(v, nodes, queue)),
        Value::Null | Value::String(_) | Value::Bool(_) | Value::Number(_) => {}
    }
}

pub(super) fn prune(mut doc: Value, keep: &[String]) -> Result<Value> {
    let mut removed = BTreeSet::new();
    let mut queue = vec![];
    doc["screens"]
        .as_array_mut()
        .ok_or("missing screens")?
        .retain(|s| {
            let id = text(s, "id").to_owned();
            if !keep.contains(&id) {
                removed.insert(id);
                return false;
            }
            queue.push(text(s, "component").into());
            queue.extend(
                list(s, "layoutChain")
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned),
            );
            true
        });
    let components: BTreeMap<_, _> = required(&doc, "components")?
        .iter()
        .map(|c| (text(c, "id").to_owned(), c))
        .collect();
    let mut owners = BTreeSet::new();
    let mut nodes = BTreeSet::new();
    while let Some(id) = queue.pop() {
        if let Some(c) = components.get(&id)
            && owners.insert(id)
        {
            collect(&c["root"], &mut nodes, &mut queue)
        }
    }
    let deleted: BTreeSet<_> = components
        .into_keys()
        .filter(|id| id != "*" && !owners.contains(id))
        .collect();
    doc["components"]
        .as_array_mut()
        .ok_or("missing components")?
        .retain(|c| owners.contains(text(c, "id")));
    if let Some(edges) = doc.get_mut("edges").and_then(Value::as_array_mut) {
        edges.retain(|e| {
            nodes.contains(text(e, "from"))
                && (e["to"]["kind"] != "screen" || keep.iter().any(|id| e["to"]["screen"] == *id))
        });
    }
    if let Some(motion) = doc.get_mut("motion").and_then(Value::as_array_mut) {
        motion.retain(|m| nodes.contains(text(m, "target")));
    }
    if let Some(style) = doc.get_mut("documentStyle").and_then(Value::as_object_mut)
        && !style.is_empty()
    {
        if let Some(classes) = style
            .get_mut("displayClasses")
            .and_then(Value::as_object_mut)
        {
            classes.retain(|id, _| !deleted.contains(id));
            if classes.is_empty() {
                omit(style, "displayClasses");
            }
        }
        if let Some(entries) = style.get_mut("styleEvidence").and_then(Value::as_array_mut) {
            entries.retain(|v| !removed.contains(text(v, "screen")));
            if entries.is_empty() {
                omit(style, "styleEvidence");
            }
        }
        if style.is_empty() {
            omit(doc.as_object_mut().ok_or("missing model")?, "documentStyle");
        }
    }
    Ok(doc)
}

/// Validate before removing anything. A broken capture must never disappear
/// merely because its owner falls outside the reviewed set.
pub(super) fn prune_graph(graph: &mut Value, screens: &[Value]) -> Result {
    crate::overview::decode(graph)?;
    let ids: BTreeSet<_> = screens.iter().map(|s| text(s, "id")).collect();
    let routes: BTreeSet<_> = screens.iter().map(|s| route(text(s, "route"))).collect();
    let mut paths = BTreeSet::new();
    let mut removed = BTreeSet::new();
    for node in list(graph, "nodes")
        .iter()
        .filter(|n| n["kind"] == "screen")
    {
        let id = string(node, "id")?;
        let label = string(node, "label")?;
        let path = route(node["path"].as_str().unwrap_or(label));
        if ids.contains(id)
            || ids.contains(id.strip_prefix("screen:").unwrap_or(id))
            || ids.contains(text(node, "screenId"))
            || (!path.is_empty() && routes.contains(path))
        {
            paths.insert(label.to_owned());
        } else {
            removed.insert(id.to_owned());
        }
    }
    // Keep descendants that also have a retained parent.
    for kind in ["plans", "rendersAt"] {
        let mut discarded = BTreeSet::new();
        let mut shared = BTreeSet::new();
        for edge in list(graph, "edges").iter().filter(|e| e["kind"] == kind) {
            let (source, target) = (text(edge, "source"), text(edge, "target"));
            if source.is_empty() || target.is_empty() {
                continue;
            }
            if removed.contains(source) {
                discarded.insert(target);
            } else {
                shared.insert(target);
            }
        }
        removed.extend(discarded.difference(&shared).map(|id| (*id).to_owned()));
    }
    for field in ["nodes", "edges", "overview", "cells"] {
        if let Some(items) = graph.get_mut(field).and_then(Value::as_array_mut) {
            items.retain(|v| match field {
                "nodes" => !removed.contains(text(v, "id")),
                "edges" => {
                    !removed.contains(text(v, "source")) && !removed.contains(text(v, "target"))
                }
                _ => paths.contains(text(v, "path")),
            });
        }
    }
    Ok(())
}
