//! What the map viewer shows from frame to frame when a file is saved: never an empty card.

use crate::snapshot;
use dui_render_gpui::viewer::{
    Archive, Viewer,
    live::{Drawing, LivePicture, LiveView},
};
use gpui_kit::{AppContext, HeadlessAppContext, WindowHandle, px, size};
use serde_json::{Value, json};
use std::{cell::RefCell, sync::OnceLock, time::Instant};

/// More than one frame can paint.
const ROWS: usize = 1500;
const RED: [u8; 3] = [200, 0, 0];
const BLUE: [u8; 3] = [0, 0, 200];

thread_local! {
    /// How many pictures each frame left in the making.
    static INEXACT: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

fn note(status: Value) {
    let inexact = status["inexact"].as_u64().expect("a count");
    INEXACT.with_borrow_mut(|frames| frames.push(inexact));
}

fn now_ms() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

/// A screen full of small boxes in one color.
fn page([r, g, b]: [u8; 3]) -> String {
    let location = json!({"file": "a.html", "line": 1, "column": 1, "start": 0, "end": 1});
    let from = json!({"syntax": "stylesheet", "text": "", "location": location});
    let style =
        |property: &str, value: Value| json!({"property": property, "value": value, "from": from});
    let pixels = |count: usize| json!({"kind": "length", "value": count, "unit": "px"});
    let color = json!({"kind": "color", "value": format!("#{r:02x}{g:02x}{b:02x}")});
    let row = [
        style("height", pixels(4)),
        style("borderRadius", pixels(1)),
        style("backgroundColor", color),
    ];
    let element = |id: String, style: Value, children: Vec<Value>| {
        json!({"kind": "element", "id": id, "tag": "div", "location": location, "style": style,
            "children": children})
    };
    let rows = (0..ROWS).map(|row_number| element(format!("row{row_number}"), json!(row), vec![]));
    let root = element("root".to_owned(), json!([]), rows.collect());
    json!({"schemaVersion": 1, "extractor": {"name": "test", "version": "1"},
        "files": [{"path": "a.html", "language": "html", "sha256": "0".repeat(64)}],
        "components": [{"id": "page", "name": "page", "location": location, "root": root}],
        "screens": [{"id": "home", "name": "home", "component": "page", "origin": "syntax",
            "location": location}]})
    .to_string()
}

struct Map {
    cx: HeadlessAppContext,
    window: WindowHandle<Viewer>,
}

impl Map {
    fn new(page: &str) -> Self {
        let mut cx = snapshot::drawn_app();
        let archive = Archive::read(page).expect("a page");
        let window = cx
            .open_window(size(px(900.0), px(700.0)), |window, cx| {
                let input = Ok((archive, "test".to_owned()));
                cx.new(|cx| Viewer::new(input, note, window, cx))
            })
            .expect("window");
        Self { cx, window }
    }

    /// Does what the viewer asked for in the next frame. Whether it asked for anything.
    fn next_frame(&mut self) -> bool {
        let asked = self
            .cx
            .update_window(self.window.into(), |_, window, cx| {
                window.simulate_next_frame(cx) > 0
            })
            .expect("window");
        self.cx.run_until_parked();
        asked
    }

    /// Shows frames until none is asked for, and gives what each of them showed.
    fn rest(&mut self) -> Vec<Colors> {
        let mut shown = vec![self.colors()];
        for _ in 0..1000 {
            if !self.next_frame() {
                return shown;
            }
            shown.push(self.colors());
        }
        panic!("the map does not come to rest");
    }

    /// Lays a saved picture out, as following a server does, and shows it.
    fn save(&mut self, number: u64, page: &str) {
        let picture = LivePicture {
            screen: "home".to_owned(),
            number,
            picture: Archive::read(page),
            times: json!({}),
        };
        let mut picture = Some(picture);
        loop {
            let drawing = self
                .cx
                .update_window(self.window.into(), |view, window, cx| {
                    let view = view.downcast::<Viewer>().expect("the viewer");
                    view.update(cx, |viewer, cx| match picture.take() {
                        Some(picture) => viewer.draw_live(picture, now_ms, window, cx),
                        None => viewer.go_on_live("home", now_ms, window, cx),
                    })
                })
                .expect("window");
            if drawing != Drawing::Unfinished {
                return;
            }
        }
    }

    fn colors(&mut self) -> Colors {
        let picture = self.cx.capture_screenshot(self.window.into());
        let picture = picture.expect("a picture").into_raw();
        let count = |color: [u8; 3]| {
            let is = |pixel: &&[u8]| pixel[..3] == color;
            picture.chunks_exact(4).filter(is).count()
        };
        Colors {
            red: count(RED),
            blue: count(BLUE),
        }
    }
}

/// How many pixels of the window have the color of each page.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Colors {
    red: usize,
    blue: usize,
}

#[test]
fn a_saved_card_shows_the_old_picture_until_the_new_one_is_complete() {
    let mut map = Map::new(&page(RED));
    let old = *map.rest().last().expect("a frame");
    assert!(old.red > 1000 && old.blue == 0, "{old:?}");
    INEXACT.take();

    map.save(1, &page(BLUE));
    let shown = map.rest();
    let new = *shown.last().expect("a frame");
    assert!(new.blue == old.red && new.red == 0, "{new:?}");
    let other: Vec<_> = (shown.iter().enumerate())
        .filter(|(_, colors)| **colors != old && **colors != new)
        .collect();
    assert!(other.is_empty(), "neither picture: {other:?}");
    // The new picture took more than one frame, so there was something to wait for.
    let inexact = INEXACT.take();
    assert!(inexact.iter().any(|&count| count > 0), "{inexact:?}");
    assert_eq!(inexact.last(), Some(&0));
}

#[test]
fn a_second_save_before_the_first_is_painted_shows_no_empty_card_either() {
    let mut map = Map::new(&page(RED));
    let old = *map.rest().last().expect("a frame");
    map.save(1, &page(BLUE));
    map.next_frame();
    map.save(2, &page(BLUE));
    for colors in map.rest() {
        assert!(
            colors.red == old.red || colors.blue == old.red,
            "{colors:?}"
        );
    }
}
