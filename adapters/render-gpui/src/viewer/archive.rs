use crate::{
    RenderEnv, RenderReport, SharedLayout, SharedPaintContext, analyze_model, canvas_background,
    layout_shared, render_env_for_model, shared_paint_context,
};
use dui_core::source_model::{EdgeTarget, Expr, Slot, SourceModel, TypeRef};
use gpui::Window;
use serde_json::{Value, json};
use std::{collections::BTreeMap, rc::Rc};

#[derive(Clone)]
pub struct Choice {
    pub name: String,
    id: String,
    values: Vec<Value>,
    pub current: Option<Value>,
}

impl Choice {
    fn new(slot: &Slot) -> Option<Self> {
        let values = match &slot.ty {
            TypeRef::Boolean => vec![json!(false), json!(true)],
            TypeRef::Enum { values } if !values.is_empty() => values.clone(),
            TypeRef::Enum { .. }
            | TypeRef::String
            | TypeRef::Number
            | TypeRef::Array { .. }
            | TypeRef::Object { .. }
            | TypeRef::Node
            | TypeRef::Function
            | TypeRef::Unknown { .. } => return None,
        };
        let current = if let Some(Expr::Literal { value }) = &slot.initial {
            Some(value.clone())
        } else {
            None
        };
        Some(Self {
            name: slot.name.clone(),
            id: slot.id.clone(),
            values,
            current,
        })
    }

    pub fn cycle(&mut self) {
        let next = self
            .values
            .iter()
            .position(|v| Some(v) == self.current.as_ref())
            .map_or(0, |i| (i + 1) % self.values.len());
        self.current = Some(self.values[next].clone());
    }
}

// Only substitute explicit scalar text bindings. Never evaluate app expressions,
// guess missing defaults, or modify the loaded archive.
fn bind_text(node: &mut Value, choices: &[Choice]) {
    if node["kind"] == "text" {
        for part in node
            .get_mut("parts")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            if part["kind"] == "slot"
                && part["path"].as_array().is_none_or(Vec::is_empty)
                && let Some(value) = choices
                    .iter()
                    .find(|s| s.id == part["slot"])
                    .and_then(|s| s.current.as_ref())
                && (value.is_string() || value.is_number() || value.is_boolean())
            {
                *part = json!({"kind":"literal","value":value});
            }
        }
    }
    for child in node
        .get_mut("children")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        bind_text(child, choices);
    }
}

pub struct Frame {
    pub layout: SharedLayout,
    pub context: SharedPaintContext,
    pub background: u32,
    pub env: RenderEnv,
    pub report: RenderReport,
}

#[derive(Clone)]
pub struct Card {
    id: String,
    metadata: Rc<Value>,
    pub name: String,
    pub route: String,
    pub source: String,
    pub choices: Vec<Choice>,
    pub frame: Result<Rc<Frame>, String>,
    component: Value,
}

pub fn location(loc: &Value) -> Option<String> {
    Some(format!(
        "{}:{}:{}",
        loc["file"].as_str()?,
        loc["line"].as_u64()?,
        loc["column"].as_u64()?
    ))
}

impl Card {
    fn model(&self) -> Value {
        let mut model = (*self.metadata).clone();
        let mut component = self.component.clone();
        bind_text(&mut component["root"], &self.choices);
        model["components"] = Value::Array(vec![component]);
        model
    }

    fn layout(&self, env: &RenderEnv, window: &Window) -> Result<Rc<Frame>, String> {
        let model = self.model();
        let env = render_env_for_model(&model, env);
        let layout = layout_shared(&model, &env, None, window.text_system().clone())?;
        let context = shared_paint_context(&model, &env).ok_or("Missing paint context")?;
        let report = analyze_model(&model, &env);
        let background = canvas_background(&model, &env);
        Ok(Rc::new(Frame {
            layout,
            context,
            env,
            background,
            report,
        }))
    }
}

#[derive(Default)]
pub struct Archive {
    pub cards: Vec<Card>,
    pub edges: Vec<(usize, usize)>,
}

