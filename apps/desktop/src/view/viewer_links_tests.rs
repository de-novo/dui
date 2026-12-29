//! Following the links of a screen in the map viewer, with the events that a person makes.

use crate::snapshot;
use dui_render_gpui::viewer::{
    Archive, Viewer,
    live::{Drawing, LivePicture, LiveView as _},
};
use gpui_kit::{
    AppContext, HeadlessAppContext, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PlatformInput, Point, WindowHandle, point, px, size, test::TestWindowExt as _,
};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::BTreeMap};

const DESKTOP: (f32, f32) = (1440.0, 920.0);
const PHONE: (f32, f32) = (390.0, 844.0);

thread_local! {
    static SAID: RefCell<Value> = const { RefCell::new(Value::Null) };
}

fn place(line: usize) -> Value {
    json!({"file": "src/App.tsx", "line": line, "column": 1, "start": line, "end": line + 1})
}

/// A screen with a link on each row, whose addresses are given.
fn component(id: &str, line: usize, links: &[&str]) -> Value {
    let style = |property: &str, value: usize| {
        json!({"property": property, "value": {"kind": "length", "value": value, "unit": "px"},
            "from": {"syntax": "inline", "text": "test", "location": place(line)}})
    };
    let shown = json!({"property": "display", "value": {"kind": "keyword", "value": "block"},
        "from": {"syntax": "inline", "text": "test", "location": place(line)}});
    let row = |(row, address): (usize, &&str)| {
        json!({"kind": "element", "id": format!("{id}:{row}"), "tag": "a",
            "location": place(line + row + 1), "style": [style("height", 60), shown],
            "props": {"href": {"kind": "literal", "value": address}}, "children": []})
    };
    let rows: Vec<_> = links.iter().enumerate().map(row).collect();
    let slot = json!({"id": format!("slot:{id}"), "name": "open", "kind": "local",
        "type": {"kind": "boolean"}, "initial": {"kind": "literal", "value": false},
        "origin": "syntax", "location": place(line)});
    json!({"id": id, "name": id, "location": place(line), "slots": [slot],
        "root": {"kind": "element", "id": format!("{id}:root"), "tag": "div",
            "location": place(line), "style": [], "children": rows}})
}

pub(super) fn app() -> String {
    let pages: [(&str, &str, &[&str]); 3] = [
        (
            "a-home",
            "/",
            &["/orders", "https://example.com/", "/orders/7", "#top"],
        ),
        ("b-orders", "/orders", &["/settings", "/"]),
        ("c-settings", "/settings", &[]),
    ];
    let components = pages.iter().enumerate();
    let components: Vec<_> = components
        .map(|(i, (id, _, links))| component(id, 10 * i + 1, links))
        .collect();
    let screens: Vec<_> = pages
        .iter()
        .map(|(id, route, _)| {
            json!({"id": format!("route:{route}"), "name": id, "route": route, "component": id,
                "origin": "syntax", "location": place(1)})
        })
        .collect();
    json!({"schemaVersion": 1, "extractor": {"name": "test", "version": "1"},
        "files": [{"path": "src/App.tsx", "language": "typescript", "sha256": "0".repeat(64)}],
        "components": components, "screens": screens})
    .to_string()
}

struct Map {
    cx: HeadlessAppContext,
    window: WindowHandle<Viewer>,
}

impl Map {
    fn new(size: (f32, f32)) -> Self {
        Self::of(&app(), size)
    }

    fn of(model: &str, size: (f32, f32)) -> Self {
        Self::show(Archive::read(model).expect("a model"), size)
    }

    fn show(archive: Archive, (width, height): (f32, f32)) -> Self {
        let mut cx = snapshot::undrawn_app();
        let window = cx
            .open_window(size(px(width), px(height)), |window, cx| {
                let input = Ok((archive, "test".to_owned()));
                let note = |status| SAID.set(status);
                cx.new(|cx| Viewer::new(input, note, window, cx))
            })
            .expect("window");
        let mut map = Self { cx, window };
        map.rest();
        map
    }

