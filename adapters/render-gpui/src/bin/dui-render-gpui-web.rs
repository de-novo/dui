#![cfg_attr(target_family = "wasm", no_main)]

#[cfg(target_family = "wasm")]
#[path = "../web/bridge.rs"]
mod bridge;
#[cfg(any(test, target_family = "wasm"))]
#[path = "../web/decisions.rs"]
mod decisions;
#[cfg(any(test, target_family = "wasm"))]
#[path = "../web/review.rs"]
mod review;

#[cfg(target_family = "wasm")]
#[path = "../web/live.rs"]
mod live;

#[cfg(target_family = "wasm")]
use dui_render_gpui::viewer::{
    Archive, CommentList, DiffReport, GlyphFonts, LaunchOptions, ProjectBundle, ProjectManifest,
    SourceInputs, Viewer, builtin_showcase, demo, live::follow, validate_relative_path,
};
#[cfg(target_family = "wasm")]
use gpui::{Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
#[cfg(target_family = "wasm")]
use serde_json::{Value, json};
#[cfg(target_family = "wasm")]
use std::borrow::Cow;

#[cfg(target_family = "wasm")]
#[global_allocator]
static MEMORY: dui_render_gpui::memory::Counted = dui_render_gpui::memory::Counted;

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
fn write_state(mut state: Value) {
    // When this picture was drawn, for whoever measures how long a change takes.
    state["atMs"] = json!(live::now_ms());
    if let Some(window) = web_sys::window()
        && let Some(document) = window.document()
        && let Some(root) = document.document_element()
        && let Ok(text) = serde_json::to_string(&state)
    {
        // A replay has exactly one recorded viewport. Resizing the window
        // can scale the presentation but cannot produce another observation.
        if let Some(button) = document.get_element_by_id("viewport") {
            if state.get("replay").is_some() {
                let _ = button.set_attribute("disabled", "");
            } else {
                let _ = button.remove_attribute("disabled");
            }
        }
        let _ = root.set_attribute("data-dui-gpui", &text);
    }
}

#[cfg(target_family = "wasm")]
fn load_fonts(cx: &gpui::App, fallback: Vec<u8>) -> Result<(), String> {
    dui_render_gpui::set_svg_fallback(&fallback);
    cx.text_system()
        .add_fonts(
            dui_render_gpui::web_faces()
                .map(Cow::Borrowed)
                .into_iter()
                .chain([Cow::Owned(fallback)])
                .collect(),
        )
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
    font_file("fonts/DroidSansFallback.ttf").await
}

/// Draws characters the viewer's own fonts lack with a font of the computer that `dui open`
/// runs on. A static host cannot give one, so it is not asked.
#[cfg(target_family = "wasm")]
fn ask_for_missing_glyphs(cx: &mut gpui::App) {
    let known = std::rc::Rc::new(std::cell::RefCell::new(GlyphFonts::default()));
    cx.on_missing_glyphs(move |missing, cx| {
        let requests = known.borrow_mut().requests(missing);
        if requests.is_empty() {
            return;
        }
        let known = known.clone();
        cx.spawn(async move |cx| {
            let mut files = Vec::new();
            for address in requests {
                // No installed font has it: the empty box stays, as in a browser.
                if let Ok(file) = font_file(&address).await
                    && known.borrow_mut().is_new(&file)
                {
                    files.push(Cow::Owned(file));
                }
            }
            if files.is_empty() {
                return;
            }
            // All at once, so the cards that already stand are drawn again once.
            cx.update(|cx| {
                if cx.text_system().add_fonts(files).is_ok() {
                    cx.refresh_windows();
                }
            });
        })
        .detach();
    })
    .detach();
}

#[cfg(target_family = "wasm")]
async fn font_file(address: &str) -> Result<Vec<u8>, String> {
    let buffer = fetch(address)
        .await?
        .array_buffer()
        .map_err(|_| "Cannot read font")?;
    let bytes = wasm_bindgen_futures::JsFuture::from(buffer)
        .await
        .map_err(|_| "Font download failed")?;
    Ok(web_sys::js_sys::Uint8Array::new(&bytes).to_vec())
}

#[cfg(target_family = "wasm")]
fn resolve_member_url(base: &web_sys::Url, file: &str) -> Result<web_sys::Url, String> {
    // Only follow relative archive members. Never follow a URL or parent traversal
    // supplied by a manifest or graph, even when the index itself was explicitly selected.
    validate_relative_path(file)?;
    let member =
        web_sys::Url::new_with_base(file, &base.href()).map_err(|_| "Invalid member URL")?;
    if member.origin() != base.origin() {
        return Err("Invalid member origin".into());
    }
    Ok(member)
}

#[cfg(target_family = "wasm")]
async fn archive_image(base: &web_sys::Url, name: &str, limit: usize) -> Option<Vec<u8>> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::js_sys::{Function, Promise, Reflect, Uint8Array};
    // The packaged file belongs to this viewer, independently of the
    // location of the archive. The reader verifies its digest before use.
    if name == dui_layout::font_matching::WEB_MONO_FILE {
        return font_file(name)
            .await
            .ok()
            .filter(|bytes| bytes.len() <= limit);
    }
    let member = resolve_member_url(base, name).ok()?;
    let window = web_sys::window()?;
    if member.origin() != window.location().origin().ok()?
        || !matches!(member.protocol().as_str(), "http:" | "https:")
    {
        return None;
    }
    // Never follow redirects. Bound the stream even without Content-Length.
    let call = |object: &JsValue, key: &str| {
        Reflect::get(object, &key.into())
            .ok()?
            .dyn_into::<Function>()
            .ok()?
            .call0(object)
            .ok()
    };
    let options = web_sys::js_sys::Object::new();
    Reflect::set(&options, &"redirect".into(), &"error".into()).ok()?;
    Reflect::set(&options, &"mode".into(), &"same-origin".into()).ok()?;
    let fetch = Reflect::get(&window, &"fetch".into())
        .ok()?
        .dyn_into::<Function>()
        .ok()?;
    let promise = fetch
        .call2(&window, &member.href().into(), &options)
        .ok()?
        .dyn_into::<Promise>()
        .ok()?;
    let response = JsFuture::from(promise)
        .await
        .ok()?
        .dyn_into::<web_sys::Response>()
        .ok()?;
    if !response.ok() {
        return None;
    }
    let reader = call(&Reflect::get(&response, &"body".into()).ok()?, "getReader")?;
    let mut bytes = Vec::with_capacity(limit);
    loop {
        let part = JsFuture::from(call(&reader, "read")?.dyn_into::<Promise>().ok()?)
            .await
            .ok()?;
        if Reflect::get(&part, &"done".into()).ok()?.as_bool()? {
            return Some(bytes);
        }
        let chunk = Reflect::get(&part, &"value".into())
            .ok()?
            .dyn_into::<Uint8Array>()
            .ok()?;
        if chunk.length() as usize > limit - bytes.len() {
            let _ = call(&reader, "cancel");
            return None;
        }
        bytes.extend(chunk.to_vec());
    }
}

