//! `--snapshot-out`: draws the window offscreen into a PNG and reports what it shows.

#[cfg(test)]
mod emoji_text;
#[cfg(test)]
mod link_pictures;
#[cfg(test)]
mod replay_tests;
#[cfg(test)]
mod zoomed_text;
use crate::{options::LaunchOptions, tokens, view::DuiDesktopView};
use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Entity, HeadlessAppContext, PlatformHeadlessRenderer,
    PlatformTextSystem, Window, WindowBounds, WindowOptions,
    assets::Assets,
    component::{Theme, TitleBar},
    px, size,
    test::{TestQueryExt, TestWindowExt},
};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    fs::{self, File},
    io::BufWriter,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

/// The desktop's app setup without a window on the screen.
pub fn headless_app() -> HeadlessAppContext {
    let fonts = gpui_kit::platform::current_platform(true).text_system();
    app_with(fonts, gpui_kit::platform::current_headless_renderer)
}

/// [`headless_app`] for frames that are laid out and measured, but not drawn. Unlike it, tests
/// can open this one beside each other.
#[cfg(test)]
pub fn undrawn_app() -> HeadlessAppContext {
    app_with(test_fonts(), || Ok(None))
}

/// [`undrawn_app`] for frames whose pixels a test reads.
#[cfg(test)]
pub fn drawn_app() -> HeadlessAppContext {
    app_with(test_fonts(), gpui_kit::platform::current_headless_renderer)
}

#[cfg(test)]
fn test_fonts() -> Arc<dyn PlatformTextSystem> {
    #[cfg(target_os = "macos")]
    return Arc::new(gpui_platform_apple::AppleTextSystem::new());
    #[cfg(not(target_os = "macos"))]
    gpui_kit::platform::current_platform(true).text_system()
}

fn app_with<R>(fonts: Arc<dyn PlatformTextSystem>, renderer: R) -> HeadlessAppContext
where
    R: Fn() -> gpui_kit::Result<Option<Box<dyn PlatformHeadlessRenderer>>> + 'static,
{
    let mut cx = HeadlessAppContext::with_platform(fonts.clone(), Arc::new(Assets), renderer);
    cx.update(|app| {
        dui_render_gpui::register_text_system(app, fonts);
        gpui_kit::init(app);
    });
    cx
}

fn write_rgba_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create snapshot dir: {e}"))?;
    }
    let file = File::create(path).map_err(|e| format!("create png: {e}"))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| format!("png header: {e}"))?;
    writer
        .write_image_data(rgba)
        .map_err(|e| format!("png write: {e}"))
}

fn collect_elements(window: &Window) -> Vec<Value> {
    window
        .elements()
        .into_iter()
        .filter_map(|el| {
            let label = match el.role() {
                Some(gpui_kit::Role::Label) => el.label().or_else(|| el.value()),
                _ => el.label(),
            }?;
            let trimmed = label.trim();
            if trimmed.is_empty() {
                return None;
            }
            Some(json!({
                "role": el.role().map(|r| format!("{r:?}")),
                "label": trimmed,
            }))
        })
        .collect()
}

/// The window once every card that it shows first is drawn.
pub fn open_offscreen(
    cx: &mut HeadlessAppContext,
    opts: LaunchOptions,
) -> Result<(AnyWindowHandle, Entity<DuiDesktopView>), String> {
    let (handle, view) = open_unsettled(cx, opts)?;
    settle(cx, handle, &view)?;
    Ok((handle, view))
}

pub(crate) fn open_unsettled(
    cx: &mut HeadlessAppContext,
    opts: LaunchOptions,
) -> Result<(AnyWindowHandle, Entity<DuiDesktopView>), String> {
    let extent = (opts.viewport_width, opts.viewport_height);
    open_view(cx, extent, move |window, cx| {
        cx.new(|cx| DuiDesktopView::new(opts, window, cx))
    })
}

