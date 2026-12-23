//! Builds the archive of a run from its graph or its published overview.

use super::{
    Archive,
    card::{Card, location},
    source_inputs::SourceInputs,
};
use crate::viewer::{
    evidence::{CommentList, DiffReport},
    load::model_paths,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

impl Archive {
    fn match_screen(&self, screen: &Value, id: &str, route: &str) -> Option<&Card> {
        let component = screen["component"].as_str();
        let mut candidates = self
            .cards
            .iter()
            .filter(|card| component.is_none_or(|c| card.component["id"] == c));
        if let Some(exact) = candidates.clone().find(|c| c.id == id) {
            return Some(exact);
        }
        // A route may be shared by multiple states. Do not pick an arbitrary one.
        let mut same_route = candidates.clone().filter(|c| c.route == route);
        if let Some(first) = same_route.next() {
            return same_route.next().is_none().then_some(first);
        }
        let only = candidates.next()?;
        (candidates.next().is_none()
            && (component.is_some()
                || screen["sourceModel"].is_string()
                || screen["expandedModel"].is_string()))
        .then_some(only)
    }

    /// Graph and Pages overview projections both preserve screen order and IDs.
    /// Only validated source models supply paint data, even for verified captures.
    pub fn from_run(
        index: &Value,
        models: &BTreeMap<String, Result<Self, String>>,
    ) -> Result<Self, String> {
        let graph = index.get("nodes").is_some();
        let screens = index[if graph { "nodes" } else { "screens" }]
            .as_array()
            .ok_or("Missing run screens")?;
        let links = index[if graph { "edges" } else { "links" }]
            .as_array()
            .ok_or("Missing run links")?;
        let mut ids = BTreeMap::new();
        let mut cards = Vec::new();
        for screen in screens.iter().filter(|s| !graph || s["kind"] == "screen") {
            let id = screen["id"].as_str().ok_or("Missing screen id")?;
            if ids.insert(id, cards.len()).is_some() {
                return Err(format!("Duplicate screen {id}"));
            }
            let route = screen[if graph { "label" } else { "path" }]
                .as_str()
                .ok_or("Missing screen path")?;
            let paths = model_paths(index, screen);
            let mut available = paths.iter().filter_map(|path| models.get(path));
            let model = available
                .clone()
                .find(|m| m.is_ok())
                .or_else(|| available.next_back());
            let matched = model
                .and_then(|r| r.as_ref().ok())
                .and_then(|archive| archive.match_screen(screen, id, route));
            if let Some(card) = matched {
                let mut card = card.clone();
                card.route = route.to_owned();
                if let Some(name) = screen["name"].as_str() {
                    card.name = name.to_owned();
                }
                cards.push(card);
                continue;
            }
            let cell = if graph {
                ["overview", "cells"]
                    .into_iter()
                    .filter_map(|key| index[key].as_array())
                    .flatten()
                    .find(|cell| cell["path"] == route)
            } else {
                screen["entries"]
                    .as_array()
                    .and_then(|v| v.first())
                    .or_else(|| screen["cells"].as_array()?.first())
            };
            let reason = match model {
                Some(Err(error)) => format!("Source model unavailable · {error}"),
                _ => "No matching source model · unverified · not-rendered".to_owned(),
            };
            let mut message = format!("Unrenderable · {reason}");
            if let Some(cell) = cell
                && matches!(cell["status"].as_str(), Some("unverified" | "unrenderable"))
            {
                message.push_str(&format!(
                    " · {} · {}",
                    cell["status"].as_str().unwrap_or_default(),
                    cell["reason"].as_str().unwrap_or("No reason recorded")
                ));
            }
            cards.push(Card {
                id: id.into(),
                name: screen["name"].as_str().unwrap_or(route).into(),
                route: route.into(),
                source: location(&screen[if graph { "location" } else { "sourceLocation" }])
                    .unwrap_or_default(),
                states: vec![],
                active_state: 0,
                variants: BTreeMap::new(),
                state_truncation: None,
                overlays: vec![],
                active_overlay: None,
                frame: Err(message),
                component: Rc::new(Value::Null),
                metadata: Rc::default(),
                images: Default::default(),
                item_schemas: Rc::default(),
                choices: vec![],
                lists: vec![],
                slot_ids: BTreeSet::new(),
                slot_names: BTreeMap::new(),
            });
        }
        let mut edges = Vec::new();
        let mut present_edges = Vec::new();
        for link in links.iter().filter(|e| !graph || e["kind"] == "linksTo") {
            let endpoint = |key: &str| {
                link[key]
                    .as_str()
                    .and_then(|id| ids.get(id))
                    .copied()
                    .ok_or("Invalid run link")
            };
            let pair = (endpoint("source")?, endpoint("target")?);
            edges.push(pair);
            if link["navigationKind"].as_str() == Some("present")
                || link["origin"].as_str() == Some("overlay")
            {
                present_edges.push(pair);
            }
        }
        let mut archive = Self {
            cards,
            edges,
            present_edges,
            diff: index
                .get("diff")
                .filter(|v| v.is_object())
                .and_then(|v| DiffReport::from_value(v).ok()),
            comments: index
                .get("comments")
                .filter(|v| v.is_object() || v.is_array())
                .and_then(|v| CommentList::from_value(v).ok())
                .unwrap_or_default(),
            source_inputs_truncation: None,
            active_viewport: None,
            other_viewports: BTreeMap::new(),
            deferred: BTreeSet::new(),
        };
        archive.link_declared_overlays();
        if let Some(inline_inputs) = index.get("sourceInputs").filter(|v| v.is_object())
            && let Ok(inputs) = SourceInputs::from_value(inline_inputs)
        {
            archive.attach_source_inputs(&inputs);
        }
        Ok(archive)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn run_projects_only_declared_screens_and_links() {
        let archive = Archive::read(&crate::viewer::demo()).expect("demo");
        let models = BTreeMap::from([("source-model.json".into(), Ok(archive))]);
        let graph = json!({
            "sourceModel":"source-model.json",
            "nodes":[
                {"kind":"screen","id":"screen:15","label":"/seoul","component":"component:15"},
                {"kind":"component","id":"other"},
                {"kind":"screen","id":"missing","label":"/unknown"}
            ],
            "edges":[{"kind":"linksTo","source":"missing","target":"screen:15"}],
            "overview":[{"path":"/unknown","status":"unverified","reason":"not-rendered","image":"capture.png"}]
        });
        let run = Archive::from_run(&graph, &models).expect("graph");
        assert_eq!(run.cards.len(), 2);
        assert_eq!(run.cards[0].name, "서울 Explore");
        assert_eq!(run.cards[0].route, "/seoul");
        assert_eq!(run.edges, [(1, 0)]);
        assert!(run.cards[1].component.is_null());
        assert!(
            run.cards[1]
                .frame
                .as_ref()
                .is_err_and(|e| e.contains("unverified · not-rendered"))
        );
    }

    #[test]
    fn pages_overview_keeps_per_screen_model_and_failure_separate() {
        let archive = Archive::read(include_str!("../../../fixtures/basic.json")).expect("fixture");
        let models = BTreeMap::from([
            ("a/source-model.json".into(), Ok(archive)),
            ("b/source-model.json".into(), Err("HTTP 404".into())),
        ]);
        let mut overview = json!({
            "screens":[{"id":"a","path":"/a","sourceModel":"a/source-model.json"},
                       {"id":"b","path":"/b","sourceModel":"b/source-model.json"}],
            "links":[{"source":"a","target":"b"}]
        });
        let run = Archive::from_run(&overview, &models).expect("overview");
        assert_eq!(run.cards[0].component["id"], "component:App");
        assert!(
            run.cards[1]
                .frame
                .as_ref()
                .is_err_and(|e| e.contains("HTTP 404"))
        );
        assert_eq!(run.edges, [(0, 1)]);
        overview["links"][0]["target"] = json!("unknown");
        assert!(Archive::from_run(&overview, &models).is_err());
    }
}