/// Reads the models of the run at `base`, each when its screen is looked at.
#[cfg(target_family = "wasm")]
fn member_reader(base: web_sys::Url) -> dui_render_gpui::viewer::Reader {
    std::rc::Rc::new(move |files| {
        let base = base.clone();
        Box::pin(async move {
            let mut archive = Archive::read_first(&files, async |name| {
                download(&resolve_member_url(&base, name)?.href()).await
            })
            .await?;
            archive
                .load_images(async |name, limit| archive_image(&base, name, limit).await)
                .await;
            Ok(archive)
        })
    })
}

#[cfg(target_family = "wasm")]
async fn load_archive_url(
    url: &web_sys::Url,
    viewport: Option<(u32, u32)>,
    extra_inputs: Option<&web_sys::Url>,
    extra_diff: Option<&web_sys::Url>,
    extra_comments: Option<&web_sys::Url>,
) -> Result<Archive, String> {
    let pathname = url.pathname();
    let file = pathname
        .rsplit('/')
        .next()
        .ok_or("Missing archive filename")?;
    let read = async |name: &str| {
        if name == file {
            download(&url.href()).await
        } else {
            download(&resolve_member_url(url, name)?.href()).await
        }
    };
    let mut archive =
        Archive::load_in_turns(file, viewport, read, member_reader(url.clone())).await?;

    archive
        .load_images(async |name, limit| archive_image(url, name, limit).await)
        .await;
    if let Some(inputs_url) = extra_inputs
        && let Ok(raw) = download(&inputs_url.href()).await
        && let Ok(inputs) = SourceInputs::parse(&raw)
    {
        archive.attach_source_inputs(&inputs);
    }
    if let Some(diff_url) = extra_diff
        && let Ok(raw) = download(&diff_url.href()).await
        && let Ok(diff) = DiffReport::parse(&raw)
    {
        archive.attach_diff(diff);
    }
    if let Some(comments_url) = extra_comments
        && let Ok(raw) = download(&comments_url.href()).await
        && let Ok(comments) = CommentList::parse(&raw)
    {
        archive.attach_comments(comments);
    }
    Ok(archive)
}

