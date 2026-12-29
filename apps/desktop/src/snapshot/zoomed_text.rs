//! The width of text on a zoomed card. A card shows a page smaller or larger, so its text takes
//! the same share of the card at every zoom.
use super::drawn_app;
use dui_render_gpui::{Card, card_env};
use gpui_kit::{
    AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div,
    px, size,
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
const DEVICE: f32 = 8.0;

fn location() -> Value {
    json!({"file":"app.tsx","line":1,"column":1,"start":0,"end":1})
}

fn declared(property: &str, value: Value) -> Value {
    json!({"property":property,"value":value,
           "from":{"syntax":"inline","text":"","location":location()}})
}

fn length(property: &str, value: u32) -> Value {
    declared(property, json!({"kind":"length","unit":"px","value":value}))
}

fn keyword(property: &str, value: &str) -> Value {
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
    zoom: f32,
}

impl Render for Sheet {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        dui_render_gpui::begin_frame(window);
        div().size_full().bg(gpui_kit::white()).child(
            div()
                .w(px(WIDTH as f32 * self.zoom))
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

/// `DUI_ZOOM_PICTURES` names a folder for the drawn cards.
fn widths_at(zoom: f32) -> Vec<f64> {
    let mut cx = drawn_app();
    let extent = size(
        px(WIDTH as f32 * 1.5),
        px((ROW * ROWS.len() as u32) as f32 * 1.5),
    );
    let window = cx
        .open_window(extent, move |window, cx| {
            let height = (ROW * ROWS.len() as u32) as f32;
            let env = card_env(&page(), WIDTH as f32, height, None);
            let text = window.text_system().clone();
            let card = Card::lay_out(&page(), &env, None, text).expect("a card");
            let card = Rc::new(card);
            cx.new(|_| Sheet { card, zoom })
        })
        .expect("a window");
    cx.simulate_window_scale_factor_change(window.into(), DEVICE);
    cx.update_window(window.into(), |_, window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    })
    .expect("a frame");
    let picture = cx.capture_screenshot(window.into()).expect("a picture");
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
