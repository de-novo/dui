//! Draws many models with the real GPU renderer, without a window on the screen, and
//! writes a picture and a render report of each. `draw-models LIST`, where each line of
//! `LIST` is `MODEL<TAB>OUT.png<TAB>WIDTH<TAB>HEIGHT`. The report goes to `OUT.png.json`.
//! One pixel of the picture is one logical pixel.

use dui_render_gpui::{
    RenderEnv, SharedLayout, SharedPaintContext, analyze_model, canvas_background, layout_shared,
    register_text_system, render_env_for_model, render_shared_tree, report_layout,
    resolve_document_color_scheme,
};
use gpui::prelude::*;
use gpui::{HeadlessAppContext, Window, WindowHandle, div, px, size};
use serde_json::{Value, json};
use std::{collections::BTreeMap, env, fs, path::Path, process, rc::Rc, sync::Arc};

struct Drawing {
    layout: SharedLayout,
    context: SharedPaintContext,
    env: RenderEnv,
    background: u32,
}

#[derive(Default)]
struct Sheet(Option<Drawing>);

impl Render for Sheet {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div().size_full().children(self.0.as_ref().map(|drawing| {
            render_shared_tree(
                &drawing.layout.tree,
                &drawing.context,
                &drawing.env,
                drawing.layout.coverage.clone(),
                drawing.background,
            )
        }))
    }
}

fn drawing(
    model: &Value,
    env: RenderEnv,
    text: Rc<gpui::WindowTextSystem>,
) -> Result<Drawing, String> {
    let layout = layout_shared(model, &env, None, text).map_err(|error| error.to_string())?;
    let context = layout
        .paint_context(model, &env)
        .ok_or("the model has no component to paint")?;
    Ok(Drawing {
        background: canvas_background(model, &env),
        layout,
        context,
        env,
    })
}

fn draw(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Sheet>,
    model: &str,
    out: &str,
    (width, height): (f32, f32),
) -> Result<Value, String> {
    let asset_dir = Path::new(model).parent().map(Path::to_owned);
    let model: Value = fs::read_to_string(model)
        .map_err(|error| error.to_string())
        .and_then(|text| serde_json::from_str(&text).map_err(|error| error.to_string()))?;
    let (color_scheme, color_scheme_unproven) = resolve_document_color_scheme(&model, None);
    let env = render_env_for_model(
        &model,
        &RenderEnv {
            width,
            height,
            font_scale: 1.0,
            root_font_size: 16.0,
            color_scheme,
            color_scheme_unproven,
            unresolved_labels: false,
            asset_dir,
        },
    );
    let mut report = analyze_model(&model, &env);
    cx.update_window(window.into(), |view, window, cx| {
        let drawing = drawing(&model, env, window.text_system().clone())?;
        drawing
            .context
            .report_unloaded_images(&drawing.env, &mut report);
        report_layout(&mut report, &drawing.layout.tree);
        drawing.layout.report_page_fonts(&mut report);
        let view = view
            .downcast::<Sheet>()
            .map_err(|_| "the window has another view".to_owned())?;
        view.update(cx, |sheet, cx| {
            sheet.0 = Some(drawing);
            cx.notify();
        });
        window.refresh();
        window.draw(cx).clear(cx);
        Ok::<_, String>(())
    })
    .map_err(|error| error.to_string())??;
    let picture = cx
        .capture_screenshot(window.into())
        .map_err(|error| error.to_string())?;
    picture.save(out).map_err(|error| error.to_string())?;
    serde_json::to_value(&report).map_err(|error| error.to_string())
}

/// Gives the text system the font files of `dir`, such as the faces a toolkit's own test
/// draws with, so that the pictures compare the same faces.
fn add_fonts(fonts: &dyn gpui::PlatformTextSystem, dir: &Path) {
    let mut files: Vec<_> = fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    for file in files {
        let face = matches!(
            file.extension().and_then(|extension| extension.to_str()),
            Some("ttf" | "otf")
        );
        if let (true, Ok(bytes)) = (face, fs::read(&file))
            && let Err(error) = fonts.add_fonts(vec![std::borrow::Cow::Owned(bytes)])
        {
            eprintln!("draw-models: {} was not taken: {error}", file.display());
        }
    }
}

fn main() {
    let list = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("usage: draw-models LIST");
        process::exit(2);
    });
    let list = fs::read_to_string(&list).unwrap_or_else(|error| {
        eprintln!("draw-models: failed to read {list}: {error}");
        process::exit(2);
    });
    let fonts = gpui_platform::current_platform(true).text_system();
    if let Ok(dir) = env::var("DUI_DRAW_FONTS") {
        add_fonts(fonts.as_ref(), Path::new(&dir));
    }
    let mut cx = HeadlessAppContext::with_platform(
        fonts.clone(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(|cx| register_text_system(cx, fonts));
    let mut windows: BTreeMap<(u32, u32), WindowHandle<Sheet>> = BTreeMap::new();
    for line in list.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [model, out, width, height] = fields[..] else {
            eprintln!("draw-models: bad line {line}");
            continue;
        };
        let result = match (width.parse::<u32>(), height.parse::<u32>()) {
            (Ok(width), Ok(height)) => {
                let extent = (width as f32, height as f32);
                let window = match windows.get(&(width, height)) {
                    Some(window) => Ok(*window),
                    None => cx
                        .open_window(size(px(extent.0), px(extent.1)), |_, cx| {
                            cx.new(|_| Sheet::default())
                        })
                        .map_err(|error| error.to_string())
                        .inspect(|window| {
                            cx.simulate_window_scale_factor_change((*window).into(), 1.0);
                            windows.insert((width, height), *window);
                        }),
                };
                window.and_then(|window| draw(&mut cx, window, model, out, extent))
            }
            _ => Err("bad viewport".to_owned()),
        };
        let value = result.unwrap_or_else(|error| json!({ "error": error }));
        if let Err(error) = fs::write(format!("{out}.json"), format!("{value}\n")) {
            eprintln!("draw-models: failed to write the report of {out}: {error}");
        }
    }
}
