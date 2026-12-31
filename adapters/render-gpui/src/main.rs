//! Experimental GPUI-backed expanded source-model viewer.
//!
//! This binary intentionally opens one real GPUI window so the host capture driver can
//! screenshot that window. It is an opt-in evidence path, never part of the default map path.

use dui_render_gpui::{
    RenderEnv, RenderReport, SharedLayout, analyze_model, canvas_background,
    flatten_layout_evidence, layout_shared, render_env_for_model, render_shared_tree,
    resolve_document_color_scheme,
};
use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, Menu, MenuItem, Window, WindowBounds, WindowOptions, actions, div, px,
    size,
};
use serde_json::Value;
use std::{
    cell::{Cell, RefCell},
    env, fs,
    path::PathBuf,
    process,
    rc::Rc,
};

actions!(dui_render_gpui_app, [Quit]);

fn quit(_: &Quit, cx: &mut App) {
    cx.quit();
}

struct Args {
    input: PathBuf,
    width: f32,
    height: f32,
    font_scale: f32,
    color_scheme: Option<String>,
    report_out: Option<PathBuf>,
    bounds_out: Option<PathBuf>,
    asset_dir: Option<PathBuf>,
    component: Option<String>,
}

struct SharedState {
    layout: SharedLayout,
    context: dui_render_gpui::SharedPaintContext,
    background: u32,
}

/// The model's window: its shared layout painted, or the reason it could not be laid out.
struct ModelView {
    scene: Rc<Scene>,
    env: RenderEnv,
    shared: Result<SharedState, String>,
}

fn open_map(input: Option<PathBuf>) {
    dui_render_gpui::run_application(move |cx| {
        cx.on_action(quit);
        cx.set_menus(vec![
            Menu::new("dui").items([MenuItem::action("Quit", Quit)]),
        ]);
        cx.activate(true);
        let opening = cx.open_window(WindowOptions::default(), move |window, cx| {
            cx.new(|cx| match input {
                Some(file) => dui_render_gpui::viewer::Viewer::new(
                    dui_render_gpui::viewer::Archive::open_scoped(&file),
                    |_| {},
                    window,
                    cx,
                ),
                None => dui_render_gpui::viewer::Viewer::new_workspace(
                    dui_render_gpui::viewer::builtin_showcase(),
                    0,
                    |_| {},
                    window,
                    cx,
                ),
            })
        });
        cx.spawn(async move |_| {
            if let Err(error) = opening.await {
                eprintln!("dui-render-gpui: failed to open map: {error}");
                process::exit(3);
            }
        })
        .detach();
    });
}

fn write_report(path: &std::path::Path, report: &RenderReport) {
    match serde_json::to_string_pretty(&report) {
        Ok(json) => {
            if let Err(error) = fs::write(path, format!("{json}\n")) {
                eprintln!(
                    "dui-render-gpui: failed to write {}: {error}",
                    path.display()
                );
                process::exit(2);
            }
        }
        Err(error) => {
            eprintln!("dui-render-gpui: failed to encode render report: {error}");
            process::exit(2);
        }
    }
}

/// Ends the program with `message` on the error output.
fn fail(code: i32, message: std::fmt::Arguments<'_>) -> ! {
    eprintln!("dui-render-gpui: {message}");
    process::exit(code);
}

/// The model file of the command line.
fn read_model(path: &std::path::Path) -> Value {
    let input = fs::read_to_string(path).unwrap_or_else(|error| {
        fail(
            2,
            format_args!("failed to read {}: {error}", path.display()),
        )
    });
    serde_json::from_str(&input).unwrap_or_else(|error| {
        fail(
            2,
            format_args!("invalid JSON in {}: {error}", path.display()),
        )
    })
}

/// The render report, written again each time it grows. The glyph rasterizer can only report
/// atlas and size failures once the window has actually painted the shaped lines.
struct Evidence {
    report: RefCell<RenderReport>,
    path: Option<PathBuf>,
}

impl Evidence {
    /// Changes the report and writes it.
    fn update(&self, change: impl FnOnce(&mut RenderReport)) {
        let mut report = self.report.borrow_mut();
        change(&mut report);
        if let Some(path) = &self.path {
            write_report(path, &report);
        }
    }

    /// Adds that `property` cannot be drawn.
    fn refuse(&self, property: &str, reason: String) {
        self.update(|report| {
            report.unrenderable.push(dui_render_gpui::RenderIssue {
                property: property.into(),
                text: property.into(),
                reason,
                unrenderable: true,
            });
        });
    }
}

/// How the window was laid out, for the line that announces it.
#[derive(Clone, Copy)]
struct Outcome {
    mode: &'static str,
    missing: usize,
    total: usize,
    probe_missing: usize,
}

const NOT_LAID_OUT: Outcome = Outcome {
    mode: "none",
    missing: 0,
    total: 0,
    probe_missing: 0,
};

/// One model to draw in a window.
struct Scene {
    model: Value,
    env: RenderEnv,
    component: Option<String>,
    bounds_out: Option<PathBuf>,
    evidence: Rc<Evidence>,
    outcome: Cell<Outcome>,
}

