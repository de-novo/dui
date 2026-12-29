//! Match cards by identity even when several screens share a route.
use super::{list, required, string, text};
use crate::Result;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub(super) struct Card {
    pub id: String,
    pub route: String,
    pub kind: String,
    pub provenance: String,
    component: String,
    name: String,
}

pub(super) fn records(model: &Value) -> Result<Vec<Card>> {
    let mut roots = BTreeMap::new();
    for c in required(model, "components")? {
        ensure!(
            roots.insert(string(c, "id")?, &c["root"]).is_none(),
            "Duplicate component IDs"
        );
    }
    let mut ids = BTreeSet::new();
    let reason = Regex::new(r" \([a-z][a-z0-9-]*\)$")?;
    let dom = Regex::new(r"^browserless-dom(?:-[a-f0-9]+)?\.json$")?;
    let diagnostics = list(model, "diagnostics");
    required(model, "screens")?
        .iter()
        .map(|s| {
            let id = string(s, "id")?;
            ensure!(ids.insert(id), "Duplicate screen IDs");
            let component = string(s, "component")?;
            let root = roots
                .get(component)
                .filter(|_| !id.is_empty() && !component.is_empty())
                .ok_or_else(|| format!("Missing component for {id}"))?;
            let name = text(s, "name");
            let route = s["route"]
                .as_str()
                .or(s["routeTemplate"].as_str())
                .unwrap_or(name);
            ensure!(!route.is_empty(), "Missing screen label for {id}");
            let fallback = format!("{id}: execution unavailable or failed, static fallback");
            let provenance = if diagnostics.iter().any(|d| {
                d["code"] == "execution-failed"
                    && reason.replace(text(d, "message"), "") == fallback
            }) {
                "static fallback".into()
            } else if let Some(d) = diagnostics
                .iter()
                .find(|d| d["message"] == format!("{id}: executed, unverified"))
            {
                format!("executed, unverified: {}", text(d, "code"))
            } else if diagnostics.iter().any(|d| {
                d["code"] == "browserless-execution" && d["message"] == format!("{id}: executed")
            }) {
                "executed".into()
            } else if dom.is_match(text(&root["location"], "file")) {
                "browserless DOM, verification unknown".into()
            } else {
                "static or unverified".into()
            };
            Ok(Card {
                id: id.into(),
                component: component.into(),
                route: route.into(),
                name: name.into(),
                kind: string(root, "kind")?.into(),
                provenance,
            })
        })
        .collect()
}

pub(super) fn plan(primary: &[Card], variant: Vec<Card>) -> Result<Vec<Card>> {
    let mut by_id: BTreeMap<_, _> = variant.into_iter().map(|c| (c.id.clone(), c)).collect();
    ensure!(
        by_id.len() == primary.len(),
        "Viewport screen count mismatch"
    );
    primary
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let value = format!("+{i}");
            ensure!(
                !primary.iter().any(|s| s.name == value || s.route == value),
                "Ambiguous card index {value}"
            );
            by_id
                .remove(&c.id)
                .filter(|s| s.route == c.route && s.component == c.component)
                .ok_or_else(|| format!("Viewport mismatch for {}", c.id).into())
        })
        .collect()
}

pub(super) fn graph_ids(graph: &Value, screens: &[Value]) -> Result {
    let mut ids = BTreeSet::new();
    for n in list(graph, "nodes")
        .iter()
        .filter(|n| n["kind"] == "screen")
    {
        ensure!(ids.insert(string(n, "id")?), "duplicate graph screen ID");
    }
    ensure!(
        ids.len() == screens.len() && screens.iter().all(|s| ids.remove(text(s, "id"))),
        "graph/model screen ID mismatch"
    );
    Ok(())
}

pub(super) fn clip(s: &Value, c: &Card, i: usize, [width, height]: [u32; 2]) -> Result<Value> {
    ensure!(
        s["selected"] == i
            && s["selection"]["route"] == c.route
            && text(&s["selection"], "error").is_empty(),
        "Wrong or failed card for {}",
        c.id
    );
    let [x, y, w, h]: [f64; 4] = serde_json::from_value(s["selectedBounds"].clone())?;
    let mobile = width < 760;
    let inspector = s["inspectorOpen"] == true;
    ensure!(
        !mobile || !inspector,
        "Mobile inspector covers selected body"
    );
    // Six pixels clear the rounded 9px shell, 2px stroke and antialiasing.
    let left = (x + 6.)
        .max(if mobile {
            0.
        } else {
            s["railWidth"].as_f64().ok_or("missing rail")? + 70.
        })
        .ceil();
    let top = (y + 6.).max(60.).ceil();
    let right = (x + w - 6.)
        .min(width as f64 - if inspector { 358. } else { 10. })
        .floor();
    let bottom = (y + h - 6.)
        .min(height as f64 - if mobile { 60. } else { 10. })
        .floor();
    ensure!(
        right - left >= 16. && bottom - top >= 16.,
        "No visible body for {}",
        c.id
    );
    Ok(
        json!({"x":left as u32,"y":top as u32,"width":(right-left) as u32,"height":(bottom-top) as u32,"scale":1}),
    )
}

pub(super) fn detail(pixels: &[[u8; 4]], width: usize) -> bool {
    pixels
        .chunks_exact(width)
        .flat_map(|row| row.windows(2))
        .filter(|pair| (0..3).any(|i| pair[0][i].abs_diff(pair[1][i]) >= 16))
        .nth(15)
        .is_some()
}

pub(super) fn heading(model: &Value, route: &str) -> Option<String> {
    fn find(v: &Value) -> Option<&Value> {
        if v["kind"] == "element" && v["tag"] == "h1" {
            Some(v)
        } else {
            list(v, "children").iter().find_map(find)
        }
    }
    fn content(v: &Value) -> String {
        if v["kind"] == "text" {
            list(v, "parts")
                .iter()
                .filter(|p| p["kind"] == "literal")
                .map(|p| text(p, "value"))
                .collect()
        } else {
            list(v, "children").iter().map(content).collect()
        }
    }
    let screen = list(model, "screens")
        .iter()
        .find(|s| s["route"] == route)?;
    let c = list(model, "components")
        .iter()
        .find(|c| c["id"] == screen["component"])?;
    find(&c["root"]).map(content)
}
