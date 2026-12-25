//! Draws many models with the real GPU renderer, without a window on the screen, and
//! writes a picture and a render report of each. `draw-models LIST`, where each line of
//! `LIST` is `MODEL<TAB>OUT.png<TAB>WIDTH<TAB>HEIGHT`, and may end with `<TAB>SCALE`, the
//! whole number of picture pixels of one logical pixel (1), and `<TAB>SCREEN`, the device
//! pixels that one has on the screen the layout is for (`SCALE`): a toolkit can draw a picture
//! at 1x of what it laid out for a screen at 2x. The report goes to `OUT.png.json`: what is not
//! drawn, every line of text with the place where it is painted (`texts`), and what the looks
//! of the controls leave open, such as a mark that stands in for artwork of the toolkit (`open`).
//! With `DUI_DRAW_BOXES` set the report also has the place of every element (`boxes`).
//! With `DUI_DRAW_FRAMES=N` each model is painted `N` times more and the times are printed.

use dui_core::source_model::SourceModel;
use dui_render_gpui::{
    Card, RenderEnv, begin_frame, card_env, flatten_layout_evidence, know_font_files,
    painted_texts, register_text_system, weight_faces,
};
use gpui::prelude::*;
use gpui::{ContentMask, HeadlessAppContext, Window, WindowHandle, canvas, div, px, size};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::BTreeMap, env, fs, path::Path, process, rc::Rc, sync::Arc};

/// What the painter refused, as a property and a reason.
type Refused = Rc<RefCell<Vec<(&'static str, &'static str)>>>;

#[derive(Default)]
struct Sheet {
    card: Option<Rc<Card>>,
    refused: Refused,
}

impl Render for Sheet {
    fn render(&mut self, window: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        begin_frame(window);
        let refused = self.refused.clone();
        let paint = self.card.clone().map(|card| {
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let mask = Some(ContentMask { bounds });
                    *refused.borrow_mut() = window.with_content_mask(mask, |window| {
                        card.paint(bounds.origin, 1.0, window, cx)
                    });
                },
            )
            .size_full()
        });
        div().size_full().children(paint)
    }
}

/// The model, when `dui-core` accepts it. A model the core rejects is never drawn, so a
/// picture cannot stand for a model no viewer would show.
fn valid_model(text: &str) -> Result<Value, String> {
    if let Err(errors) = SourceModel::from_json(text) {
        let first = errors.first().map_or_else(
            || "validation failed".to_owned(),
            |error| format!("{}: {}", error.pointer, error.message),
        );
        return Err(format!("invalid model: {first}"));
    }
    serde_json::from_str(text).map_err(|error| error.to_string())
}

/// What the looks of the controls in a model leave open (`control.open`), each with its element.
fn open_points(node: &Value) -> Vec<Value> {
    let mut found = Vec::new();
    if let Some(open) = node["control"]["open"].as_array() {
        found.extend(
            open.iter()
                .map(|what| json!({ "node": node["id"], "what": what })),
        );
    }
    let inner: Vec<_> = match node {
        Value::Object(fields) => fields.values().collect(),
        Value::Array(list) => list.iter().collect(),
        _ => Vec::new(),
    };
    found.extend(inner.into_iter().flat_map(open_points));
    found
}

