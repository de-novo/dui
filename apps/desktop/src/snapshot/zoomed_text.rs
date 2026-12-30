//! The width of text on a zoomed card. A card shows a page smaller or larger, so its text takes
//! the same share of the card at every zoom.
use super::{capture, drawn_app, open_view, render_frame};
use dui_render_gpui::{
    Card, card_env,
    viewer::{Archive, Viewer},
};
use gpui_kit::{
    AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div,
    px, size, test::TestWindowExt as _,
};
use serde_json::{Value, json};
use std::{path::PathBuf, rc::Rc};

const TEXT: &str = "Operations Console";
const ZOOMS: [f32; 6] = [0.25, 0.61, 0.74, 0.89, 1.0, 1.5];
/// Font family and weight of each row.
const ROWS: [(&str, u32); 4] = [
    ("system-ui", 400),
    ("system-ui", 600),
    ("Arial", 400),
    ("Arial", 700),
];
const ROW: u32 = 40;
const WIDTH: u32 = 240;
/// Pixels to a point, so that a part of a pixel is little even at the smallest zoom.
pub(super) const DEVICE: f32 = 8.0;

pub(super) fn location() -> Value {
    json!({"file":"app.tsx","line":1,"column":1,"start":0,"end":1})
}

pub(super) fn declared(property: &str, value: Value) -> Value {
    json!({"property":property,"value":value,
           "from":{"syntax":"inline","text":"test","location":location()}})
}

pub(super) fn length(property: &str, value: u32) -> Value {
    declared(property, json!({"kind":"length","unit":"px","value":value}))
}

pub(super) fn keyword(property: &str, value: &str) -> Value {
    declared(property, json!({"kind":"keyword","value":value}))
}

fn page() -> Value {
    let row = |(index, (family, weight)): (usize, &(&str, u32))| {
        json!({
            "kind":"element", "id":format!("row{index}"), "tag":"div", "location":location(),
            "style":[
                keyword("display", "block"), keyword("fontFamily", family),
                length("fontSize", 16), length("height", ROW), length("lineHeight", ROW),
                declared("fontWeight", json!({"kind":"number","value":weight})),
            ],
            "children":[{"kind":"text","id":format!("row{index}/text"),"location":location(),
                "parts":[{"kind":"literal","value":TEXT}]}]
        })
    };
    json!({
        "schemaVersion":1, "extractor":{"name":"test","version":"0"},
        "files":[{"path":"app.tsx","language":"typescript","sha256":"0".repeat(64)}],
        "components":[{"id":"Page","name":"Page","location":location(),"root":{
            "kind":"element", "id":"page", "tag":"main", "location":location(),
            "style":[keyword("display", "block")],
            "children":ROWS.iter().enumerate().map(row).collect::<Vec<_>>(),
        }}]
    })
}

struct Sheet {
    card: Rc<Card>,
    width: f32,
    zoom: f32,
}

impl Render for Sheet {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        dui_render_gpui::begin_frame(window);
        div().size_full().bg(gpui_kit::white()).child(
            div()
                .w(px(self.width * self.zoom))
                .h_full()
                .child(self.card.clone().element()),
        )
    }
}

/// How wide the ink of each row is, in pixels of the page.
fn ink_widths(picture: &image::RgbaImage, zoom: f32) -> Vec<f64> {
    let scale = f64::from(zoom * DEVICE);
    (0..ROWS.len() as u32)
        .map(|row| {
            let edge = |row: u32| (f64::from(row * ROW) * scale) as u32;
            let inked =
                |x: u32| (edge(row)..edge(row + 1)).any(|y| picture.get_pixel(x, y).0[1] < 128);
            let columns: Vec<u32> = (0..picture.width()).filter(|x| inked(*x)).collect();
            match columns[..] {
                [first, .., last] => f64::from(last + 1 - first) / scale,
                _ => 0.0,
            }
        })
        .collect()
}

/// The card of `model`, `width` by `height` CSS pixels, at `zoom` in a window half as large again.
pub(super) fn drawn_card(model: Value, (width, height): (u32, u32), zoom: f32) -> image::RgbaImage {
    let mut cx = drawn_app();
    let extent = size(px(width as f32 * 1.5), px(height as f32 * 1.5));
    let window = cx
        .open_window(extent, move |window, cx| {
            let env = card_env(&model, width as f32, height as f32, None);
            let text = window.text_system().clone();
            let card = Card::lay_out(&model, &env, None, text).expect("a card");
            let (card, width) = (Rc::new(card), width as f32);
            cx.new(|_| Sheet { card, width, zoom })
        })
        .expect("a window");
    cx.simulate_window_scale_factor_change(window.into(), DEVICE);
    cx.update_window(window.into(), |_, window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    })
    .expect("a frame");
    cx.capture_screenshot(window.into()).expect("a picture")
}

