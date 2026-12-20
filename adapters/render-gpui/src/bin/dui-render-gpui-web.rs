#![cfg_attr(target_family = "wasm", no_main)]

#[cfg(target_family = "wasm")]
use dui_render_gpui::viewer::{Viewer, demo};
#[cfg(target_family = "wasm")]
use gpui::{Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
#[cfg(target_family = "wasm")]
use serde_json::{Value, json};
#[cfg(target_family = "wasm")]
use std::borrow::Cow;

#[cfg(not(target_family = "wasm"))]
fn main() {
    eprintln!("dui-render-gpui-web is a wasm-only binary; build it for wasm32-unknown-unknown");
    std::process::exit(2);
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
async fn archive() -> Result<String, String> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    let window = web_sys::window().ok_or("Missing window")?;
    let search = window
        .location()
        .search()
        .map_err(|_| "Cannot read query")?;
    let query = web_sys::UrlSearchParams::new_with_str(&search).map_err(|_| "Invalid query")?;
    let Some(url) = query.get("archive") else {
        return Ok(demo());
    };
    if url.is_empty() {
        return Err("Missing archive URL".into());
    }
    let response = JsFuture::from(window.fetch_with_str(&url))
        .await
        .map_err(|_| "Archive fetch failed")?
        .dyn_into::<web_sys::Response>()
        .map_err(|_| "Invalid response")?;
    if !response.ok() {
        return Err(format!("HTTP {}", response.status()));
    }
    JsFuture::from(response.text().map_err(|_| "Cannot read response")?)
        .await
        .map_err(|_| "Archive download failed")?
        .as_string()
        .ok_or_else(|| "Expected JSON text".into())
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub async fn start() {
    gpui_platform::web_init();
    write_state(json!({"ready":false,"loading":true}));
    let input = archive().await;
    let (width, height) = viewport_size();
    gpui_platform::single_threaded_web().run(move |cx| {
        if let Err(error) = load_fonts(cx) {
            write_state(json!({"ready":false,"error":error}));
            return;
        }
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: gpui::point(px(0.), px(0.)),
                    size: size(px(width), px(height)),
                })),
                titlebar: None,
                focus: true,
                show: true,
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| Viewer::new(input, write_state, window, cx)),
        );
        cx.spawn(async move |_| {
            if let Err(error) = opening.await {
                write_state(
                    json!({"ready":false,"error":format!("Failed to open GPUI window: {error}")}),
                );
            }
        })
        .detach();
    });
}
