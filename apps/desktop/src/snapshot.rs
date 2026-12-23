//! `--snapshot-out`: draws the window offscreen into a PNG and reports what it shows.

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
    path::Path,
    rc::Rc,
    sync::Arc,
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
    #[cfg(target_os = "macos")]
    let fonts = Arc::new(gpui_platform_apple::AppleTextSystem::new());
    #[cfg(not(target_os = "macos"))]
    let fonts = gpui_kit::platform::current_platform(true).text_system();
    app_with(fonts, || Ok(None))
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

pub fn open_offscreen(
    cx: &mut HeadlessAppContext,
    opts: LaunchOptions,
) -> Result<(AnyWindowHandle, Entity<DuiDesktopView>), String> {
    let extent = size(
        px(opts.viewport_width as f32),
        px(opts.viewport_height as f32),
    );
    let built: Rc<RefCell<Option<Entity<DuiDesktopView>>>> = Rc::default();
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
                let view = cx.new(|cx| DuiDesktopView::new(opts, window, cx));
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

pub fn run_snapshot(opts: LaunchOptions, out: &Path) -> Result<Value, String> {
    if let Err(err) = gpui_kit::platform::current_headless_renderer() {
        return Err(format!("offscreen renderer unavailable: {err}"));
    }
    let mut cx = headless_app();
    cx.update(|app| Theme::change(tokens::theme_mode(opts.dark), None, app));
    let dui_home = opts.dui_home.display().to_string();
    let (handle, view) = open_offscreen(&mut cx, opts)?;

    let elements = cx
        .update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            collect_elements(window)
        })
        .map_err(|e| format!("render offscreen frame: {e}"))?;
    let summary = cx.read_entity(&view, |view, _| view.summary());

    let img = cx
        .capture_screenshot(handle)
        .map_err(|e| format!("capture desktop screenshot: {e}"))?;
    let (pixel_w, pixel_h) = img.dimensions();
    write_rgba_png(out, pixel_w, pixel_h, &img.into_raw())?;

    Ok(json!({
        "ok": true,
        "duiHome": dui_home,
        "snapshot": out.display().to_string(),
        "pixelWidth": pixel_w,
        "pixelHeight": pixel_h,
        "summary": summary,
        "elements": elements,
        "renderer": if cfg!(target_os = "macos") { "metal" } else { "wgpu" },
    }))
}