fn draw(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Sheet>,
    model: &str,
    out: &str,
    (width, height, screen): (f32, f32, f32),
) -> Result<Value, String> {
    let asset_dir = Path::new(model).parent().map(Path::to_owned);
    let text = fs::read_to_string(model).map_err(|error| error.to_string())?;
    let model = valid_model(&text)?;
    let env = RenderEnv {
        device_scale: screen,
        ..card_env(&model, width, height, asset_dir)
    };
    let refused = Refused::default();
    let (report, texts, boxes) = cx
        .update_window(window.into(), |view, window, cx| {
            let card = Card::lay_out(&model, &env, None, window.text_system().clone())?;
            let boxes = std::env::var_os("DUI_DRAW_BOXES")
                .map(|_| flatten_layout_evidence(&card.layout.tree, Some(&card.context)));
            let report = (card.report.clone(), painted_texts(&card.layout.tree), boxes);
            let view = view
                .downcast::<Sheet>()
                .map_err(|_| "the window has another view".to_owned())?;
            view.update(cx, |sheet, cx| {
                sheet.card = Some(Rc::new(card));
                sheet.refused = refused.clone();
                cx.notify();
            });
            window.refresh();
            window.draw(cx).clear(cx);
            Ok::<_, String>(report)
        })
        .map_err(|error| error.to_string())??;
    if let Some(frames) = env::var("DUI_DRAW_FRAMES")
        .ok()
        .and_then(|n| n.parse().ok())
    {
        time_frames(cx, window, frames)?;
    }
    let picture = cx
        .capture_screenshot(window.into())
        .map_err(|error| error.to_string())?;
    picture.save(out).map_err(|error| error.to_string())?;
    let mut report = serde_json::to_value(&report).map_err(|error| error.to_string())?;
    report["texts"] = json!(texts);
    if let Some(boxes) = boxes {
        report["boxes"] = json!(boxes);
    }
    let source = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    report["open"] = json!(open_points(&source));
    let refused = refused.take();
    if let Some(list) = report["unrenderable"].as_array_mut() {
        list.extend(refused.into_iter().map(|(property, reason)| {
            json!({ "property": property, "text": "", "reason": reason, "unrenderable": true })
        }));
    }
    Ok(report)
}

/// Prints how long the CPU works on a frame of a card that was already painted once: the
/// fastest frame, which other work on the machine slows down least, and the middle one.
fn time_frames(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Sheet>,
    frames: usize,
) -> Result<(), String> {
    let mut times = Vec::with_capacity(frames);
    for _ in 0..frames {
        let time = cx
            .update_window(window.into(), |_, window, cx| {
                window.refresh();
                let start = std::time::Instant::now();
                window.draw(cx).clear(cx);
                start.elapsed().as_secs_f64() * 1e3
            })
            .map_err(|error| error.to_string())?;
        times.push(time);
    }
    times.sort_by(f64::total_cmp);
    if let (Some(fastest), Some(middle)) = (times.first(), times.get(times.len() / 2)) {
        eprintln!("draw-models: a frame takes {fastest:.2} ms, {middle:.2} ms in the middle");
    }
    Ok(())
}

/// Gives the text system the font files of `dir`, such as the faces a toolkit's own test
/// draws with, so that the pictures compare the same faces. A variable font comes in as one
/// face for each weight.
fn add_fonts(fonts: &dyn gpui::PlatformTextSystem, dir: &Path) {
    let mut known = Vec::new();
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
        let (true, Ok(bytes)) = (face, fs::read(&file)) else {
            continue;
        };
        let taken = weight_faces(&bytes).and_then(|faces| {
            let faces = faces.unwrap_or_else(|| vec![bytes]);
            known.extend(faces.iter().cloned());
            let faces = faces.into_iter().map(std::borrow::Cow::Owned).collect();
            fonts.add_fonts(faces).map_err(|error| error.to_string())
        });
        if let Err(error) = taken {
            eprintln!("draw-models: {} was not taken: {error}", file.display());
        }
    }
    if let Err(error) = know_font_files(known) {
        eprintln!("draw-models: {error}");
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
    let mut windows: BTreeMap<(u32, u32, u32), WindowHandle<Sheet>> = BTreeMap::new();
    for line in list.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [model, out, width, height, ref scales @ ..] = fields[..] else {
            eprintln!("draw-models: bad line {line}");
            continue;
        };
        let scale = scales.first().copied().unwrap_or("1");
        let screen = scales.get(1).copied().unwrap_or(scale);
        let result = match (
            width.parse::<u32>(),
            height.parse::<u32>(),
            scale.parse::<u32>(),
            screen.parse::<f32>(),
        ) {
            (Ok(width), Ok(height), Ok(scale), Ok(screen)) => {
                let extent = (width as f32, height as f32, screen);
                let window = match windows.get(&(width, height, scale)) {
                    Some(window) => Ok(*window),
                    None => cx
                        .open_window(size(px(extent.0), px(extent.1)), |_, cx| {
                            cx.new(|_| Sheet::default())
                        })
                        .map_err(|error| error.to_string())
                        .inspect(|window| {
                            cx.simulate_window_scale_factor_change((*window).into(), scale as f32);
                            windows.insert((width, height, scale), *window);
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