    /// Shows frames until none is asked for.
    fn rest(&mut self) {
        for _ in 0..1000 {
            self.cx.run_until_parked();
            let asked = self.cx.update_window(self.window.into(), |_, window, cx| {
                window.render_frame(cx);
                window.simulate_next_frame(cx) > 0
            });
            if !asked.expect("window") {
                return;
            }
        }
        panic!("the map does not come to rest");
    }

    /// Shows `page` as the picture that a followed server has of a screen.
    fn draw(&mut self, screen: &str, page: &str) {
        let picture = LivePicture {
            screen: screen.to_owned(),
            number: 1,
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
                        Some(picture) => viewer.draw_live(picture, || 0.0, window, cx),
                        None => viewer.go_on_live(screen, || 0.0, window, cx),
                    })
                });
            if drawing.expect("window") != Drawing::Unfinished {
                break;
            }
        }
        self.rest();
    }

    fn press(&mut self, keys: &str) -> Value {
        for key in keys.split(' ') {
            let window = self.window.into();
            self.cx
                .update_window(window, |_, window, cx| window.press(key, cx))
                .expect("window");
            self.rest();
        }
        SAID.with_borrow(Value::clone)
    }

    fn send(&mut self, events: Vec<PlatformInput>) -> Value {
        for event in events {
            self.cx
                .update_window(self.window.into(), |_, window, cx| {
                    window.dispatch_event(event, cx);
                })
                .expect("window");
            self.rest();
        }
        SAID.with_borrow(Value::clone)
    }

    fn drag(&mut self, from: Point<gpui_kit::Pixels>, by: f32, modifiers: Modifiers) -> Value {
        let to = from + point(px(by), px(0.0));
        let button = MouseButton::Left;
        let down = MouseDownEvent {
            button,
            position: from,
            modifiers,
            click_count: 1,
            ..Default::default()
        };
        let moved = MouseMoveEvent {
            position: to,
            pressed_button: Some(button),
            modifiers,
        };
        let up = MouseUpEvent {
            button,
            position: to,
            modifiers,
            click_count: 1,
        };
        self.send(vec![
            PlatformInput::MouseDown(down),
            PlatformInput::MouseMove(moved),
            PlatformInput::MouseUp(up),
        ])
    }

    fn point_at(&mut self, position: Point<gpui_kit::Pixels>) -> Value {
        let moved = MouseMoveEvent {
            position,
            ..Default::default()
        };
        self.send(vec![PlatformInput::MouseMove(moved)])
    }
}

/// The middle of the chosen link in the window.
fn middle(said: &Value) -> Point<gpui_kit::Pixels> {
    let at = |i: usize| said["links"]["bounds"][i].as_f64().expect("bounds") as f32;
    point(px(at(0) + at(2) / 2.0), px(at(1) + at(3) / 2.0))
}

fn steps(said: &Value) -> [&Value; 3] {
    [
        &said["selected"],
        &said["links"]["back"],
        &said["links"]["forward"],
    ]
}

#[test]
fn the_keyboard_follows_links_and_comes_back_to_where_it_was() {
    for size in [DESKTOP, PHONE] {
        let mut map = Map::new(size);
        let home = map.press("right l");
        assert_eq!(home["links"]["count"], 4);
        assert_eq!(home["links"]["chosen"], "a-home:0");
        assert_eq!(home["links"]["label"], "/orders · Discovered");
        let orders = map.press("enter");
        assert_eq!(steps(&orders), [1, 1, 0]);
        assert_eq!(orders["links"]["chosen"], Value::Null);
        assert_eq!(steps(&map.press("l enter")), [2, 2, 0]);
        // Back twice, to the link that was chosen and the same part of the map.
        let back = map.press("backspace");
        assert_eq!(steps(&back), [1, 1, 1]);
        assert_eq!(back["links"]["chosen"], "b-orders:0");
        let back = map.press("backspace");
        assert_eq!(steps(&back), [0, 0, 2]);
        for part in ["pan", "zoom", "node", "inspectorOpen", "slots", "tab"] {
            assert_eq!(back[part], home[part], "{part} at {size:?}");
        }
        assert_eq!(back["links"]["bounds"], home["links"]["bounds"]);
        assert_eq!(steps(&map.press("backspace")), [0, 0, 2]);
        // Forward does the moves again, and another link forgets them.
        assert_eq!(steps(&map.press("shift-backspace")), [1, 1, 1]);
        assert_eq!(steps(&map.press("shift-l")), [1, 1, 1]);
        assert_eq!(steps(&map.press("enter")), [0, 2, 0]);
    }
}

