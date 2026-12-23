use dui_ports::{Reply, failure};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The routes a run captured, and where the entry route led at each width.
struct Routes<'a> {
    paths: BTreeSet<&'a str>,
    entry_aliases: BTreeSet<(&'a str, u64)>,
}

impl<'a> Routes<'a> {
    fn of(cells: &'a [Value]) -> Self {
        Self {
            paths: cells.iter().filter_map(|c| c["path"].as_str()).collect(),
            entry_aliases: cells
                .iter()
                .filter(|c| c["path"] == "/" && c["status"] == "verified")
                .filter_map(|c| {
                    Some((
                        c["observation"]["redirectedTo"].as_str()?,
                        c["width"].as_u64()?,
                    ))
                })
                .collect(),
        }
    }

    fn resolve(&self, target: &str, width: u64) -> Option<&'a str> {
        if let Some(path) = self.paths.get(target) {
            Some(path)
        } else if self.entry_aliases.contains(&(target, width)) {
            Some("/")
        } else {
            target
                .split('?')
                .next()
                .and_then(|base| self.paths.get(base).copied())
        }
    }
}

/// A screen that opens over another one.
#[derive(Default)]
struct Overlay {
    widths: BTreeSet<u64>,
    trigger: Option<String>,
}

/// The nodes and links that the cells of a run add to a graph.
struct CellGraph<'a> {
    report: &'a Value,
    routes: Routes<'a>,
    nodes: Vec<Value>,
    links: Vec<Value>,
    known: BTreeSet<String>,
    navigation: BTreeMap<(&'a str, &'a str), BTreeSet<u64>>,
    overlays: BTreeMap<(&'a str, &'a str), Overlay>,
    /// Large sweeps share many identical branch traces. Keep the full membership once.
    traces: Option<BTreeMap<Vec<&'a str>, String>>,
}

