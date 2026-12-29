//! Builds the archive of a run from its graph or its published overview.

use super::{
    Archive, WAITING,
    card::{Card, location},
    source_inputs::SourceInputs,
    unread::{Reader, Unread},
};
use crate::viewer::{
    evidence::{CommentList, DiffReport},
    load::model_paths,
};
use dui_core::screen_names::screen_path;
use serde_json::Value;
use std::collections::BTreeMap;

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

    /// The run whose models `reader` reads when their screens are looked at.
    pub(in crate::viewer) fn unread_run(index: Value, reader: Reader) -> Result<Self, String> {
        let mut archive = Self::from_run(&index, &BTreeMap::new())?;
        let run = RunIndex::new(&index);
        let mut files = BTreeMap::new();
        for (card, screen) in run.screens()?.enumerate() {
            let paths = model_paths(&index, screen);
            if !paths.is_empty() {
                archive.cards[card].wait(WAITING);
                files.insert(card, paths);
            }
        }
        let inputs = archive.unread.inputs.take();
        archive.unread = Unread::new(index, files, reader);
        archive.unread.inputs = inputs;
        Ok(archive)
    }

    pub fn from_run(
        index: &Value,
        models: &BTreeMap<String, Result<Self, String>>,
    ) -> Result<Self, String> {
        let run = RunIndex::new(index);
        let screens = run.screens()?;
        let links = run.links()?;
        let mut positions = BTreeMap::new();
        let mut cards = Vec::new();
        for screen in screens {
            let id = screen["id"].as_str().ok_or("Missing screen id")?;
            if positions.insert(id, cards.len()).is_some() {
                return Err(format!("Duplicate screen {id}"));
            }
            cards.push(run.card(screen, id, models)?);
        }
        let mut edges = Vec::new();
        let mut present_edges = Vec::new();
        for link in links {
            let endpoint = |key: &str| {
                link[key]
                    .as_str()
                    .and_then(|id| positions.get(id))
                    .copied()
                    .ok_or("Invalid run link")
            };
            let pair = (endpoint("source")?, endpoint("target")?);
            edges.push(pair);
            if link["navigationKind"] == "present" || link["origin"] == "overlay" {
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
            ..Self::default()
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

/// The graph of a local run or the overview of a published one. Both keep screen order and IDs.
pub(super) struct RunIndex<'a> {
    index: &'a Value,
    is_graph: bool,
}

impl<'a> RunIndex<'a> {
    pub(super) fn new(index: &'a Value) -> Self {
        Self {
            index,
            is_graph: index.get("nodes").is_some(),
        }
    }

    pub(super) fn screens(&self) -> Result<impl Iterator<Item = &'a Value> + use<'a>, String> {
        let is_graph = self.is_graph;
        let screens = self.index[if is_graph { "nodes" } else { "screens" }]
            .as_array()
            .ok_or("Missing run screens")?;
        Ok(screens
            .iter()
            .filter(move |screen| !is_graph || screen["kind"] == "screen"))
    }

    pub(super) fn links(&self) -> Result<impl Iterator<Item = &'a Value> + use<'a>, String> {
        let is_graph = self.is_graph;
        let links = self.index[if is_graph { "edges" } else { "links" }]
            .as_array()
            .ok_or("Missing run links")?;
        Ok(links
            .iter()
            .filter(move |link| !is_graph || link["kind"] == "linksTo"))
    }

    /// The card of the screen's source model, or one that says why there is none. Only validated
    /// source models supply paint data, even for verified captures.
    pub(super) fn card(
        &self,
        screen: &Value,
        id: &str,
        models: &BTreeMap<String, Result<Archive, String>>,
    ) -> Result<Card, String> {
        let route = if self.is_graph {
            screen_path(screen)
        } else {
            screen["path"].as_str()
        };
        let route = route.ok_or("Missing screen path")?;
        let paths = model_paths(self.index, screen);
        let mut available = paths.iter().filter_map(|path| models.get(path));
        let model = available
            .clone()
            .find(|m| m.is_ok())
            .or_else(|| available.next_back());
        let matched = model
            .and_then(|r| r.as_ref().ok())
            .and_then(|archive| archive.match_screen(screen, id, route));
        let name = screen["name"].as_str();
        if let Some(card) = matched {
            let mut card = card.clone();
            card.route = route.to_owned();
            if let Some(name) = name {
                card.name = name.to_owned();
            }
            return Ok(card);
        }
        let source = &screen[if self.is_graph {
            "location"
        } else {
            "sourceLocation"
        }];
        let error = model.and_then(|r| r.as_ref().err());
        Ok(Card::undrawn(
            id.into(),
            name.unwrap_or(route).into(),
            route.into(),
            location(source),
            self.unrenderable_reason(screen, route, error),
        ))
    }

    fn unrenderable_reason(&self, screen: &Value, route: &str, error: Option<&String>) -> String {
        let reason = match error {
            Some(error) => format!("Source model unavailable · {error}"),
            None => "No matching source model · unverified · not-rendered".to_owned(),
        };
        let mut message = format!("Unrenderable · {reason}");
        if let Some(cell) = self.first_cell(screen, route)
            && let Some(status @ ("unverified" | "unrenderable")) = cell["status"].as_str()
        {
            let reason = cell["reason"].as_str().unwrap_or("No reason recorded");
            message.push_str(&format!(" · {status} · {reason}"));
        }
        message
    }

    fn first_cell<'s>(&'s self, screen: &'s Value, route: &str) -> Option<&'s Value> {
        if self.is_graph {
            return ["overview", "cells"]
                .into_iter()
                .filter_map(|key| self.index[key].as_array())
                .flatten()
                .find(|cell| cell["path"] == route);
        }
        screen["entries"]
            .as_array()
            .and_then(|entries| entries.first())
            .or_else(|| screen["cells"].as_array()?.first())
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
    fn a_stored_component_name_gives_way_to_the_route_template() {
        let graph = json!({
            "nodes":[{"kind":"screen","id":"route-template:/orders/:id","label":"OrderPage",
                "name":"OrderPage","routeTemplate":"/orders/:id"}],
            "edges":[]
        });
        let mut run = Archive::from_run(&graph, &BTreeMap::new()).expect("graph");
        assert_eq!(run.cards[0].route, "/orders/:id");
        assert_eq!(run.cards[0].name, "OrderPage");
        run.follow_map(&graph, None).expect("a map");
        assert_eq!(run.cards[0].route, "/orders/:id");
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