#[test]
fn a_link_without_a_screen_says_so_and_goes_nowhere() {
    let mut map = Map::new(DESKTOP);
    map.press("right l");
    for label in [
        "External, not opened · https://example.com/",
        "Unresolved, no screen · /orders/7",
        "Stays on this screen",
    ] {
        let said = map.press("l");
        assert_eq!(said["links"]["label"], label);
        assert_eq!(said["links"]["leads"], false);
        assert_eq!(steps(&map.press("enter")), [0, 0, 0]);
    }
    // After the last link comes the first one.
    assert_eq!(map.press("l")["links"]["chosen"], "a-home:0");
}

#[test]
fn going_back_restores_the_state_that_the_screen_was_left_in() {
    let mut map = Map::new(DESKTOP);
    let left = map.press("right s l");
    let changed = map.press("enter left s");
    assert_eq!(changed["selected"], 0);
    assert_ne!(changed["slots"], left["slots"]);
    let back = map.press("backspace");
    assert_eq!(
        (&back["selected"], &back["slots"]),
        (&json!(0), &left["slots"])
    );
}

#[test]
fn a_click_on_a_link_goes_and_a_drag_or_an_inspecting_click_does_not() {
    for size in [DESKTOP, PHONE] {
        let mut map = Map::new(size);
        let home = map.press("right l");
        let link = middle(&home);
        let alt = Modifiers {
            alt: true,
            ..Default::default()
        };
        let inspected = map.drag(link, 0.0, alt);
        assert_eq!(steps(&inspected), [0, 0, 0]);
        assert_eq!(inspected["node"], "a-home:0");
        let dragged = map.drag(link, 40.0, Modifiers::default());
        assert_eq!(steps(&dragged), [0, 0, 0]);
        assert_ne!(dragged["pan"], home["pan"]);
        let pointed = map.point_at(middle(&dragged));
        assert_eq!(pointed["links"]["hovered"], "a-home:0");
        let gone = map.drag(middle(&dragged), 0.0, Modifiers::default());
        assert_eq!(steps(&gone), [1, 1, 0]);
        let back = map.press("backspace");
        assert_eq!(back["pan"], dragged["pan"]);
    }
}

#[test]
fn the_first_click_on_a_screen_only_selects_it() {
    let mut map = Map::new(DESKTOP);
    let focused = map.press("right l");
    // The same link on the map of all screens.
    let all = map.press("m");
    let gone = map.drag(middle(&all), 0.0, Modifiers::default());
    assert_eq!(steps(&gone), [0, 0, 0]);
    assert_eq!(gone["zoom"], focused["zoom"]);
}

#[test]
fn the_keys_for_links_are_letters_while_somebody_searches() {
    let mut map = Map::new(DESKTOP);
    map.press("right l enter");
    let said = map.press("/ l o backspace");
    assert_eq!(said["filter"], "l");
    assert_eq!(said["links"]["back"], 1);
    assert_eq!(said["selected"], Value::Null);
}

/// The app when one page was executed and a step of its replay left it.
pub(super) fn departed(to: &Value) -> String {
    let mut app: Value = serde_json::from_str(&app()).expect("a model");
    app["components"].as_array_mut().expect("pages").truncate(1);
    for screen in app["screens"].as_array_mut().expect("screens") {
        screen["component"] = json!("a-home");
    }
    app["components"][0]["root"]["children"][2]["props"]["id"] =
        json!({"kind": "literal", "value": "last-order"});
    let at =
        |entry: u32| json!({"document": 1, "entry": entry, "index": entry - 1, "length": entry});
    app["executedDocument"] = json!({"url": "https://dui.local/", "servedRoot": "file:///app/",
        "replay": {"id": "open", "initialState": "default",
            "steps": [{"kind": "click", "targetId": "last-order", "outcome": "changed",
                "effects": {"markup": true, "focus": false, "control": false, "requests": false},
                "navigation": [{"kind": "push", "from": at(1), "to": at(2), "pathChanged": true,
                    "queryChanged": false, "fragmentChanged": false}]}],
            "departure": {"step": 0, "route": "/settings", "to": to, "inputs": {"queryKeys": [],
                "storage": [], "sessionStorage": [], "cookies": []}}}});
    app.to_string()
}

