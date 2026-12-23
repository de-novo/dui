//! `--draw-cards LIST`: draws model files the way the desktop draws a saved run's screen,
//! in the desktop's own app setup and without a window on the screen, so the pictures can
//! be compared with the renderer's `draw-models` by hash. Each line of `LIST` is
//! `MODEL<TAB>OUT.png<TAB>WIDTH<TAB>HEIGHT`, as for `draw-models`; the render report of
//! each card goes to `OUT.png.json`.

use crate::model_card::{self, CardModel, ModelLoad, PaintedCard, RunModel};
use gpui_kit::{
    AppContext, Context, HeadlessAppContext, IntoElement, ParentElement, Render, Styled, Window,
    WindowHandle, assets::Assets, div, px, size,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path, rc::Rc, sync::Arc};

#[derive(Default)]
struct Sheet(Option<Rc<PaintedCard>>);

impl Render for Sheet {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        dui_render_gpui::begin_frame(window);
        div().size_full().children(
            self.0
                .as_ref()
                .map(|painted| painted.card.clone().element()),
        )
    }
}

/// A run whose only archived model is `text` with one screen for its first component,
/// with the model's folder as the run folder, as `dui map` archives a screen.
fn run_of(text: &str, folder: &Path) -> Result<RunModel, String> {
    let mut model: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let component = &model["components"][0];
    let screen = json!({
        "id": "screen-proof",
        "name": "Proof",
        "route": "/",
        "component": component["id"],
        "origin": "syntax",
        "location": component["location"],
    });
    model["screens"] = json!([screen]);
    Ok(RunModel {
        expanded: ModelLoad::Missing,
        source: model_card::read_model(&model.to_string()),
        dir: Some(folder.to_owned()),
    })
}

fn draw(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Sheet>,
    model: &Path,
    out: &str,
    viewport: (u32, u32),
) -> Result<Value, String> {
    let text = fs::read_to_string(model).map_err(|error| error.to_string())?;
    let run = run_of(&text, model.parent().unwrap_or(Path::new(".")))?;
    let report = cx
        .update_window(window.into(), |view, window, cx| {
            let card = model_card::card_for_screen(
                &run,
                "screen-proof",
                "/",
                viewport,
                window.text_system().clone(),
            );
            let painted = match card {
                CardModel::Painted(painted) => painted,
                CardModel::Unrenderable(reason) => return Err(reason),
            };
            let report = serde_json::to_value(&painted.card.report).map_err(|e| e.to_string());
            let view = view
                .downcast::<Sheet>()
                .map_err(|_| "the window has another view".to_owned())?;
            view.update(cx, |sheet, cx| {
                sheet.0 = Some(painted);
                cx.notify();
            });
            window.refresh();
            window.draw(cx).clear(cx);
            report
        })
        .map_err(|error| error.to_string())??;
    let picture = cx
        .capture_screenshot(window.into())
        .map_err(|error| error.to_string())?;
    picture.save(out).map_err(|error| error.to_string())?;
    Ok(report)
}

/// Draw every card of `list`. A card that cannot be drawn writes its reason as the report.
pub fn draw_cards(list: &Path) -> Result<(), String> {
    let list = fs::read_to_string(list).map_err(|error| error.to_string())?;
    let fonts = gpui_kit::platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        fonts.clone(),
        Arc::new(Assets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(|app| {
        dui_render_gpui::register_text_system(app, fonts);
        gpui_kit::init(app);
    });
    let mut windows: BTreeMap<(u32, u32), WindowHandle<Sheet>> = BTreeMap::new();
    for line in list.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [model, out, width, height] = fields[..] else {
            return Err(format!("bad line {line}"));
        };
        let (Ok(width), Ok(height)) = (width.parse::<u32>(), height.parse::<u32>()) else {
            return Err(format!("bad viewport in {line}"));
        };
        let window = match windows.get(&(width, height)) {
            Some(window) => *window,
            None => {
                let extent = size(px(width as f32), px(height as f32));
                let window = cx
                    .open_window(extent, |_, cx| cx.new(|_| Sheet::default()))
                    .map_err(|error| error.to_string())?;
                cx.simulate_window_scale_factor_change(window.into(), 1.0);
                windows.insert((width, height), window);
                window
            }
        };
        let value = draw(&mut cx, window, Path::new(model), out, (width, height))
            .unwrap_or_else(|error| json!({ "error": error }));
        fs::write(format!("{out}.json"), format!("{value}\n")).map_err(|e| e.to_string())?;
    }
    Ok(())
}