fn open_view<V: gpui_kit::Render + 'static>(
    cx: &mut HeadlessAppContext,
    extent: (u32, u32),
    build: impl FnOnce(&mut Window, &mut gpui_kit::App) -> Entity<V> + 'static,
) -> Result<(AnyWindowHandle, Entity<V>), String> {
    let extent = size(px(extent.0 as f32), px(extent.1 as f32));
    let built: Rc<RefCell<Option<Entity<V>>>> = Rc::default();
    let opening = cx.update(|cx| {
        let built = built.clone();
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: extent,
                })),
                focus: false,
                show: false,
                ..TitleBar::window_options()
            },
            cx,
            move |window, cx| {
                let view = build(window, cx);
                *built.borrow_mut() = Some(view.clone());
                view
            },
        )
    });
    // The window opens asynchronously. The headless scheduler cannot wait on the task,
    // so run it until nothing is left to do and take the window it opened.
    cx.run_until_parked();
    drop(opening);
    let handle = cx
        .update(|cx| cx.windows().last().copied())
        .ok_or("open offscreen desktop window: no window opened")?;
    let view = built
        .borrow_mut()
        .take()
        .ok_or("open offscreen desktop window: no view was built")?;
    Ok((handle, view))
}

const RENDERER: &str = if cfg!(target_os = "macos") {
    "metal"
} else {
    "wgpu"
};

/// How long the followed server may take for a picture.
const PATIENCE: Duration = Duration::from_secs(120);
/// How often the window is asked for a new picture.
const LOOK: Duration = Duration::from_millis(20);

#[derive(Clone, Copy, PartialEq)]
enum SnapshotFrame {
    Preview,
    Picture(u64, bool),
}

impl SnapshotFrame {
    fn shown(view: &DuiDesktopView) -> Option<Self> {
        if view.preview_only() {
            Some(Self::Preview)
        } else {
            view.settled_picture()
                .map(|(number, current)| Self::Picture(number, current))
        }
    }
}

/// Closing this window update finishes deferred visibility bookkeeping.
/// Capture the resulting scene before polling the server again.
pub(crate) fn render_frame(
    cx: &mut HeadlessAppContext,
    handle: AnyWindowHandle,
) -> Result<(), String> {
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .map_err(|e| format!("render offscreen frame: {e}"))
}

/// Draws frames until every card that they show is drawn, or says why it cannot be.
pub(crate) fn settle(
    cx: &mut HeadlessAppContext,
    handle: AnyWindowHandle,
    view: &Entity<DuiDesktopView>,
) -> Result<(), String> {
    settle_within(cx, handle, view, PATIENCE)
}

/// [`settle`], or which card is missing after `limit`.
pub(crate) fn settle_within(
    cx: &mut HeadlessAppContext,
    handle: AnyWindowHandle,
    view: &Entity<DuiDesktopView>,
    limit: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + limit;
    loop {
        render_frame(cx, handle)?;
        let waits = cx.read_entity(view, |view, _| view.waits_for().map(str::to_owned));
        let Some(screen) = waits else { return Ok(()) };
        if Instant::now() >= deadline {
            return Err(format!("the card of {screen} was not drawn in time"));
        }
        cx.advance_clock(LOOK);
        cx.run_until_parked();
    }
}

/// Runs the window until the server said something newer than `shown` about its screen: a
/// picture, or why the last one does not show. The headless clock stands still by itself, so it goes on with the real one.
fn next_picture(
    cx: &mut HeadlessAppContext,
    handle: AnyWindowHandle,
    view: &Entity<DuiDesktopView>,
    shown: Option<SnapshotFrame>,
    out: &Path,
) -> Result<(SnapshotFrame, Value), String> {
    let deadline = Instant::now() + PATIENCE;
    while Instant::now() < deadline {
        // Process answers before drawing. Read the identity, actual paint
        // and report from one frame with no event turn in between.
        cx.run_until_parked();
        render_frame(cx, handle)?;
        let captured = cx
            .update_window(handle, |_, window, cx| {
                let view = view.read(cx);
                if view.waits_for().is_some() {
                    return None;
                }
                let frame = SnapshotFrame::shown(view)?;
                if Some(frame) == shown {
                    return None;
                }
                Some(capture(window, out).map(|mut picture| {
                    picture["live"] = view.live_report();
                    picture["liveCard"] = view
                        .live_card_report(&picture["live"])
                        .unwrap_or(Value::Null);
                    (frame, picture)
                }))
            })
            .map_err(|e| format!("render offscreen frame: {e}"))?;
        if let Some(result) = captured {
            return result;
        }
        thread::sleep(LOOK);
        cx.advance_clock(LOOK);
    }
    let (error, waits) = cx.read_entity(view, |view, _| {
        (view.error(), view.waits_for().map(str::to_owned))
    });
    Err(error.unwrap_or_else(|| match waits {
        Some(screen) => format!("the card of {screen} was not drawn in time"),
        None => "the followed server gave no new picture".to_owned(),
    }))
}