#[cfg(target_family = "wasm")]
enum LaunchInput {
    Single(Result<(Archive, String), String>),
    Workspace {
        bundles: Vec<ProjectBundle>,
        active: usize,
        manifest_url: Option<web_sys::Url>,
    },
}

#[cfg(target_family = "wasm")]
async fn load_project_entry(
    manifest_url: &web_sys::Url,
    entry: &dui_render_gpui::viewer::ProjectEntry,
    viewport: (u32, u32),
    state: Option<dui_render_gpui::viewer::StateRequest>,
) -> Result<Archive, String> {
    if entry.archive == "builtin:demo" {
        return Archive::read(&demo());
    }
    let archive_url = resolve_member_url(manifest_url, &entry.archive)?;
    if !archive_url.pathname().ends_with(".json")
        && matches!(archive_url.protocol().as_str(), "http:" | "https:")
    {
        archive_url.set_pathname(&format!(
            "{}/graph.json",
            archive_url.pathname().trim_end_matches('/')
        ));
    }
    if let Some(request) = state {
        let url = resolve_member_url(&archive_url, &request.path)?;
        let mut archive = request.read(&download(&url.href()).await?)?;
        archive
            .load_images(async |name, limit| archive_image(&archive_url, name, limit).await)
            .await;
        return Ok(archive);
    }
    let inputs_url = entry
        .source_inputs
        .as_deref()
        .and_then(|p| resolve_member_url(manifest_url, p).ok());
    let diff_url = entry
        .diff
        .as_deref()
        .and_then(|p| resolve_member_url(manifest_url, p).ok());
    let comments_url = entry
        .comments
        .as_deref()
        .and_then(|p| resolve_member_url(manifest_url, p).ok());
    load_archive_url(
        &archive_url,
        Some(viewport),
        inputs_url.as_ref(),
        diff_url.as_ref(),
        comments_url.as_ref(),
    )
    .await
}

#[cfg(target_family = "wasm")]
fn launch_options() -> LaunchOptions {
    web_sys::window()
        .and_then(|window| window.location().href().ok())
        .and_then(|page| web_sys::Url::new(&page).ok())
        .map(|url| {
            let query = url.search_params();
            LaunchOptions::from_params(|key| query.get(key))
        })
        .unwrap_or_default()
}

/// On a `dui open` server, fetch the live comparison named by `?compare=` for the
/// active run. Only runs the manifest marks writable come from `dui open`, so a
/// static host never sends this request and keeps its own `diff.json`.
#[cfg(target_family = "wasm")]
async fn attach_live_diff(
    bundles: &mut [ProjectBundle],
    active: usize,
    options: &LaunchOptions,
    page: &str,
) {
    let Some(bundle) = bundles.get_mut(active) else {
        return;
    };
    let Some(before) = options.compare.as_deref() else {
        return;
    };
    if !bundle.entry.writable_comments
        || bundle.entry.diff.as_deref()
            == Some(&format!("diffs/{before}__{}.json", bundle.entry.key))
    {
        return;
    }
    let Some(path) = options.live_diff_path(&bundle.entry.key) else {
        return;
    };
    let Ok(url) = web_sys::Url::new_with_base(&path, page) else {
        return;
    };
    if let Ok(archive) = bundle.archive.as_mut()
        && let Ok(raw) = download(&url.href()).await
        && let Ok(mut diff) = DiffReport::parse(&raw)
    {
        diff.before_run = before.to_owned();
        diff.after_run = bundle.entry.key.clone();
        archive.attach_diff(diff);
    }
}

