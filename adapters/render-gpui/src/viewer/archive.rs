use crate::{
    RenderEnv, RenderReport, SharedLayout, SharedPaintContext, analyze_model, canvas_background,
    layout_shared, render_env_for_model, shared_paint_context,
};
use dui_core::source_model::{EdgeTarget, Expr, Slot, SourceModel, TypeRef};
use gpui::Window;
use serde_json::{Value, json};
use std::rc::Rc;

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

pub struct Card {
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
    fn model(&self, metadata: &Value) -> Value {
        let mut model = metadata.clone();
        let mut component = self.component.clone();
        bind_text(&mut component["root"], &self.choices);
        model["components"] = Value::Array(vec![component]);
        model
    }

    fn layout(
        &self,
        metadata: &Value,
        env: &RenderEnv,
        window: &Window,
    ) -> Result<Rc<Frame>, String> {
        let model = self.model(metadata);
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
    metadata: Value,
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
        let mut cards = vec![];
        for screen in &model.screens {
            let component = model
                .component(&screen.component)
                .ok_or("Missing screen component")?;
            let loc = &screen.location;
            cards.push(Card {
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
        // The adapter layout and style APIs both resolve the first component.
        // Share document facts and project only the current screen into that position.
        let mut metadata = serde_json::to_value(model).map_err(|e| e.to_string())?;
        for key in ["components", "screens", "edges"] {
            metadata[key] = json!([]);
        }
        Ok(Self {
            cards,
            edges,
            metadata,
        })
    }

    pub fn layout(&mut self, env: &RenderEnv, window: &Window, only: Option<usize>) {
        for (i, card) in self.cards.iter_mut().enumerate() {
            if only.is_none_or(|n| n == i) {
                card.frame = card.layout(&self.metadata, env, window);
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
        let before = card.model(&archive.metadata);
        card.choices[0].cycle();
        let after = card.model(&archive.metadata);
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
}