impl Scene {
    /// Lays the model out for `window` and records what the layout and the images report.
    fn lay_out(&self, env: &RenderEnv, window: &Window) -> Result<SharedState, String> {
        let layout = layout_shared(
            &self.model,
            env,
            self.component.as_deref(),
            window.text_system().clone(),
        )?;
        let mut outcome = Outcome {
            mode: NOT_LAID_OUT.mode,
            missing: layout.coverage.missing.get(),
            total: layout.coverage.total.get(),
            probe_missing: layout.probe_missing,
        };
        let again = self.outcome.replace(outcome).mode != NOT_LAID_OUT.mode;
        let context = layout
            .paint_context(&self.model, env)
            .ok_or_else(|| "the laid-out component has no root to paint".to_owned())?;
        self.evidence.update(|report| {
            if again {
                return;
            }
            // Images whose bytes the painter cannot draw are known only once the
            // paint context has loaded them.
            context.report_unloaded_images(env, report);
            dui_render_gpui::report_layout(report, &layout.tree);
            layout.report_page_fonts(report);
        });
        if let Some(path) = &self.bounds_out {
            write_bounds(path, &flatten_layout_evidence(&layout.tree, Some(&context)));
        }
        let background = canvas_background(&self.model, env);
        outcome.mode = "shared";
        self.outcome.set(outcome);
        Ok(SharedState {
            layout,
            context,
            background,
        })
    }

    /// The view of the model in `window`.
    fn view(self: &Rc<Self>, window: &Window) -> ModelView {
        let env = RenderEnv {
            device_scale: window.scale_factor(),
            ..render_env_for_model(&self.model, &self.env)
        };
        let shared = self.lay_out(&env, window);
        if let Err(reason) = &shared {
            // Nothing is drawn in its place: the window states the reason, and the
            // report names it.
            let reason = format!("the model could not be laid out: {reason}");
            eprintln!("dui-render-gpui: {reason}");
            self.evidence.refuse("layout", reason);
        }
        ModelView {
            scene: self.clone(),
            env,
            shared,
        }
    }

    /// The line that tells the capture driver what the window shows.
    fn ready_line(&self) -> String {
        let report = self.evidence.report.borrow();
        let (unrenderable, unresolved) = (report.unrenderable.len(), report.unresolved.len());
        let Outcome {
            mode,
            missing,
            total,
            probe_missing,
        } = self.outcome.get();
        let RenderEnv { width, height, .. } = self.env;
        format!(
            "{{\"ready\":true,\"renderer\":\"gpui\",\"layoutMode\":\"{mode}\",\"width\":{width},\"height\":{height},\"unresolved\":{unresolved},\"unrenderable\":{unrenderable},\"glyphCoverage\":{{\"missing\":{missing},\"total\":{total},\"probeMissing\":{probe_missing}}}}}"
        )
    }
}

/// Sends the paint failures of shadows and effects to the report.
fn report_paint_failures(evidence: &Rc<Evidence>, cx: &mut App) {
    let shadows = evidence.clone();
    cx.set_global(dui_render_gpui::ShadowFailureHandler(Box::new(
        move |reason| shadows.refuse("textShadow", reason.into()),
    )));
    let effects = evidence.clone();
    cx.set_global(dui_render_gpui::EffectFailureHandler(Box::new(
        move |property, reason| effects.refuse(property, reason.into()),
    )));
}

/// Opens the window of `scene` and announces it once its first frame is on screen.
fn open_scene(scene: Scene, cx: &mut App) {
    let scene = Rc::new(scene);
    let bounds = Bounds {
        origin: gpui::point(px(24.0), px(96.0)),
        size: size(px(scene.env.width), px(scene.env.height)),
    };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: false,
        show: true,
        ..Default::default()
    };
    let shown = scene.clone();
    let opening = cx.open_window(options, move |window, cx| {
        let view = shown.view(window);
        cx.new(|_| view)
    });
    cx.spawn(async move |cx| {
        let handle = opening
            .await
            .unwrap_or_else(|error| fail(3, format_args!("failed to open GPUI window: {error}")));
        let line = scene.ready_line();
        // Opening a window draws its first frame but does not present it. The first
        // callback runs before that frame is presented and the second one after it.
        let announced = handle.update(cx, |_, window, _| {
            window.on_next_frame(|window, _| {
                window.on_next_frame(move |_, _| {
                    use std::io::Write as _;
                    println!("{line}");
                    let _ = std::io::stdout().flush();
                });
            });
        });
        if let Err(error) = announced {
            fail(3, format_args!("the GPUI window closed early: {error}"));
        }
    })
    .detach();
}

