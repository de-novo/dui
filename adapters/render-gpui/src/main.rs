//! Experimental GPUI-backed expanded source-model viewer.
//!
//! This binary intentionally opens one real GPUI window so the host capture driver can
//! screenshot that window. It is an opt-in evidence path, never part of the default map path.

use dui_render_gpui::{
    BoundsRecorder, RenderEnv, SharedLayout, analyze_for_layout, canvas_background,
    flatten_layout_evidence, layout_shared, render_env_for_model, render_model_with_bounds,
    render_shared_tree, resolve_document_color_scheme,
};
use gpui::prelude::*;
use gpui::{
    Bounds, Context, Menu, MenuItem, Window, WindowBounds, WindowOptions, actions, div, px, size,
};
use serde_json::Value;
use std::{env, fs, path::PathBuf, process};

actions!(dui_render_gpui_app, [Quit]);

fn quit(_: &Quit, cx: &mut gpui::App) {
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
    layout_mode: String,
}

struct SharedState {
    layout: SharedLayout,
    context: dui_render_gpui::SharedPaintContext,
    background: u32,
}

struct ModelView {
    model: Value,
    env: RenderEnv,
    recorder: Option<BoundsRecorder>,
    shared: Option<SharedState>,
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

fn write_report(path: &std::path::Path, report: &dui_render_gpui::RenderReport) {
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

fn main() {
    if env::args().nth(1).as_deref() == Some("--map") {
        let input = env::args().nth(2).map(PathBuf::from);
        return open_map(input);
    }
    let args = parse_args().unwrap_or_else(|message| {
        eprintln!("dui-render-gpui: {message}");
        process::exit(2);
    });
    let input = fs::read_to_string(&args.input).unwrap_or_else(|error| {
        eprintln!(
            "dui-render-gpui: failed to read {}: {error}",
            args.input.display()
        );
        process::exit(2);
    });
    let model: Value = serde_json::from_str(&input).unwrap_or_else(|error| {
        eprintln!(
            "dui-render-gpui: invalid JSON in {}: {error}",
            args.input.display()
        );
        process::exit(2);
    });
    let (color_scheme, color_scheme_unproven) =
        resolve_document_color_scheme(&model, args.color_scheme.as_deref());
    let env = RenderEnv {
        width: args.width,
        height: args.height,
        font_scale: args.font_scale,
        root_font_size: 16.0,
        color_scheme,
        color_scheme_unproven,
        unresolved_labels: true,
        asset_dir: args.asset_dir.clone(),
    };
    let report = analyze_for_layout(&model, &env, args.layout_mode == "shared");
    let text_rendering = dui_render_gpui::glyph_smoothing::model_mode(&model).ok();
    let report_out = args.report_out;
    if let Some(path) = report_out.as_ref() {
        write_report(path, &report);
    }
    let width = args.width;
    let height = args.height;
    let legacy_requested = args.layout_mode == "legacy";
    let recorder = args
        .bounds_out
        .as_ref()
        .map(|path| BoundsRecorder::writing_to(path.clone()));
    let bounds_out = args.bounds_out.clone();
    let component = args.component.clone();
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
        use std::cell::RefCell;
        use std::rc::Rc;
        // The glyph rasterizer can only report atlas and size failures once
        // the window has actually painted the shaped lines.
        let report = Rc::new(RefCell::new(report));
        let paint_report = report.clone();
        let image_report = report.clone();
        let image_report_out = report_out.clone();
        let effect_out = report_out.clone();
        let layout_report = report.clone();
        let layout_report_out = report_out.clone();
        cx.set_global(dui_render_gpui::ShadowFailureHandler(Box::new(
            move |reason| {
                let mut report = paint_report.borrow_mut();
                report.unrenderable.push(dui_render_gpui::RenderIssue {
                    property: "textShadow".into(),
                    text: "textShadow".into(),
                    reason: reason.into(),
                    unrenderable: true,
                });
                if let Some(path) = report_out.as_ref() {
                    write_report(path, &report);
                }
            },
        )));
        let effect_report = report.clone();
        cx.set_global(dui_render_gpui::EffectFailureHandler(Box::new(
            move |property, reason| {
                let mut report = effect_report.borrow_mut();
                report.unrenderable.push(dui_render_gpui::RenderIssue {
                    property: property.into(),
                    text: property.into(),
                    reason: reason.into(),
                    unrenderable: true,
                });
                if let Some(path) = effect_out.as_ref() {
                    write_report(path, &report);
                }
            },
        )));
        struct Outcome {
            mode: &'static str,
            missing: usize,
            total: usize,
            probe_missing: usize,
        }
        let outcome: Rc<RefCell<Outcome>> = Rc::new(RefCell::new(Outcome {
            mode: "legacy",
            missing: 0,
            total: 0,
            probe_missing: 0,
        }));
        let bounds = Bounds {
            origin: gpui::point(px(24.0), px(96.0)),
            size: size(px(width), px(height)),
        };
        let outcome_write = outcome.clone();
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                focus: false,
                show: true,
                ..Default::default()
            },
            move |window, cx| {
                let effective_env = render_env_for_model(&model, &env);
                let mut shared = None;
                if !legacy_requested {
                    match layout_shared(
                        &model,
                        &effective_env,
                        component.as_deref(),
                        window.text_system().clone(),
                    ) {
                        Ok(layout) => {
                            outcome_write.borrow_mut().missing = layout.coverage.missing.get();
                            outcome_write.borrow_mut().total = layout.coverage.total.get();
                            outcome_write.borrow_mut().probe_missing = layout.probe_missing;
                            if let Some(context) = layout.paint_context(&model, &effective_env) {
                                // Images whose bytes the painter cannot draw are known only
                                // once the paint context has loaded them.
                                let mut report = image_report.borrow_mut();
                                context.report_unloaded_images(&effective_env, &mut report);
                                if let Some(path) = image_report_out.as_ref() {
                                    write_report(path, &report);
                                }
                                drop(report);
                                if let Some(path) = bounds_out.as_ref() {
                                    let boxes =
                                        flatten_layout_evidence(&layout.tree, Some(&context));
                                    if let Ok(json) = serde_json::to_string_pretty(&boxes) {
                                        if let Some(parent) = path.parent()
                                            && !parent.as_os_str().is_empty()
                                        {
                                            let _ = fs::create_dir_all(parent);
                                        }
                                        let _ = fs::write(path, format!("{json}\n"));
                                    }
                                }
                                let background = canvas_background(&model, &effective_env);
                                let mut report = layout_report.borrow_mut();
                                dui_render_gpui::report_layout(&mut report, &layout.tree);
                                if let Some(path) = layout_report_out.as_ref() {
                                    write_report(path, &report);
                                }
                                drop(report);
                                shared = Some(SharedState {
                                    layout,
                                    context,
                                    background,
                                });
                                outcome_write.borrow_mut().mode = "shared";
                            }
                        }
                        Err(error) => {
                            eprintln!(
                                "dui-render-gpui: shared layout failed, using legacy layout: {error}"
                            );
                        }
                    }
                }
                // The shared path writes bounds directly from the box tree; the recorder is
                // only needed for the legacy element-recording path.
                let active_recorder = if shared.is_some() { None } else { recorder.clone() };
                cx.new(|_| ModelView {
                    model,
                    env: effective_env,
                    recorder: active_recorder,
                    shared,
                })
            },
        );
        cx.spawn(async move |cx| match opening.await {
            Ok(handle) => {
                let unrenderable_count = report.borrow().unrenderable.len();
                let unresolved_count = report.borrow().unresolved.len();
                let outcome = outcome.borrow();
                let layout_mode = outcome.mode;
                let coverage_missing = outcome.missing;
                let coverage_total = outcome.total;
                let probe_missing = outcome.probe_missing;
                drop(outcome);
                let line = format!("{{\"ready\":true,\"renderer\":\"gpui\",\"layoutMode\":\"{layout_mode}\",\"width\":{width},\"height\":{height},\"unresolved\":{unresolved_count},\"unrenderable\":{unrenderable_count},\"glyphCoverage\":{{\"missing\":{coverage_missing},\"total\":{coverage_total},\"probeMissing\":{probe_missing}}}}}");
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
                    eprintln!("dui-render-gpui: the GPUI window closed early: {error}");
                    process::exit(3);
                }
            }
            Err(error) => {
                eprintln!("dui-render-gpui: failed to open GPUI window: {error}");
                process::exit(3);
            }
        })
        .detach();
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
    let mut layout_mode = "shared".to_owned();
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
                layout_mode = args
                    .next()
                    .ok_or_else(|| "missing value for --layout-mode".to_string())?;
                if layout_mode != "shared" && layout_mode != "legacy" {
                    return Err(format!("invalid --layout-mode {layout_mode}"));
                }
            }
            "--help" | "-h" => {
                return Err("usage: dui-render-gpui --map [ARCHIVE.json] | dui-render-gpui --input MODEL.json [--width 390] [--height 844] [--font-scale 1] [--color-scheme light] [--report-out report.json] [--bounds-out bounds.json] [--asset-dir DIR] [--component ID] [--layout-mode shared|legacy]".to_string());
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
        layout_mode,
    })
}

fn parse_number(value: Option<String>, name: &str) -> Result<f32, String> {
    value
        .ok_or_else(|| format!("missing value for {name}"))?
        .parse::<f32>()
        .map_err(|error| format!("invalid number for {name}: {error}"))
}

impl Render for ModelView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        if let Some(shared) = &self.shared {
            return div()
                .size_full()
                .on_scroll(cx.listener(|this, e: &gpui::ScrollEvent, _, cx| {
                    let delta = e.delta.pixel_delta(px(20.));
                    let dx = if e.modifiers.shift && delta.x == px(0.) {
                        delta.y
                    } else {
                        delta.x
                    };
                    if let Some(shared) = &this.shared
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
                ));
        }
        div().size_full().child(render_model_with_bounds(
            &self.model,
            &self.env,
            self.recorder.as_ref(),
        ))
    }
}
