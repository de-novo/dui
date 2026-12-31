//! Document-level facts: the render environment, root font size, colour scheme and canvas
//! background.

use crate::inline_svg::page_references::PageReferences;
use crate::{RValue, condition_applies, dark_page, resolve_style_value};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct RenderEnv {
    pub width: f32,
    pub height: f32,
    pub font_scale: f32,
    pub root_font_size: f32,
    /// Device pixels in a CSS pixel, for text whose advances are whole device pixels.
    pub device_scale: f32,
    pub color_scheme: String,
    pub color_scheme_unproven: bool,
    pub unresolved_labels: bool,
    pub asset_dir: Option<PathBuf>,
    /// What the inline drawings of the page use from each other.
    pub page_references: PageReferences,
    /// The model is one of a page that ran. Its styles come from all style sheets of the page.
    pub executed: bool,
}

impl Default for RenderEnv {
    fn default() -> Self {
        Self {
            width: 390.0,
            height: 844.0,
            font_scale: 1.0,
            root_font_size: 16.0,
            device_scale: 1.0,
            color_scheme: "light".to_owned(),
            color_scheme_unproven: false,
            unresolved_labels: true,
            asset_dir: None,
            page_references: PageReferences::default(),
            executed: false,
        }
    }
}

impl RenderEnv {
    /// The viewer opens in light mode. Each document keeps its own scheme
    /// until the user explicitly selects a theme for the preview.
    pub(crate) fn viewer() -> Self {
        Self {
            color_scheme_unproven: true,
            ..Self::default()
        }
    }

    pub(crate) fn toggle_preview_scheme(&mut self) {
        self.color_scheme = if self.color_scheme == "dark" {
            "light"
        } else {
            "dark"
        }
        .into();
        self.color_scheme_unproven = false;
    }
}

pub(crate) fn expanded_root_font_size(model: &Value) -> Option<f32> {
    let length = model.get("documentStyle")?.get("rootFontSize")?;
    if length.get("unit").and_then(Value::as_str) != Some("px") {
        return None;
    }
    length
        .get("value")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value > 0.0)
        .map(|value| value as f32)
}

pub fn proven_document_color_scheme(model: &Value) -> Option<&str> {
    match model.get("documentStyle")?.get("colorScheme")?.as_str()? {
        scheme @ ("light" | "dark") => Some(scheme),
        _ => None,
    }
}

pub fn resolve_document_color_scheme(model: &Value, explicit: Option<&str>) -> (String, bool) {
    if let Some(scheme) = explicit.filter(|scheme| matches!(*scheme, "light" | "dark")) {
        return (scheme.to_owned(), false);
    }
    if let Some(scheme) = proven_document_color_scheme(model) {
        return (scheme.to_owned(), false);
    }
    ("light".to_owned(), true)
}

pub fn render_env_for_model(model: &Value, env: &RenderEnv) -> RenderEnv {
    let mut effective = env.clone();
    if env.color_scheme_unproven {
        (effective.color_scheme, effective.color_scheme_unproven) =
            resolve_document_color_scheme(model, None);
    }
    effective.root_font_size = expanded_root_font_size(model).unwrap_or(16.0);
    effective.page_references = PageReferences::of(model_root(model));
    effective.executed |= model.get("executedDocument").is_some();
    effective
}

pub(crate) fn model_root(model: &Value) -> Option<&Value> {
    model
        .get("components")
        .and_then(Value::as_array)
        .and_then(|components| components.first())
        .and_then(|component| component.get("root"))
        .or_else(|| model.get("tree"))
        .or_else(|| model.get("root"))
}

pub(crate) fn declaration_background(
    declarations: Option<&Vec<Value>>,
    env: &RenderEnv,
) -> Option<u32> {
    let mut background = None;
    for declaration in declarations.into_iter().flatten() {
        if declaration.get("property").and_then(Value::as_str) != Some("background")
            || !condition_applies(declaration.get("when"), env)
        {
            continue;
        }
        if let Ok(RValue::Color(color)) = resolve_style_value(
            declaration.get("value").unwrap_or(&Value::Null),
            "background",
            &BTreeMap::new(),
            &BTreeMap::new(),
            env,
            env.root_font_size,
            env.width,
            0,
        ) {
            background = Some(color);
        }
    }
    background
}

pub fn canvas_background(model: &Value, env: &RenderEnv) -> u32 {
    own_canvas_background(model, &render_env_for_model(model, env))
}

/// The same in the environment of the model itself: see [`render_env_for_model`].
pub(crate) fn own_canvas_background(model: &Value, env: &RenderEnv) -> u32 {
    let document = model.get("documentStyle");
    let html = document
        .and_then(|style| style.get("root"))
        .and_then(|root| root.get("style"))
        .and_then(Value::as_array);
    let body = document
        .and_then(|style| style.get("body"))
        .and_then(|root| root.get("style"))
        .and_then(Value::as_array);
    if let Some(color) =
        declaration_background(html, env).or_else(|| declaration_background(body, env))
        && color & 0xff != 0
    {
        return color;
    }
    if let Some(root) = model_root(model)
        && let Some(color) =
            declaration_background(root.get("style").and_then(Value::as_array), env)
        && color & 0xff != 0
    {
        return color;
    }
    if let Some(color) = model_root(model)
        .filter(|root| root.get("tag").and_then(Value::as_str) == Some("html"))
        .and_then(|root| root.get("children").and_then(Value::as_array))
        .and_then(|children| {
            children
                .iter()
                .find(|child| child.get("tag").and_then(Value::as_str) == Some("body"))
        })
        .and_then(|body| declaration_background(body.get("style").and_then(Value::as_array), env))
        .filter(|color| color & 0xff != 0)
    {
        return color;
    }
    if dark_page::is_dark(model, env) {
        return dark_page::CANVAS;
    }
    0xffffffff
}

#[cfg(test)]
mod tests;
