//! Draws many models with the real GPU renderer, without a window on the screen, and
//! writes a picture and a render report of each. `draw-models LIST`, where each line of
//! `LIST` is `MODEL<TAB>OUT.png<TAB>WIDTH<TAB>HEIGHT`, and may end with `<TAB>SCALE`, the
//! whole number of picture pixels of one logical pixel (1), and `<TAB>SCREEN`, the device
//! pixels that one has on the screen the layout is for (`SCALE`): a toolkit can draw a picture
//! at 1x of what it laid out for a screen at 2x. The report goes to `OUT.png.json`: what is not
//! drawn, every line of text with the place where it is painted (`texts`), and what the looks
//! of the controls leave open, such as a mark that stands in for artwork of the toolkit (`open`).
//! With `DUI_DRAW_MAP` each model is painted as a card on a map that moved and came to rest,
//! in as many frames as it takes: the pictures must be the same.
//! With `DUI_DRAW_BOXES` set the report also has the place of every element (`boxes`), the
//! elements that `visibility` hides (`hidden`), the placeholders (`placeholders`) and how many
//! elements have an unresolved style (`unresolvedElements`).
//! `DUI_DRAW_FONT_UNITS` adds measured native font units for alternate-length proof runs.
//! `DUI_DRAW_SNAPPED` adds device-snapped box evidence on an unzoomed card at the origin.
//! `DUI_DRAW_RGBA` also saves the original RGBA bytes in `OUT.png.rgba` for comparison.
//! With `DUI_OFFLINE` images of other sites come only from dui's cache.
//! With `DUI_DRAW_STEPS` set a card is laid out with a rest after every step.
//! With `DUI_DRAW_FRAMES=N` each model is painted `N` times more and the times are printed.

#[cfg(test)]
mod tests;

use dui_core::source_model::{SourceModel, unshared_text};
use dui_remote_cache::{RequestMode, held};
use dui_render_gpui::{
    Card, Pace, RenderEnv, Unfinished, begin_frame, card_env, flatten_layout_evidence,
    know_font_files, painted_texts, register_text_system, unseen_boxes, use_saved_images,
    weight_faces,
};
use gpui::prelude::*;
use gpui::{
    Bounds, ContentMask, HeadlessAppContext, PlatformTextSystem, Window, WindowHandle, canvas, div,
    point, px, size,
};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

/// What the painter refused, as a property and a reason.
type Refused = Rc<RefCell<Vec<(&'static str, &'static str)>>>;

/// The most frames a card on a map may take to get ready.
const FRAMES: usize = 10_000;

/// Where a card is shown: as far from the corner of the window as this, in pixels, and
/// how many of them there are to a CSS pixel.
#[derive(Clone, Copy)]
struct Camera {
    away: f32,
    zoom: f32,
}

const HOME: Camera = Camera {
    away: 0.0,
    zoom: 1.0,
};

/// Whether the last frame of a map left something to paint.
type Unready = Rc<Cell<bool>>;

struct Sheet {
    card: Option<Rc<Card>>,
    camera: Camera,
    /// Whether the card is one on a map, which paints in many frames.
    map: Option<Unready>,
    refused: Refused,
}

impl Default for Sheet {
    fn default() -> Self {
        Self {
            card: None,
            camera: HOME,
            map: None,
            refused: Refused::default(),
        }
    }
}

impl Render for Sheet {
    fn render(&mut self, window: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        begin_frame(window);
        let (refused, map, camera) = (self.refused.clone(), self.map.clone(), self.camera);
        let paint = self.card.clone().map(|card| {
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    let mask = Some(ContentMask { bounds });
                    *refused.borrow_mut() = window.with_content_mask(mask, |window| {
                        let origin = bounds.origin + point(px(camera.away), px(camera.away));
                        let Some(unready) = map else {
                            return card.paint(origin, camera.zoom, window, cx);
                        };
                        let mut pace = Pace::default();
                        let refused = card.paint_on_map(origin, camera.zoom, &mut pace, window, cx);
                        let side = |length: f32| px(length * camera.zoom);
                        let size = size(side(card.env.width), side(card.env.height));
                        let frame = Bounds { origin, size };
                        card.prepare_to_move(frame, &mut pace, window, cx);
                        unready.set(pace.needs_frame());
                        refused
                    });
                },
            )
            .size_full()
        });
        div().size_full().children(paint)
    }
}

/// The model, when `dui-core` accepts it, also in the form in which `dui open` sends it. A model
/// the core rejects is never drawn, so a picture cannot stand for a model no viewer would show.
fn valid_model(text: &str) -> Result<Value, String> {
    let text = &*unshared_text(text)?;
    if let Err(errors) = SourceModel::from_json(text) {
        let first = errors.first().map_or_else(
            || "validation failed".to_owned(),
            |error| format!("{}: {}", error.pointer, error.message),
        );
        return Err(format!("invalid model: {first}"));
    }
    serde_json::from_str(text).map_err(|error| error.to_string())
}

/// Draws one frame of a map with the card at the place of `camera`. Gives whether something is
/// left to paint.
fn frame_on_map(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Sheet>,
    camera: Camera,
) -> Result<bool, String> {
    let unready = Unready::default();
    let map = unready.clone();
    cx.update_window(window.into(), |view, window, cx| {
        let view = view.downcast::<Sheet>().map_err(|_| "another view")?;
        view.update(cx, |sheet, _| {
            (sheet.camera, sheet.map) = (camera, Some(map));
        });
        window.refresh();
        window.draw(cx).clear(cx);
        Ok(unready.get())
    })
    .map_err(|error| error.to_string())?
    .map_err(str::to_owned)
}

