//! Experimental GPUI-backed expanded source-model viewer.
//!
//! This binary intentionally opens one real GPUI window so the host capture driver can
//! screenshot that window. It is an opt-in evidence path, never part of the default map path.

use dui_render_gpui::{
    BoundsRecorder, RenderEnv, analyze_model, render_model_with_bounds,
    resolve_document_color_scheme,
};
use gpui::prelude::*;
use gpui::{
    Application, Bounds, Context, Menu, MenuItem, Window, WindowBounds, WindowOptions, actions,
    div, px, size,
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
}

struct ModelView {
    model: Value,
    env: RenderEnv,
    recorder: Option<BoundsRecorder>,
}

fn main() {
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
    let report = analyze_model(&model, &env);
    if let Some(path) = &args.report_out {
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
    let width = args.width;
    let height = args.height;
    let recorder = args
        .bounds_out
        .as_ref()
        .map(|path| BoundsRecorder::writing_to(path.clone()));
    Application::new().run(move |cx| {
        cx.on_action(quit);
        cx.set_menus(vec![Menu {
            name: "dui render gpui".into(),
            items: vec![MenuItem::action("Quit", Quit)],
        }]);
        cx.activate(true);
        let bounds = Bounds {
            origin: gpui::point(px(24.0), px(96.0)),
            size: size(px(width), px(height)),
        };
        let model = model.clone();
        let env = env.clone();
        let recorder = recorder.clone();
        let open_result = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                focus: false,
                show: true,
                ..Default::default()
            },
            move |_, cx| {
                cx.new(|_| ModelView {
                    model,
                    env,
                    recorder,
                })
            },
        );
        if let Err(error) = open_result {
            eprintln!("dui-render-gpui: failed to open GPUI window: {error}");
            process::exit(3);
        }
        println!("{{\"ready\":true,\"renderer\":\"gpui\",\"width\":{width},\"height\":{height},\"unresolved\":{},\"unrenderable\":{}}}", report.unresolved.len(), report.unrenderable.len());
        use std::io::Write as _;
        let _ = std::io::stdout().flush();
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
            "--help" | "-h" => {
                return Err("usage: dui-render-gpui --input MODEL.json [--width 390] [--height 844] [--font-scale 1] [--color-scheme light] [--report-out report.json] [--bounds-out bounds.json] [--asset-dir DIR]".to_string());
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
    })
}

fn parse_number(value: Option<String>, name: &str) -> Result<f32, String> {
    value
        .ok_or_else(|| format!("missing value for {name}"))?
        .parse::<f32>()
        .map_err(|error| format!("invalid number for {name}: {error}"))
}

impl Render for ModelView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl gpui::IntoElement {
        div().size_full().child(render_model_with_bounds(
            &self.model,
            &self.env,
            self.recorder.as_ref(),
        ))
    }
}
