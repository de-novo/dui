#![cfg_attr(target_family = "wasm", no_main)]

#[cfg(target_family = "wasm")]
use dui_render_gpui::{
    RenderEnv, SharedLayout, analyze_model, canvas_background, layout_shared, render_env_for_model,
    render_shared_tree, resolve_document_color_scheme, shared_paint_context,
};
#[cfg(target_family = "wasm")]
use gpui::prelude::*;
#[cfg(target_family = "wasm")]
use gpui::{Bounds, Context, Window, WindowBounds, WindowOptions, div, px, size};
#[cfg(target_family = "wasm")]
use serde_json::{Value, json};
#[cfg(target_family = "wasm")]
use std::{borrow::Cow, cell::RefCell, rc::Rc};

#[cfg(not(target_family = "wasm"))]
fn main() {
    eprintln!("dui-render-gpui-web is a wasm-only binary; build it for wasm32-unknown-unknown");
    std::process::exit(2);
}

#[cfg(target_family = "wasm")]
const MODEL_JSON: &str = include_str!("../../fixtures/basic.json");

#[cfg(target_family = "wasm")]
struct SharedState {
    layout: SharedLayout,
    context: dui_render_gpui::SharedPaintContext,
    background: u32,
}

#[cfg(target_family = "wasm")]
struct ModelView {
    env: RenderEnv,
    shared: Option<SharedState>,
}

#[cfg(target_family = "wasm")]
impl Render for ModelView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl gpui::IntoElement {
        if let Some(shared) = &self.shared {
            return div().size_full().child(render_shared_tree(
                &shared.layout.tree,
                &shared.context,
                &self.env,
                shared.layout.coverage.clone(),
                shared.background,
            ));
        }
        div().size_full()
    }
}

#[cfg(target_family = "wasm")]
fn viewport_size() -> (f32, f32) {
    let Some(window) = web_sys::window() else {
        return (390.0, 844.0);
    };
    let width = window
        .inner_width()
        .ok()
        .and_then(|value| value.as_f64())
        .unwrap_or(390.0) as f32;
    let height = window
        .inner_height()
        .ok()
        .and_then(|value| value.as_f64())
        .unwrap_or(844.0) as f32;
    (width.max(1.0), height.max(1.0))
}

#[cfg(target_family = "wasm")]
fn write_state(state: Value) {
    if let Some(window) = web_sys::window()
        && let Some(document) = window.document()
        && let Some(root) = document.document_element()
        && let Ok(text) = serde_json::to_string(&state)
    {
        let _ = root.set_attribute("data-dui-gpui", &text);
    }
}

#[cfg(target_family = "wasm")]
fn load_fonts(cx: &gpui::App) -> Result<(), String> {
    cx.text_system()
        .add_fonts(vec![
            Cow::Borrowed(damascene_fonts_roboto::ROBOTO_REGULAR),
            Cow::Borrowed(damascene_fonts_roboto::ROBOTO_MEDIUM),
            Cow::Borrowed(damascene_fonts_roboto::ROBOTO_BOLD),
            Cow::Borrowed(damascene_fonts_roboto::ROBOTO_ITALIC),
        ])
        .map_err(|error| format!("failed to load embedded Roboto fonts: {error:#}"))
}

#[cfg(target_family = "wasm")]
fn run() {
    let model: Value = match serde_json::from_str(MODEL_JSON) {
        Ok(model) => model,
        Err(error) => {
            write_state(json!({
                "ready": false,
                "renderer": "gpui",
                "error": format!("embedded fixture JSON is invalid: {error}"),
            }));
            return;
        }
    };
    let (width, height) = viewport_size();
    let (color_scheme, color_scheme_unproven) = resolve_document_color_scheme(&model, None);
    let env = RenderEnv {
        width,
        height,
        font_scale: 1.0,
        root_font_size: 16.0,
        color_scheme,
        color_scheme_unproven,
        unresolved_labels: true,
        asset_dir: None,
    };
    let report = analyze_model(&model, &env);
    let unresolved_count = report.unresolved.len();
    let unrenderable_count = report.unrenderable.len();
    gpui_platform::single_threaded_web().run(move |cx| {
        if let Err(error) = load_fonts(cx) {
            write_state(json!({
                "ready": false,
                "renderer": "gpui",
                "error": error,
            }));
            return;
        }
        struct Outcome {
            error: Option<String>,
            missing: usize,
            total: usize,
            probe_missing: usize,
        }
        let outcome = Rc::new(RefCell::new(Outcome {
            error: None,
            missing: 0,
            total: 0,
            probe_missing: 0,
        }));
        let outcome_write = outcome.clone();
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: gpui::point(px(0.0), px(0.0)),
                    size: size(px(width), px(height)),
                })),
                titlebar: None,
                focus: false,
                show: true,
                ..Default::default()
            },
            move |window, cx| {
                let effective_env = render_env_for_model(&model, &env);
                let mut shared = None;
                match layout_shared(&model, &effective_env, None, window.text_system().clone()) {
                    Ok(layout) => {
                        outcome_write.borrow_mut().missing = layout.coverage.missing.get();
                        outcome_write.borrow_mut().total = layout.coverage.total.get();
                        outcome_write.borrow_mut().probe_missing = layout.probe_missing;
                        match shared_paint_context(&model, &effective_env) {
                            Some(context) => {
                                let background = canvas_background(&model, &effective_env);
                                shared = Some(SharedState {
                                    layout,
                                    context,
                                    background,
                                });
                            }
                            None => {
                                outcome_write.borrow_mut().error =
                                    Some("shared paint context is unavailable".to_owned());
                            }
                        }
                    }
                    Err(error) => {
                        outcome_write.borrow_mut().error = Some(error);
                    }
                }
                cx.new(|_| ModelView {
                    env: effective_env,
                    shared,
                })
            },
        );
        cx.spawn(async move |_cx| match opening.await {
            Ok(_) => {
                let outcome = outcome.borrow();
                if let Some(error) = &outcome.error {
                    write_state(json!({
                        "ready": false,
                        "renderer": "gpui",
                        "error": error,
                    }));
                } else {
                    write_state(json!({
                        "ready": true,
                        "renderer": "gpui",
                        "layoutMode": "shared",
                        "width": width,
                        "height": height,
                        "unresolved": unresolved_count,
                        "unrenderable": unrenderable_count,
                        "glyphCoverage": {
                            "missing": outcome.missing,
                            "total": outcome.total,
                            "probeMissing": outcome.probe_missing,
                        },
                    }));
                }
            }
            Err(error) => {
                write_state(json!({
                    "ready": false,
                    "renderer": "gpui",
                    "error": format!("failed to open GPUI web window: {error}"),
                }));
            }
        })
        .detach();
    });
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    gpui_platform::web_init();
    run();
}
