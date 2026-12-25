//! What the map viewer shows from frame to frame when a file is saved: never an empty card.

use crate::snapshot;
use dui_render_gpui::viewer::{
    Archive, Viewer,
    live::{Drawing, LivePicture, LiveView},
};
use gpui_kit::{AppContext, HeadlessAppContext, WindowHandle, px, size};
use serde_json::{Value, json};
use std::{cell::Cell, sync::OnceLock, time::Instant};

/// More than one frame can paint.
const ROWS: usize = 1500;
const RED: [u8; 3] = [200, 0, 0];
const BLUE: [u8; 3] = [0, 0, 200];

/// What the viewer says of itself in a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Said {
    /// How many pictures are still in the making.
    inexact: u64,
    /// How many cards show only their canvas.
    blank: u64,
    /// The number of the saved picture that is on the card, complete.
    painted: Option<u64>,
}

thread_local! {
    static SAID: Cell<Said> = Cell::default();
}

fn note(status: Value) {
    SAID.set(Said {
        inexact: status["inexact"].as_u64().expect("a count"),
        blank: status["blank"].as_u64().expect("a count"),
        painted: status["live"][0]["painted"].as_u64(),
    });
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
    fn rest(&mut self) -> Vec<(Colors, Said)> {
        let mut shown = vec![(self.colors(), SAID.get())];
        for _ in 0..1000 {
            if !self.next_frame() {
                return shown;
            }
            shown.push((self.colors(), SAID.get()));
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

/// Saves `page` over a card that shows `old` and gives what it shows at the end. Every frame
/// until then shows one of the two pictures, and the viewer says which.
fn saved(map: &mut Map, number: u64, page: &str, old: (Colors, Said)) -> (Colors, Said) {
    map.save(number, page);
    let shown = map.rest();
    let new = *shown.last().expect("a frame");
    assert_ne!(new.0, old.0);
    assert_eq!((new.1.inexact, new.1.painted), (0, Some(number)));
    for (frame, (colors, said)) in shown.iter().enumerate() {
        let expected = if said.painted == Some(number) {
            new.0
        } else {
            assert_eq!(said.painted, old.1.painted, "frame {frame}");
            old.0
        };
        assert_eq!((*colors, said.blank), (expected, 0), "frame {frame}");
    }
    // The new picture took more than one frame, so there was something to wait for.
    assert!(shown.iter().any(|(_, said)| said.inexact > 0));
    new
}

#[test]
fn a_saved_card_shows_the_old_picture_until_the_new_one_is_complete() {
    let mut map = Map::new(&page(RED));
    let red = *map.rest().last().expect("a frame");
    assert!(red.0.red > 1000 && red.0.blue == 0, "{red:?}");
    let blue = saved(&mut map, 1, &page(BLUE), red);
    assert_eq!((blue.0.red, blue.0.blue), (0, red.0.red));
    let again = saved(&mut map, 2, &page(RED), blue);
    assert_eq!(again.0, red.0);
}

#[test]
fn a_second_save_before_the_first_is_painted_shows_no_empty_card_either() {
    let mut map = Map::new(&page(RED));
    let (old, _) = *map.rest().last().expect("a frame");
    map.save(1, &page(BLUE));
    map.next_frame();
    map.save(2, &page(BLUE));
    let shown = map.rest();
    for (colors, said) in &shown {
        assert!(
            colors.red == old.red || colors.blue == old.red,
            "{colors:?}"
        );
        assert_eq!(said.blank, 0);
    }
    assert_eq!(
        shown.last().and_then(|(_, said)| said.painted),
        Some(2),
        "the first one was never complete, or no longer shows"
    );
}
