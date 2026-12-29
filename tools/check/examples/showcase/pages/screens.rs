//! Which card shows a screen, and where its body is on the painted map.
use super::{rows, text};
use crate::Result;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Screen {
    pub(crate) id: String,
    pub(crate) component: String,
    pub(crate) route: String,
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) provenance: String,
}

fn is_document(file: &str) -> bool {
    file.strip_prefix("browserless-dom")
        .and_then(|rest| rest.strip_suffix(".json"))
        .is_some_and(|rest| {
            rest.is_empty()
                || rest.strip_prefix('-').is_some_and(|digest| {
                    !digest.is_empty()
                        && digest
                            .bytes()
                            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
                })
        })
}

/// Drops a machine-readable reason such as ` (input-missing)`.
fn without_reason(message: &str) -> &str {
    message
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(" ("))
        .filter(|(_, reason)| {
            reason.starts_with(|c: char| c.is_ascii_lowercase())
                && reason
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        .map_or(message, |(message, _)| message)
}

fn provenance(model: &Value, id: &str, root: &Value) -> String {
    let diagnostics = rows(&model["diagnostics"]);
    let fallback = format!("{id}: execution unavailable or failed, static fallback");
    let unverified = format!("{id}: executed, unverified");
    let executed = format!("{id}: executed");
    if diagnostics.iter().any(|d| {
        d["code"] == "execution-failed" && without_reason(text(d, "message")) == fallback
    }) {
        "static fallback".into()
    } else if let Some(reason) = diagnostics.iter().find(|d| d["message"] == *unverified) {
        format!("executed, unverified: {}", text(reason, "code"))
    } else if diagnostics
        .iter()
        .any(|d| d["code"] == "browserless-execution" && d["message"] == *executed)
    {
        "executed".into()
    } else if is_document(text(&root["location"], "file")) {
        "browserless DOM, verification unknown".into()
    } else {
        "static or unverified".into()
    }
}

pub(crate) fn records(model: &Value) -> Result<Vec<Screen>> {
    let components = rows(&model["components"]);
    let roots: BTreeMap<_, _> = components
        .iter()
        .map(|c| (text(c, "id"), &c["root"]))
        .collect();
    ensure!(roots.len() == components.len(), "Duplicate component IDs");
    let mut screens: Vec<Screen> = Vec::new();
    for screen in rows(&model["screens"]) {
        let (id, component) = (text(screen, "id"), text(screen, "component"));
        ensure!(!screens.iter().any(|s| s.id == id), "Duplicate screen IDs");
        let root = roots
            .get(component)
            .filter(|_| !id.is_empty() && !component.is_empty())
            .ok_or_else(|| format!("Missing component for {id}"))?;
        let route = ["route", "routeTemplate", "name"]
            .into_iter()
            .find_map(|key| screen[key].as_str())
            .filter(|route| !route.is_empty())
            .ok_or_else(|| format!("Missing screen label for {id}"))?;
        screens.push(Screen {
            id: id.to_owned(),
            component: component.to_owned(),
            route: route.to_owned(),
            name: text(screen, "name").to_owned(),
            kind: text(root, "kind").to_owned(),
            provenance: provenance(model, id, root),
        });
    }
    Ok(screens)
}

#[derive(Clone, Debug)]
pub(crate) struct Card {
    pub(crate) screen: Screen,
    pub(crate) index: usize,
    /// GPUI's select command resolves a route or name before trying an integer.
    pub(crate) value: String,
}

/// GPUI joins the companion model by ID and keeps the primary model's card order.
pub(crate) fn plan(primary: &[Screen], variant: &[Screen]) -> Result<Vec<Card>> {
    ensure!(
        variant.len() == primary.len(),
        "Viewport screen count mismatch"
    );
    primary
        .iter()
        .enumerate()
        .map(|(index, screen)| {
            let other = variant
                .iter()
                .find(|other| {
                    other.id == screen.id
                        && other.component == screen.component
                        && other.route == screen.route
                })
                .ok_or_else(|| format!("Viewport mismatch for {}", screen.id))?;
            let value = format!("+{index}");
            ensure!(
                !primary.iter().any(|s| s.route == value || s.name == value),
                "Ambiguous card index {value}"
            );
            Ok(Card {
                screen: other.clone(),
                index,
                value,
            })
        })
        .collect()
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Selection {
    pub(crate) route: String,
    pub(crate) error: Option<String>,
    pub(crate) waiting: Option<bool>,
}

/// The state that the GPUI viewer publishes on its document.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct State {
    pub(crate) selected: Option<usize>,
    pub(crate) selection: Option<Selection>,
    pub(crate) selected_bounds: Option<Vec<f64>>,
    pub(crate) rail_width: f64,
    pub(crate) inspector_open: bool,
    pub(crate) viewport: [u32; 2],
    pub(crate) ready: bool,
    pub(crate) loading: bool,
    pub(crate) renderer: String,
    pub(crate) error: Option<String>,
    pub(crate) pan: [f64; 2],
    pub(crate) active_project: String,
    pub(crate) memory: f64,
    pub(crate) cards: usize,
    pub(crate) painted: usize,
    pub(crate) in_view: Vec<String>,
    pub(crate) inexact: usize,
    pub(crate) visible: usize,
    pub(crate) filter: String,
    pub(crate) tab: String,
    pub(crate) projects: Vec<Entry>,
    pub(crate) theme: String,
    pub(crate) has_diff: bool,
    pub(crate) comment_count: usize,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct Entry {
    pub(crate) key: String,
}

impl State {
    pub(crate) fn route(&self) -> Option<&str> {
        self.selection.as_ref().map(|s| s.route.as_str())
    }

    pub(crate) fn failure(&self) -> Option<&str> {
        self.selection.as_ref()?.error.as_deref()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Clip {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

/// The visible part of the selected body, without GPUI's title, rail, tools, inspector, rounded
/// shell and selection stroke.
pub(crate) fn body_clip(state: &State, card: &Card, [width, height]: [u32; 2]) -> Result<Clip> {
    let id = &card.screen.id;
    ensure!(state.selected == Some(card.index), "Wrong card for {id}");
    ensure!(
        state.route() == Some(&card.screen.route),
        "Wrong route for {id}"
    );
    if let Some(error) = state.failure() {
        return Err(format!("{id} frame error: {error}").into());
    }
    let Some(&[x, y, w, h]) = state.selected_bounds.as_deref() else {
        return Err(format!("Missing bounds for {id}").into());
    };
    ensure!(
        [x, y, w, h].into_iter().all(f64::is_finite),
        "Missing bounds for {id}"
    );
    let (width, height) = (f64::from(width), f64::from(height));
    let mobile = width < 760.0;
    ensure!(
        !mobile || !state.inspector_open,
        "Mobile inspector covers selected body"
    );
    // GPUI caps the corner radius at 9px and paints a 2px selection stroke. Its inner arc reaches
    // 9 - 7/sqrt(2) = 4.06px along the diagonal. Leave another pixel for antialiasing without
    // clipping small first lines.
    let inset = 6.0;
    let rail = if mobile { 0.0 } else { state.rail_width + 70.0 };
    let inspector = if state.inspector_open { 358.0 } else { 10.0 };
    let tools = if mobile { 60.0 } else { 10.0 };
    let left = (x + inset).max(rail).ceil();
    let top = (y + inset).max(60.0).ceil();
    let right = (x + w - inset).min(width - inspector).floor();
    let bottom = (y + h - inset).min(height - tools).floor();
    ensure!(
        right - left >= 16.0 && bottom - top >= 16.0,
        "No visible body for {id}"
    );
    Ok(Clip {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    })
}

/// Counts local transitions, not unique colors, so a smooth gradient alone cannot pass as screen
/// content.
pub(crate) fn has_body_detail(pixels: &[[u8; 4]], width: usize) -> bool {
    pixels
        .chunks(width.max(1))
        .flat_map(|row| row.windows(2))
        .filter(|pair| {
            pair[0]
                .iter()
                .zip(&pair[1])
                .take(3)
                .any(|(a, b)| a.abs_diff(*b) >= 16)
        })
        .take(16)
        .count()
        == 16
}

fn model_file(project: &str, width: u32) -> String {
    let suffix = if width == 390 { "" } else { "-1440x920" };
    format!("/demo/archive/{project}/expanded-model{suffix}.json")
}

/// Checks that the viewer reads one expanded model for each size it shows, and never the source.
#[derive(Default)]
pub(crate) struct Reads {
    observed: Vec<String>,
    expected: Vec<String>,
}

impl Reads {
    pub(crate) fn request(&mut self, file: &str) {
        let model = file
            .strip_prefix("/demo/archive/")
            .and_then(|rest| rest.split_once('/'))
            .filter(|(project, _)| !project.is_empty())
            .and_then(|(_, name)| name.strip_suffix(".json"));
        if model.is_some_and(|name| {
            name == "source-model" || (name.starts_with("expanded-model") && !name.contains('/'))
        }) {
            self.observed.push(file.to_owned());
        }
    }

    pub(crate) fn painted(&mut self, project: &str, width: u32) -> Result {
        ensure!(matches!(width, 390 | 1440), "Unexpected width {width}");
        let file = model_file(project, width);
        if !self.expected.contains(&file) {
            self.expected.push(file);
        }
        ensure!(
            self.observed == self.expected,
            "{project} unexpected viewport model reads at {width}: {:?}",
            self.observed
        );
        Ok(())
    }
}