impl<'a> CellGraph<'a> {
    fn discovered_source(&self, path: &str) -> Option<&'a Value> {
        self.report["screenDiscovery"]["sources"].get(path)
    }

    fn cell(&mut self, cell: &'a Value) {
        let scenario = cell["scenario"].as_str().unwrap_or("");
        let state = format!("state/{scenario}/{}", cell["state"].as_str().unwrap_or(""));
        let path = cell["path"].as_str().unwrap_or("/");
        let route = format!("route:{path}");
        if self.known.insert(route.clone()) {
            let mut screen = json!({"id":route,"kind":"screen","label":path});
            if let Some(source) = self.discovered_source(path) {
                screen["discoveredFrom"] = source.clone();
            }
            self.nodes.push(screen);
        }
        self.overlay(cell, path);
        self.navigation(cell);
        if self.known.insert(state.clone()) {
            self.nodes.push(json!({"id":state,"kind":"state","label":format!("{scenario} · {}",cell["planIndex"]),"input":cell["input"]}));
            self.links
                .push(json!({"source":route,"target":state,"kind":"plans"}));
        }
        let id = format!("{state}/{}", cell["width"]);
        self.nodes.push(json!({"id":id,"kind":"cell","label":format!("{} px · {}",cell["width"],cell["status"].as_str().unwrap_or("")),"status":cell["status"],"reason":cell["reason"],"image":cell["image"]}));
        self.links
            .push(json!({"source":state,"target":id,"kind":"rendersAt"}));
        self.hits(cell, &id);
    }

    fn overlay(&mut self, cell: &'a Value, path: &'a str) {
        if let Some(parent) = cell["overlay"]["parentPath"].as_str()
            && self.routes.paths.contains(parent)
            && parent != path
            && let Some(width) = cell["width"].as_u64()
        {
            let overlay = self.overlays.entry((parent, path)).or_default();
            overlay.widths.insert(width);
            if overlay.trigger.is_none() {
                overlay.trigger = cell["overlay"]["triggerLabel"].as_str().map(str::to_owned);
            }
        }
    }

    fn navigation(&mut self, cell: &Value) {
        if let Some(path) = cell["observation"]["path"].as_str()
            && let Some(width) = cell["width"].as_u64()
            && let Some(anchors) = cell["observation"]["links"].as_array()
            && let Some(from) = self.routes.resolve(path, width)
        {
            for target in anchors.iter().filter_map(Value::as_str) {
                if let Some(target) = self.routes.resolve(target, width)
                    && from != target
                {
                    self.navigation
                        .entry((from, target))
                        .or_default()
                        .insert(width);
                }
            }
        }
    }

    /// The branches the cell ran, directly or through a trace that other cells share.
    fn hits(&mut self, cell: &'a Value, id: &str) {
        let mut hits: Vec<_> = cell["observation"]["hits"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        for hit in &hits {
            if self.known.insert((*hit).to_owned()) {
                self.nodes.push(json!({
                    "id": hit,
                    "kind": "runtimeOutcome",
                    "label": hit,
                    "observed": true,
                    "runtimeOnly": true
                }));
            }
        }
        let Some(traces) = self.traces.as_mut().filter(|_| !hits.is_empty()) else {
            self.links.extend(
                hits.iter()
                    .map(|hit| json!({"source":id,"target":hit,"kind":"executed"})),
            );
            return;
        };
        hits.sort_unstable();
        hits.dedup();
        let next = format!("trace/{}", traces.len());
        let trace = traces.entry(hits).or_insert_with_key(|hits| {
            self.nodes.push(
                json!({"id":next,"kind":"trace","label":format!("실행 분기 {}개",hits.len())}),
            );
            self.links.extend(
                hits.iter()
                    .map(|hit| json!({"source":next,"target":hit,"kind":"executed"})),
            );
            next
        });
        self.links
            .push(json!({"source":id,"target":trace,"kind":"observed"}));
    }

    fn link_routes(&mut self) {
        for ((from, to), widths) in std::mem::take(&mut self.navigation) {
            let mut edge = json!({
                "source": format!("route:{from}"),
                "target": format!("route:{to}"),
                "kind": "linksTo",
                "observedWidths": widths,
            });
            if let Some(source) = self.discovered_source(to)
                && source["from"].as_str() == Some(from)
            {
                if let Some(origin) = source.get("kind").filter(|v| v.is_string()) {
                    edge["origin"] = origin.clone();
                }
                if let Some(selector) = source.get("selector").filter(|v| v.is_string()) {
                    edge["selector"] = selector.clone();
                }
            }
            self.links.push(edge);
        }
        for ((from, to), overlay) in std::mem::take(&mut self.overlays) {
            let mut edge = json!({
                "source": format!("route:{from}"),
                "target": format!("route:{to}"),
                "kind": "linksTo",
                "origin": "overlay",
                "provenance": "verified",
                "replayVerified": true,
                "observedWidths": overlay.widths,
                "confirmedWidths": overlay.widths,
            });
            if let Some(label) = overlay.trigger {
                edge["action"] = json!({ "kind": "overlay", "selector": "", "label": label });
            }
            self.links.push(edge);
        }
    }
}