fn main() {
    if env::args().nth(1).as_deref() == Some("--map") {
        let input = env::args().nth(2).map(PathBuf::from);
        return open_map(input);
    }
    let args = parse_args().unwrap_or_else(|message| fail(2, format_args!("{message}")));
    let model = read_model(&args.input);
    let (color_scheme, color_scheme_unproven) =
        resolve_document_color_scheme(&model, args.color_scheme.as_deref());
    let env = RenderEnv {
        width: args.width,
        height: args.height,
        font_scale: args.font_scale,
        root_font_size: 16.0,
        // The window tells it once it is open.
        device_scale: 1.0,
        color_scheme,
        color_scheme_unproven,
        unresolved_labels: true,
        asset_dir: args.asset_dir,
        page_references: Default::default(),
        executed: false,
    };
    let evidence = Rc::new(Evidence {
        report: RefCell::new(analyze_model(&model, &env)),
        path: args.report_out,
    });
    evidence.update(|_| {});
    let text_rendering = dui_render_gpui::glyph_smoothing::model_mode(&model).ok();
    let scene = Scene {
        model,
        env,
        component: args.component,
        bounds_out: args.bounds_out,
        evidence,
        outcome: Cell::new(NOT_LAID_OUT),
    };
    dui_render_gpui::run_application(move |cx| {
        cx.on_action(quit);
        cx.set_menus(vec![
            Menu::new("dui render gpui").items([MenuItem::action("Quit", Quit)]),
        ]);
        cx.activate(true);
        // glyphSmoothing: one document value is GPUI's application-wide rendering mode.
        if let Some(mode) = text_rendering {
            cx.set_text_rendering_mode(mode);
        }
        report_paint_failures(&scene.evidence, cx);
        open_scene(scene, cx);
    });
}

fn parse_args() -> Result<Args, String> {
    let mut input = None;
    let mut width = 390.0;
    let mut height = 844.0;
    let mut font_scale = 1.0;
    let mut color_scheme = None;
    let mut report_out = None;
    let mut bounds_out = None;
    let mut asset_dir = None;
    let mut component = None;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--input" => input = args.next().map(PathBuf::from),
            "--width" => width = parse_number(args.next(), "--width")?,
            "--height" => height = parse_number(args.next(), "--height")?,
            "--font-scale" => font_scale = parse_number(args.next(), "--font-scale")?,
            "--color-scheme" => color_scheme = args.next(),
            "--report-out" => report_out = args.next().map(PathBuf::from),
            "--bounds-out" => bounds_out = args.next().map(PathBuf::from),
            "--asset-dir" => asset_dir = args.next().map(PathBuf::from),
            "--component" => component = args.next(),
            "--layout-mode" => {
                // Shared layout is the only layout; the pre-rollout path was removed.
                let mode = args
                    .next()
                    .ok_or_else(|| "missing value for --layout-mode".to_string())?;
                if mode != "shared" {
                    return Err(format!("invalid --layout-mode {mode}: only shared remains"));
                }
            }
            "--help" | "-h" => {
                return Err("usage: dui-render-gpui --map [ARCHIVE.json] | dui-render-gpui --input MODEL.json [--width 390] [--height 844] [--font-scale 1] [--color-scheme light] [--report-out report.json] [--bounds-out bounds.json] [--asset-dir DIR] [--component ID]".to_string());
            }
            unknown => return Err(format!("unknown argument {unknown}")),
        }
    }
    let input = input.ok_or_else(|| "missing required --input MODEL.json".to_string())?;
    Ok(Args {
        input,
        width,
        height,
        font_scale,
        color_scheme,
        report_out,
        bounds_out,
        asset_dir,
        component,
    })
}

fn parse_number(value: Option<String>, name: &str) -> Result<f32, String> {
    value
        .ok_or_else(|| format!("missing value for {name}"))?
        .parse::<f32>()
        .map_err(|error| format!("invalid number for {name}: {error}"))
}

impl Render for ModelView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        // The window is on another screen: text in whole device pixels has other widths.
        if self.env.device_scale != window.scale_factor() {
            *self = self.scene.clone().view(window);
        }
        let shared = match &self.shared {
            Ok(shared) => shared,
            Err(reason) => {
                return div()
                    .size_full()
                    .p(px(16.0))
                    .bg(gpui::white())
                    .text_color(gpui::black())
                    .child(format!("dui could not lay out this model: {reason}"))
                    .into_any_element();
            }
        };
        div()
            .size_full()
            .on_scroll(cx.listener(|this, e: &gpui::ScrollEvent, _, cx| {
                let delta = e.delta.pixel_delta(px(20.));
                let dx = if e.modifiers.shift && delta.x == px(0.) {
                    delta.y
                } else {
                    delta.x
                };
                if let Ok(shared) = &this.shared
                    && shared.context.scroll_horizontal(
                        &shared.layout.tree.root,
                        e.position,
                        f64::from(f32::from(dx)),
                    )
                {
                    cx.notify();
                }
            }))
            .child(render_shared_tree(
                &shared.layout.tree,
                &shared.context,
                &self.env,
                shared.layout.coverage.clone(),
                shared.background,
            ))
            .into_any_element()
    }
}

/// Writes the laid-out boxes as `--bounds-out` evidence.
fn write_bounds(path: &std::path::Path, boxes: &[dui_render_gpui::LayoutEvidenceBox]) {
    if let Ok(json) = serde_json::to_string_pretty(boxes) {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, format!("{json}\n"));
    }
}
