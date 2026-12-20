#![cfg_attr(target_family = "wasm", no_main)]

#[cfg(target_family = "wasm")]
use dui_render_gpui::viewer::{Archive, Viewer, demo};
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
fn load_fonts(cx: &gpui::App, fallback: Vec<u8>) -> Result<(), String> {
    cx.text_system()
        .add_fonts(vec![
            Cow::Borrowed(damascene_fonts_roboto::ROBOTO_REGULAR),
            Cow::Borrowed(damascene_fonts_roboto::ROBOTO_MEDIUM),
            Cow::Borrowed(damascene_fonts_roboto::ROBOTO_BOLD),
            Cow::Borrowed(damascene_fonts_roboto::ROBOTO_ITALIC),
            Cow::Owned(fallback),
        ])
        .map_err(|error| format!("failed to load viewer fonts: {error:#}"))
}

#[cfg(target_family = "wasm")]
async fn fetch(url: &str) -> Result<web_sys::Response, String> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    let window = web_sys::window().ok_or("Missing window")?;
    let response = JsFuture::from(window.fetch_with_str(url))
        .await
        .map_err(|_| "Fetch failed")?
        .dyn_into::<web_sys::Response>()
        .map_err(|_| "Invalid response")?;
    if !response.ok() {
        return Err(format!("HTTP {}", response.status()));
    }
    Ok(response)
}

#[cfg(target_family = "wasm")]
async fn download(url: &str) -> Result<String, String> {
    wasm_bindgen_futures::JsFuture::from(
        fetch(url)
            .await?
            .text()
            .map_err(|_| "Cannot read response")?,
    )
    .await
    .map_err(|_| "Archive download failed")?
    .as_string()
    .ok_or_else(|| "Expected JSON text".into())
}

#[cfg(target_family = "wasm")]
async fn fallback_font() -> Result<Vec<u8>, String> {
    let buffer = fetch("fonts/DroidSansFallback.ttf")
        .await?
        .array_buffer()
        .map_err(|_| "Cannot read fallback font")?;
    let bytes = wasm_bindgen_futures::JsFuture::from(buffer)
        .await
        .map_err(|_| "Font download failed")?;
    Ok(web_sys::js_sys::Uint8Array::new(&bytes).to_vec())
}

#[cfg(target_family = "wasm")]
async fn archive() -> Result<Archive, String> {
    let location = web_sys::window().ok_or("Missing window")?.location();
    let page = location.href().map_err(|_| "Missing page URL")?;
    let query = web_sys::Url::new(&page)
        .map_err(|_| "Invalid URL")?
        .search_params();
    let Some(path) = query.get("archive") else {
        return Archive::read(&demo());
    };
    if path.is_empty() {
        return Err("Missing archive URL".into());
    }
    let url = web_sys::Url::new_with_base(&path, &page).map_err(|_| "Invalid archive URL")?;
    if !url.pathname().ends_with(".json") && matches!(url.protocol().as_str(), "http:" | "https:") {
        url.set_pathname(&format!(
            "{}/graph.json",
            url.pathname().trim_end_matches('/')
        ));
    }
    let text = download(&url.href()).await?;
    if !url.pathname().ends_with("/graph.json") && !url.pathname().ends_with("/overview.json") {
        return Archive::read(&text);
    }
    let index: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let mut models = std::collections::BTreeMap::new();
    for entry in std::iter::once(&index).chain(
        index
            .get("nodes")
            .unwrap_or(&index["screens"])
            .as_array()
            .into_iter()
            .flatten(),
    ) {
        let Some(file) = entry["sourceModel"].as_str() else {
            continue;
        };
        if models.contains_key(file) {
            continue;
        }
        // Only follow relative archive members. Never follow a URL or parent traversal
        // supplied by a graph, even when the graph itself was explicitly selected.
        if file.trim() != file
            || file.chars().any(char::is_control)
            || file.split('/').any(|part| {
                part.is_empty() || part == ".." || part.contains([':', '%', '?', '#', '\\'])
            })
        {
            return Err("Invalid source model path".into());
        }
        let member =
            web_sys::Url::new_with_base(file, &url.href()).map_err(|_| "Invalid model URL")?;
        if member.origin() != url.origin() {
            return Err("Invalid model origin".into());
        }
        let model = download(&member.href())
            .await
            .and_then(|s| Archive::read(&s));
        models.insert(file.to_owned(), model);
    }
    Archive::from_run(&index, &models)
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(module = "/bridge.js")]
extern "C" {
    fn connect(dispatch: wasm_bindgen::JsValue);
}

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub async fn start() {
    gpui_platform::web_init();
    write_state(json!({"ready":false,"loading":true}));
    let fallback = fallback_font().await;
    let input = archive().await;
    let (width, height) = viewport_size();
    gpui_platform::single_threaded_web().run(move |cx| {
        if let Err(error) = fallback.and_then(|bytes| load_fonts(cx, bytes)) {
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
        cx.spawn(async move |cx| match opening.await {
            Ok(handle) => {
                let mut app = cx.clone();
                let dispatch = wasm_bindgen::closure::Closure::<dyn FnMut(String, String)>::new(
                    move |command: String, value: String| {
                        let _ = handle.update(&mut app, |viewer, window, cx| {
                            viewer.web_input(&command, value, window, cx)
                        });
                    },
                );
                connect(dispatch.into_js_value());
            }
            Err(error) => {
                write_state(
                    json!({"ready":false,"error":format!("Failed to open GPUI window: {error}")}),
                );
            }
        })
        .detach();
    });
}