#[test]
fn a_step_that_left_the_screen_is_followed_as_an_observed_link() {
    let screen = json!({"kind": "screen", "screen": "route:/settings"});
    let mut map = Map::of(&departed(&screen), DESKTOP);
    let said = map.press("right l l l");
    assert_eq!(said["links"]["label"], "/settings · Observed");
    assert_eq!(steps(&map.press("enter")), [2, 1, 0]);
    assert_eq!(steps(&map.press("backspace")), [0, 0, 1]);

    let several = json!({"kind": "unresolved", "reason": "ambiguous"});
    let mut map = Map::of(&departed(&several), DESKTOP);
    let said = map.press("right l l l");
    let label = "Unresolved, several screens match · /settings";
    assert_eq!(said["links"]["label"], label);
    assert_eq!(steps(&map.press("enter")), [0, 0, 0]);
}

/// The same in the shape of a `dui expand` output, which holds the replayed screen alone.
pub(super) fn replayed(to: &Value) -> String {
    let mut model: Value = serde_json::from_str(&departed(to)).expect("a model");
    model["screens"]
        .as_array_mut()
        .expect("screens")
        .truncate(1);
    model.to_string()
}

#[test]
fn a_picture_of_one_screen_leads_to_the_screens_of_the_map() {
    let to = json!({"kind": "screen", "screen": "route:/settings"});
    let mut map = Map::new(DESKTOP);
    map.draw("route:/", &replayed(&to));
    let said = map.press("right l l l");
    assert_eq!(said["links"]["label"], "/settings · Observed");
    assert_eq!(steps(&map.press("enter")), [2, 1, 0]);
    assert_eq!(steps(&map.press("backspace")), [0, 0, 1]);
}

/// Runs stored before #2775 have the component's name as the label of such a screen.
#[test]
fn a_screen_with_only_a_template_is_named_by_it() {
    let id = "route-template:/orders/:id";
    let mut model: Value = serde_json::from_str(&app()).expect("a model");
    let orders = &mut model["screens"][1];
    orders["id"] = json!(id);
    orders["routeTemplate"] = json!("/orders/:id");
    orders.as_object_mut().expect("a screen").remove("route");
    let screens = model["screens"].as_array_mut().expect("screens");
    screens.sort_by_key(|screen| screen["id"].to_string());
    model["edges"] = json!([{"id": "e", "from": "a-home:0", "kind": "link", "origin": "syntax",
        "to": {"kind": "screen", "screen": id}, "location": place(2)}]);
    // The address of the first link is that of no screen, as in a real app.
    model["components"][0]["root"]["children"][0]["props"]["href"]["value"] = json!("/orders/42");
    for label in ["b-orders", "/orders/:id"] {
        let nodes = json!([
            {"kind": "screen", "id": "route:/", "label": "/", "name": "a-home",
                "component": "a-home"},
            {"kind": "screen", "id": id, "label": label, "name": "b-orders",
                "component": "b-orders", "routeTemplate": "/orders/:id"},
        ]);
        let graph = json!({"sourceModel": "source-model.json", "nodes": nodes,
            "edges": [{"kind": "linksTo", "source": "route:/", "target": id}]});
        for size in [DESKTOP, PHONE] {
            let read = Archive::read(&model.to_string());
            let models = BTreeMap::from([("source-model.json".to_owned(), read)]);
            let archive = Archive::from_run(&graph, &models).expect("a run");
            let mut map = Map::show(archive, size);
            let said = map.press("right l");
            assert_eq!(said["links"]["label"], "/orders/:id · Discovered");
            let said = map.press("enter");
            assert_eq!(said["selected"], 1);
            assert_eq!(said["selection"]["route"], "/orders/:id");
        }
    }
}