impl Archive {
    pub fn read(text: &str) -> Result<Self, String> {
        let model = SourceModel::from_json(text).map_err(|errors| {
            errors
                .first()
                .map(|e| format!("{} {}", e.pointer, e.message))
                .unwrap_or_else(|| "Invalid archive".into())
        })?;
        let edges = model
            .screen_edges()
            .into_iter()
            .filter_map(|entry| {
                let edge = model.edges.iter().find(|e| e.id == entry.edge)?;
                let from = model.screens.iter().position(|s| s.id == entry.from)?;
                let EdgeTarget::Screen { screen } = &edge.to else {
                    return None;
                };
                Some((from, model.screens.iter().position(|s| s.id == *screen)?))
            })
            .collect();
        // The adapter layout and style APIs both resolve the first component.
        // Share document facts and project only the current screen into that position.
        let mut metadata = serde_json::to_value(&model).map_err(|e| e.to_string())?;
        for key in ["components", "screens", "edges"] {
            metadata[key] = json!([]);
        }
        let metadata = Rc::new(metadata);
        let mut cards = vec![];
        for screen in &model.screens {
            let component = model
                .component(&screen.component)
                .ok_or("Missing screen component")?;
            let loc = &screen.location;
            cards.push(Card {
                id: screen.id.clone(),
                metadata: metadata.clone(),
                name: screen.name.clone(),
                route: screen
                    .route
                    .clone()
                    .or_else(|| screen.route_template.clone())
                    .unwrap_or_else(|| screen.name.clone()),
                source: format!("{}:{}:{}", loc.file, loc.line, loc.column),
                choices: component.slots.iter().filter_map(Choice::new).collect(),
                component: serde_json::to_value(component).map_err(|e| e.to_string())?,
                frame: Err("Awaiting layout".into()),
            });
        }
        Ok(Self { cards, edges })
    }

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
        (candidates.next().is_none() && (component.is_some() || screen["sourceModel"].is_string()))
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
            let path = screen["sourceModel"]
                .as_str()
                .or(index["sourceModel"].as_str());
            let model = path.and_then(|p| models.get(p));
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
                _ => "No matching source model".to_owned(),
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
                frame: Err(message),
                component: Value::Null,
                metadata: Rc::default(),
                choices: vec![],
            });
        }
        let mut edges = Vec::new();
        for link in links.iter().filter(|e| !graph || e["kind"] == "linksTo") {
            let endpoint = |key: &str| {
                link[key]
                    .as_str()
                    .and_then(|id| ids.get(id))
                    .copied()
                    .ok_or("Invalid run link")
            };
            edges.push((endpoint("source")?, endpoint("target")?));
        }
        Ok(Self { cards, edges })
    }

    pub fn layout(&mut self, env: &RenderEnv, window: &Window, only: Option<usize>) {
        for (i, card) in self.cards.iter_mut().enumerate() {
            if !card.component.is_null() && only.is_none_or(|n| n == i) {
                card.frame = card
                    .layout(env, window)
                    .map_err(|e| format!("Unrenderable · {e}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switch_rebinds_one_screen_without_mutating_archive() {
        let mut archive = Archive::read(&super::super::demo()).expect("valid demo");
        let card = &mut archive.cards[3];
        let before = card.model();
        card.choices[0].cycle();
        let after = card.model();
        let part = "/components/0/root/children/4/children/0/parts/0/value";
        assert_eq!(before.pointer(part), Some(&json!("Day pass")));
        assert_eq!(after.pointer(part), Some(&json!("Weekend pass")));
        assert_eq!(archive.cards[0].choices[0].current, Some(json!("Day pass")));
        assert_eq!(archive.edges.len(), 32);
        assert!(archive.edges.contains(&(3, 4)));
        assert!(!archive.edges.contains(&(4, 5)));
    }
    #[test]
    fn bad_version_is_rejected() {
        assert!(
            Archive::read(
                &include_str!("../../fixtures/basic.json")
                    .replace("\"schemaVersion\": 1", "\"schemaVersion\": 2")
            )
            .is_err()
        );
    }
    #[test]
    fn run_projects_only_declared_screens_and_links() {
        let archive = Archive::read(&super::super::demo()).expect("demo");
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
        let archive = Archive::read(include_str!("../../fixtures/basic.json")).expect("fixture");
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