/// `DUI_ZOOM_PICTURES` names a folder for the drawn cards.
fn widths_at(zoom: f32) -> Vec<f64> {
    let picture = drawn_card(page(), (WIDTH, ROW * ROWS.len() as u32), zoom);
    if let Some(folder) = std::env::var_os("DUI_ZOOM_PICTURES") {
        let folder = PathBuf::from(folder);
        std::fs::create_dir_all(&folder).expect("a folder");
        let name = format!("text-at-{:03}.png", (zoom * 100.0).round());
        picture.save(folder.join(name)).expect("a picture");
    }
    ink_widths(&picture, zoom)
}

#[test]
fn text_keeps_its_width_at_every_zoom_of_a_card() {
    let whole = widths_at(1.0);
    assert!(whole.iter().all(|width| *width > 100.0), "{whole:?}");
    let mut wrong = Vec::new();
    for zoom in ZOOMS {
        for ((width, whole), (family, weight)) in widths_at(zoom).iter().zip(&whole).zip(ROWS) {
            let more = (width / whole - 1.0) * 100.0;
            let line = format!("{family} {weight} at {zoom}: {width:.2}px, {more:+.2}%");
            println!("{line}");
            if more.abs() >= 1.0 {
                wrong.push(line);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Two texts close to each other in a header, as `fixtures/large-router` has them.
fn header() -> Value {
    let text = |id: &str, weight: u32, words: &str| {
        json!({
            "kind":"element", "id":id, "tag":"span", "location":location(),
            "style":[
                keyword("display", "block"), keyword("fontFamily", "system-ui"),
                length("fontSize", 16), length("lineHeight", ROW),
                keyword("whiteSpace", "nowrap"),
                declared("fontWeight", json!({"kind":"number","value":weight})),
            ],
            "children":[{"kind":"text","id":format!("{id}/text"),"location":location(),
                "parts":[{"kind":"literal","value":words}]}]
        })
    };
    let mut model = page();
    model["components"][0]["root"] = json!({
        "kind":"element", "id":"page", "tag":"header", "location":location(),
        "style":[keyword("display", "flex"), length("columnGap", 4), length("paddingStart", 16)],
        "children":[text("name", 600, TEXT), text("place", 400, "Workspace")],
    });
    model["screens"] = json!([{"id":"route:/","name":"Page","route":"/","component":"Page",
        "origin":"syntax","location":location()}]);
    model
}

/// Draws the viewer, and leaves the run beside the pictures for the browser viewer to show.
#[test]
#[ignore = "draws pictures into DUI_ZOOM_PICTURES"]
fn draw_the_viewer_with_a_zoomed_header() {
    let folder = PathBuf::from(std::env::var_os("DUI_ZOOM_PICTURES").expect("a folder"));
    let run = folder.join("archive/run");
    std::fs::create_dir_all(&run).expect("a folder");
    let model = header().to_string();
    std::fs::write(run.join("expanded-model.json"), &model).expect("a model");
    let runs = json!({"runs":[{"id":"zoom","name":"Zoom", "screenCount":1,
        "path":"run/expanded-model.json"}]});
    std::fs::write(folder.join("archive/runs.json"), runs.to_string()).expect("a list");
    for extent in [(1440, 920), (390, 844)] {
        let archive = Archive::read(&model).expect("a card");
        let mut cx = drawn_app();
        let (window, _) = open_view(&mut cx, extent, move |window, cx| {
            let input = Ok((archive, "zoom".to_owned()));
            cx.new(|cx| Viewer::new(input, |_| {}, window, cx))
        })
        .expect("a viewer");
        // Fitted, then twice smaller by a fifth.
        for key in ["", "-", "-"] {
            if !key.is_empty() {
                cx.update_window(window, |_, window, cx| window.press(key, cx))
                    .expect("a window");
            }
            for _ in 0..400 {
                cx.run_until_parked();
                render_frame(&mut cx, window).expect("a frame");
                let asked =
                    cx.update_window(window, |_, window, cx| window.simulate_next_frame(cx));
                if asked.expect("a window") == 0 {
                    break;
                }
            }
        }
        let file = folder.join(format!("native-{}x{}.png", extent.0, extent.1));
        cx.update_window(window, |_, window, _| capture(window, &file))
            .expect("a window")
            .expect("a picture");
    }
}