#[cfg(target_family = "wasm")]
async fn load_launch(options: &LaunchOptions) -> LaunchInput {
    let Some(window) = web_sys::window() else {
        return LaunchInput::Single(Err("Missing window".into()));
    };
    let Ok(page) = window.location().href() else {
        return LaunchInput::Single(Err("Missing page URL".into()));
    };
    let Ok(parsed_page) = web_sys::Url::new(&page) else {
        return LaunchInput::Single(Err("Invalid URL".into()));
    };
    let query = parsed_page.search_params();

    let implicit = !query.has("manifest") && !query.has("archive");
    let project = options.project.clone();
    if let Some(manifest_path) = query
        .get("manifest")
        .or_else(|| implicit.then(|| "./archive/runs.json".into()))
    {
        if manifest_path.is_empty() {
            return LaunchInput::Single(Err("Missing manifest URL".into()));
        }
        let manifest_url = match web_sys::Url::new_with_base(&manifest_path, &page) {
            Ok(u) => u,
            Err(_) => return LaunchInput::Single(Err("Invalid manifest URL".into())),
        };
        let manifest_text = match download(&manifest_url.href()).await {
            Ok(t) => t,
            Err(_) if implicit => return workspace(builtin_showcase(), project),
            Err(e) => return LaunchInput::Single(Err(e)),
        };
        let manifest = match ProjectManifest::parse(&manifest_text) {
            Ok(m) => m,
            Err(e) => return LaunchInput::Single(Err(e)),
        };
        let active = project
            .as_deref()
            .and_then(|key| manifest.projects.iter().position(|e| e.key == key))
            .unwrap_or(0);
        let mut bundles = Vec::with_capacity(manifest.projects.len());
        for (idx, entry) in manifest.projects.into_iter().enumerate() {
            if idx == active {
                let archive = load_project_entry(
                    &manifest_url,
                    &entry,
                    if viewport_size().0 < 760. {
                        (390, 844)
                    } else {
                        (1440, 920)
                    },
                    None,
                )
                .await;
                bundles.push(ProjectBundle {
                    entry,
                    archive,
                    loaded: true,
                });
            } else {
                bundles.push(ProjectBundle {
                    entry,
                    archive: Ok(Archive::default()),
                    loaded: false,
                });
            }
        }
        attach_live_diff(&mut bundles, active, options, &page).await;
        return LaunchInput::Workspace {
            bundles,
            active,
            manifest_url: Some(manifest_url),
        };
    }

    if let Some(path) = query.get("archive") {
        if path.is_empty() {
            return LaunchInput::Single(Err("Missing archive URL".into()));
        }
        let url = match web_sys::Url::new_with_base(&path, &page) {
            Ok(u) => u,
            Err(_) => return LaunchInput::Single(Err("Invalid archive URL".into())),
        };
        if !url.pathname().ends_with(".json")
            && matches!(url.protocol().as_str(), "http:" | "https:")
        {
            url.set_pathname(&format!(
                "{}/graph.json",
                url.pathname().trim_end_matches('/')
            ));
        }
        url.set_hash("");
        let scope =
            dui_render_gpui::viewer::value_sets::archive_scope("web", url.href().as_bytes());
        return LaunchInput::Single(
            load_archive_url(&url, None, None, None, None)
                .await
                .map(|archive| (archive, scope)),
        );
    }

    LaunchInput::Single(Err("Missing archive".into()))
}

#[cfg(target_family = "wasm")]
fn workspace(bundles: Vec<ProjectBundle>, project: Option<String>) -> LaunchInput {
    let initial = project
        .and_then(|key| bundles.iter().position(|b| b.entry.key == key))
        .unwrap_or(0);
    LaunchInput::Workspace {
        bundles,
        active: initial,
        manifest_url: None,
    }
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
    let options = launch_options();
    let launch = load_launch(&options).await;
    let (width, height) = viewport_size();
    dui_render_gpui::run_application(move |cx| {
        if let Err(error) = fallback.and_then(|bytes| load_fonts(cx, bytes)) {
            write_state(json!({"ready":false,"error":error}));
            return;
        }
        if let LaunchInput::Workspace { bundles, .. } = &launch
            && bundles.iter().any(|bundle| bundle.entry.glyph_fonts)
        {
            ask_for_missing_glyphs(cx);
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
            move |window, cx| {
                cx.new(|cx| {
                    let mut viewer = match launch {
                        LaunchInput::Single(input) => Viewer::new(input, write_state, window, cx),
                        LaunchInput::Workspace {
                            bundles,
                            active,
                            manifest_url,
                        } => {
                            let mut viewer =
                                Viewer::new_workspace(bundles, active, write_state, window, cx);
                            if let Some(base_url) = manifest_url {
                                follow(live::PageServer(base_url.clone()), window, cx);
                                viewer.set_project_loader(
                                    move |index, generation, viewport, state, entry, window, cx| {
                                        let base = base_url.clone();
                                        cx.spawn_in(window, async move |this, cx| {
                                            let archive =
                                                load_project_entry(&base, &entry, viewport, state)
                                                    .await;
                                            let _ = this.update_in(cx, |viewer, window, cx| {
                                                viewer.finish_project_load(
                                                    index, generation, archive, window, cx,
                                                );
                                            });
                                        })
                                        .detach();
                                    },
                                );
                            }
                            viewer
                        }
                    };
                    viewer.apply_launch(&options, window, cx);
                    viewer
                })
            },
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
                connect(dispatch.as_ref().clone());
                bridge::connect(dispatch).expect("install browser controls");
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