/// Draws the card on a map until nothing is left to paint.
fn settle(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Sheet>,
    place: Camera,
) -> Result<(), String> {
    for _ in 0..FRAMES {
        if !frame_on_map(cx, window, place)? {
            return Ok(());
        }
    }
    Err("the card on the map does not get ready".to_owned())
}

/// Paints the card of the window on a map that moves first and then rests at `place`.
fn rest_on_map(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Sheet>,
    place: Camera,
) -> Result<(), String> {
    let small = Camera {
        away: 7.0,
        zoom: 0.8,
    };
    settle(cx, window, small)?;
    settle(cx, window, place)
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
    extent: (f32, f32, f32),
) -> Result<Value, String> {
    let asset_dir = Path::new(model).parent().map(Path::to_owned);
    let model = fs::read_to_string(model)
        .map_err(|error| error.to_string())
        .and_then(|text| valid_model(&text))?;
    let on_map = env::var_os("DUI_DRAW_MAP").is_some();
    let (report, refused) = show(cx, window, (&model, asset_dir), extent, (HOME, on_map))?;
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
    if env::var_os("DUI_DRAW_RGBA").is_some() {
        fs::write(format!("{out}.rgba"), picture.as_raw()).map_err(|error| error.to_string())?;
    }
    Ok(with_refused(report, refused.take()))
}

/// The laid-out card. With `DUI_DRAW_STEPS` it is laid out with a rest after every step, as a
/// viewer does with a screen that takes longer than its frame, and the longest step is printed.
fn lay_out(model: &Value, env: &RenderEnv, window: &Window) -> Result<Card, String> {
    let text = window.text_system().clone();
    if env::var_os("DUI_DRAW_STEPS").is_none() {
        return Card::lay_out(model, env, None, text);
    }
    let mut unfinished = Unfinished::new(Rc::new(model.clone()), env.clone(), None, text);
    let (mut steps, mut longest) = (0, Duration::ZERO);
    loop {
        let start = Instant::now();
        let card = unfinished.go_on(|| true);
        steps += 1;
        longest = longest.max(start.elapsed());
        if let Some(card) = card {
            eprintln!("{steps} steps, the longest {} ms", longest.as_millis());
            return card;
        }
    }
}

/// Shows `model` in the window at the place of `camera`. Returns its report and what the painter refuses.
fn show(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<Sheet>,
    (model, asset_dir): (&Value, Option<PathBuf>),
    (width, height, screen): (f32, f32, f32),
    (camera, on_map): (Camera, bool),
) -> Result<(Value, Refused), String> {
    let env = RenderEnv {
        device_scale: screen,
        ..card_env(model, width, height, asset_dir)
    };
    let refused = Refused::default();
    let (report, texts, boxes, snapped, units) = cx
        .update_window(window.into(), |view, window, cx| {
            let card = lay_out(model, &env, window)?;
            let boxes = env::var_os("DUI_DRAW_BOXES").map(|_| {
                let tree = &card.layout.tree;
                let boxes = flatten_layout_evidence(tree, Some(&card.context));
                (boxes, unseen_boxes(tree, &card.context))
            });
            let snapped = env::var_os("DUI_DRAW_SNAPPED").map(|_| {
                card.layout
                    .snapped_boxes(&card.context, f64::from(window.scale_factor()))
            });
            let report = (
                card.report(model),
                painted_texts(&card.layout.tree),
                boxes,
                snapped,
                env::var_os("DUI_DRAW_FONT_UNITS")
                    .map(|_| card.context.font_unit_evidence(window.text_system())),
            );
            let view = view
                .downcast::<Sheet>()
                .map_err(|_| "the window has another view".to_owned())?;
            view.update(cx, |sheet, cx| {
                sheet.card = Some(Rc::new(card));
                sheet.refused = refused.clone();
                sheet.camera = camera;
                sheet.map = on_map.then(Unready::default);
                cx.notify();
            });
            window.refresh();
            window.draw(cx).clear(cx);
            Ok::<_, String>(report)
        })
        .map_err(|error| error.to_string())??;
    if on_map {
        rest_on_map(cx, window, camera)?;
    }
    let unresolved_elements = report.unresolved_elements;
    let mut report = serde_json::to_value(&report).map_err(|error| error.to_string())?;
    report["texts"] = json!(texts);
    if let Some((boxes, [hidden, placeholders])) = boxes {
        report["boxes"] = json!(boxes);
        report["hidden"] = json!(hidden);
        report["placeholders"] = json!(placeholders);
        report["unresolvedElements"] = json!(unresolved_elements);
    }
    if let Some(snapped) = snapped {
        report["snapped"] = json!(snapped);
    }
    if let Some(units) = units {
        report["fontUnits"] = units;
    }
    report["open"] = json!(open_points(model));
    Ok((report, refused))
}

fn with_refused(mut report: Value, refused: Vec<(&'static str, &'static str)>) -> Value {
    if let Some(list) = report["unrenderable"].as_array_mut() {
        list.extend(refused.into_iter().map(|(property, reason)| {
            json!({ "property": property, "text": "", "reason": reason, "unrenderable": true })
        }));
    }
    report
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

fn headless(fonts: Arc<dyn PlatformTextSystem>) -> HeadlessAppContext {
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(fonts.clone(), Arc::new(()), renderer);
    cx.update(|cx| register_text_system(cx, fonts));
    cx
}

/// The most bytes of an image that `dui` keeps from another site.
const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;

fn main() {
    if dui_remote_cache::offline() {
        use_saved_images(|url| {
            held(url, MAX_IMAGE_BYTES, RequestMode::NoCors).map(|image| image.bytes)
        });
    }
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
    let mut cx = headless(fonts);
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