pub fn with_cells(mut graph: Value, report: &Value) -> Reply {
    let cells = report["cells"]
        .as_array()
        .ok_or_else(|| failure(3, "missing cells"))?;
    let mut added = CellGraph {
        report,
        routes: Routes::of(cells),
        nodes: Vec::new(),
        links: Vec::new(),
        known: graph["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| n["id"].as_str().map(str::to_owned))
            .collect(),
        navigation: BTreeMap::new(),
        overlays: BTreeMap::new(),
        traces: (cells.len() > 256).then(BTreeMap::new),
    };
    for cell in cells {
        added.cell(cell);
    }
    added.link_routes();
    let nodes = graph["nodes"]
        .as_array_mut()
        .ok_or_else(|| failure(3, "missing nodes"))?;
    nodes.extend(added.nodes);
    let ids: BTreeSet<_> = nodes.iter().map(|n| n["id"].to_string()).collect();
    if ids.len() != nodes.len() {
        return Err(failure(3, "duplicate graph node"));
    }
    let edges = graph["edges"]
        .as_array_mut()
        .ok_or_else(|| failure(3, "missing edges"))?;
    edges.extend(added.links);
    if edges
        .iter()
        .any(|e| !ids.contains(&e["source"].to_string()) || !ids.contains(&e["target"].to_string()))
    {
        return Err(failure(3, "unresolved graph endpoint"));
    }
    graph["overview"] = Value::Array(cells.iter().filter(|c| c["planIndex"] == 0).map(|c| {
        json!({"path":c["path"], "width":c["width"], "image":c["image"], "status":c["status"], "reason":c["reason"]})
    }).collect());
    Ok(graph)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_between_known_screens_use_observed_urls_and_widths() {
        let cell = |path, actual, width, links| {
            json!({
                "path": path, "scenario": path, "state": path, "width": width, "planIndex": 0,
                "observation": {"path": actual, "links": links}
            })
        };
        let report = json!({"screenDiscovery":{"mode":"router"},"cells":[
            cell("/", "/", 375, vec!["/a","/a","/","/absent"]),
            cell("/", "/", 1280, vec!["/a"]),
            cell("/a", "/a", 375, vec!["/"]),
            cell("/a", "/redirect", 1280, vec!["/"]),
        ]});
        let graph = with_cells(json!({"nodes":[],"edges":[]}), &report).unwrap();
        let links: Vec<_> = graph["edges"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|edge| edge["kind"] == "linksTo")
            .collect();
        assert_eq!(links.len(), 2);
        assert_eq!(
            links[0],
            &json!({"kind":"linksTo","source":"route:/","target":"route:/a","observedWidths":[375,1280]})
        );
        assert_eq!(
            links[1],
            &json!({"kind":"linksTo","source":"route:/a","target":"route:/","observedWidths":[375]})
        );
    }

    #[test]
    fn links_carry_discovery_origin_and_selector_evidence_when_recorded() {
        let report = json!({
            "screenDiscovery": {
                "mode": "links",
                "sources": {
                    "/?q=demo": {"kind": "entry"},
                    "/": {"kind": "anchor", "from": "/?q=demo", "selector": "header a[href]"}
                }
            },
            "cells": [
                {"path": "/?q=demo", "scenario": "default", "state": "s0", "width": 375, "planIndex": 0, "status": "verified", "observation": {"path": "/?q=demo", "links": ["/"]}},
                {"path": "/?q=demo", "scenario": "default", "state": "s0", "width": 1280, "planIndex": 0, "status": "verified", "observation": {"path": "/?q=demo", "links": ["/"]}},
                {"path": "/", "scenario": "link-0", "state": "s1", "width": 375, "planIndex": 0, "status": "verified", "observation": {"path": "/", "links": []}},
                {"path": "/", "scenario": "link-0", "state": "s1", "width": 1280, "planIndex": 0, "status": "verified", "observation": {"path": "/", "links": []}}
            ]
        });
        let graph = with_cells(json!({"nodes":[],"edges":[]}), &report).unwrap();
        let links: Vec<_> = graph["edges"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|edge| edge["kind"] == "linksTo")
            .collect();
        assert_eq!(
            links,
            vec![&json!({
                "kind": "linksTo",
                "source": "route:/?q=demo",
                "target": "route:/",
                "observedWidths": [375, 1280],
                "origin": "anchor",
                "selector": "header a[href]"
            })]
        );
    }

    #[test]
    fn run_without_screen_discovery_still_emits_links_to_edges_and_matches_normalized_queries() {
        let report = json!({
            "cells": [
                {
                    "path": "/",
                    "scenario": "default",
                    "state": "s0",
                    "width": 1280,
                    "planIndex": 0,
                    "status": "verified",
                    "observation": {
                        "path": "/?project=prj_1",
                        "links": ["/settings?project=prj_1", "/unknown"]
                    }
                },
                {
                    "path": "/settings",
                    "scenario": "case-1",
                    "state": "s1",
                    "width": 1280,
                    "planIndex": 0,
                    "status": "verified",
                    "observation": {
                        "path": "/settings",
                        "links": ["/"]
                    }
                }
            ]
        });
        let graph = with_cells(json!({"nodes":[],"edges":[]}), &report).unwrap();
        let links: Vec<_> = graph["edges"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|edge| edge["kind"] == "linksTo")
            .collect();
        assert_eq!(
            links,
            vec![
                &json!({"kind":"linksTo","source":"route:/","target":"route:/settings","observedWidths":[1280]}),
                &json!({"kind":"linksTo","source":"route:/settings","target":"route:/","observedWidths":[1280]}),
            ]
        );
    }
}