/// `out` for the first picture, then `out` with the picture's place before the extension.
fn numbered(out: &Path, place: usize) -> PathBuf {
    if place == 1 {
        return out.to_owned();
    }
    let stem = out.file_stem().unwrap_or_default().to_string_lossy();
    out.with_file_name(format!("{stem}-{place}.png"))
}

fn capture(window: &Window, out: &Path) -> Result<Value, String> {
    let elements = collect_elements(window);
    let img = window
        .render_to_image()
        .map_err(|e| format!("capture desktop screenshot: {e}"))?;
    let (width, height) = img.dimensions();
    write_rgba_png(out, width, height, &img.into_raw())?;
    Ok(json!({
        "snapshot": out.display().to_string(),
        "pixelWidth": width,
        "pixelHeight": height,
        "elements": elements,
    }))
}

pub fn run_snapshot(opts: LaunchOptions, out: &Path) -> Result<Value, String> {
    if let Err(err) = gpui_kit::platform::current_headless_renderer() {
        return Err(format!("offscreen renderer unavailable: {err}"));
    }
    let mut cx = headless_app();
    cx.update(|app| Theme::change(tokens::theme_mode(opts.dark), None, app));
    let dui_home = opts.dui_home.display().to_string();
    let (live, wanted) = (opts.live.is_some(), opts.snapshot_pictures);
    if live {
        // The answers of the server come from other threads.
        cx.allow_parking();
    }
    let (handle, view) = open_offscreen(&mut cx, opts)?;

    let mut shown = None;
    let mut pictures = Vec::new();
    if live {
        for place in 1..=wanted {
            let (frame, picture) =
                next_picture(&mut cx, handle, &view, shown, &numbered(out, place))?;
            shown = Some(frame);
            pictures.push(picture);
        }
    } else {
        settle(&mut cx, handle, &view)?;
        let picture = cx
            .update_window(handle, |_, window, _| capture(window, out))
            .map_err(|e| format!("render offscreen frame: {e}"))??;
        pictures.push(picture);
    }
    let summary = cx.read_entity(&view, |view, _| view.summary());

    let mut report = pictures.first().cloned().unwrap_or_default();
    report["ok"] = json!(true);
    report["duiHome"] = json!(dui_home);
    report["summary"] = json!(summary);
    report["renderer"] = json!(RENDERER);
    if live {
        report["pictures"] = json!(pictures);
    }
    Ok(report)
}

/// Read the selection and pixels from the same rendered frame. A pending
/// selection must not replace the last picture with a different visit.
fn replay_frame(
    cx: &mut HeadlessAppContext,
    handle: AnyWindowHandle,
    view: &Entity<dui_render_gpui::viewer::Viewer>,
    out: &Path,
) -> Result<Option<Value>, String> {
    cx.run_until_parked();
    render_frame(cx, handle)?;
    cx.update_window(handle, |_, window, cx| {
        let state = view
            .read(cx)
            .replay_selection()
            .ok_or("No selected replay visit")?;
        if state["waiting"] != false {
            return Ok(None);
        }
        if let Some(message) = state["error"].as_str() {
            return Err(message.to_owned());
        }
        let mut picture = capture(window, out)?;
        picture["ok"] = json!(true);
        picture["renderer"] = json!(RENDERER);
        picture["selection"] = state;
        Ok(Some(picture))
    })
    .map_err(|e| format!("render replay frame: {e}"))?
}

pub fn replay(
    opts: LaunchOptions,
    input: (dui_render_gpui::viewer::Archive, String),
    out: &Path,
) -> Result<Value, String> {
    let mut cx = headless_app();
    let (handle, view) = open_view(
        &mut cx,
        (opts.viewport_width, opts.viewport_height),
        move |window, cx| {
            cx.new(|cx| dui_render_gpui::viewer::Viewer::new(Ok(input), |_| {}, window, cx))
        },
    )?;
    let start = Instant::now();
    loop {
        if let Some(picture) = replay_frame(&mut cx, handle, &view, out)? {
            return Ok(picture);
        }
        if start.elapsed() >= PATIENCE {
            return Err("Timed out drawing the selected visit".into());
        }
        thread::sleep(LOOK);
        cx.advance_clock(LOOK);
    }
}
