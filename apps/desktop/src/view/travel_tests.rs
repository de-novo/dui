//! Following the links of a screen in the desktop window, with the events that a person makes.
use super::{
    DuiDesktopView,
    link_bar::BAR,
    live::Live,
    viewer_links_tests::{SAVED, app, departed, replayed},
};
use crate::{
    model_card::{load_run_model, read_screen},
    options::{LaunchOptions, ViewMode},
    snapshot,
    store::{EdgeItem, RunItem, ScreenItem},
};
use dui_core::source_model::Diagnostic;
use dui_render_gpui::viewer::{
    ProjectEntry,
    live::{LiveCondition, LiveNews, LivePicture, LiveView as _},
};
use gpui_kit::{
    AnyWindowHandle, Entity, HeadlessAppContext, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PlatformInput, ScrollEvent,
    base::test_support::texts,
    point, px,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use serde_json::{Value, json};
use std::fs;
use tempfile::TempDir;

struct Desk {
    cx: HeadlessAppContext,
    handle: AnyWindowHandle,
    view: Entity<DuiDesktopView>,
    _home: TempDir,
}

fn run(home: &TempDir, model: &str) -> RunItem {
    let dir = home.path().join("run");
    fs::create_dir_all(&dir).expect("run folder");
    fs::write(dir.join("expanded-model.json"), model).expect("model");
    let screen = |route: &str| ScreenItem {
        id: format!("route:{route}"),
        path: route.into(),
        native_source: None,
        cells: Vec::new(),
        outgoing: vec![EdgeItem {
            from_path: route.into(),
            to_path: "/settings".into(),
            source: "syntax".into(),
        }],
    };
    RunItem {
        id: "run".into(),
        project_id: "app".into(),
        project_name: "app".into(),
        branch: None,
        project_path: None,
        run_dir: Some(dir),
        created_at_ms: 1,
        screens: ["/", "/orders", "/settings"].map(screen).into(),
    }
}

impl Desk {
    fn open(full: bool) -> Self {
        Self::sized(full, (1440, 920))
    }

    fn sized(full: bool, size: (u32, u32)) -> Self {
        Self::of(&app(), full, size)
    }

    fn of(model: &str, full: bool, size: (u32, u32)) -> Self {
        let home = tempfile::tempdir().expect("example folder");
        Self::saved(home, model, full, size)
    }

    /// A run whose folder can hold more than its model.
    fn saved(home: TempDir, model: &str, full: bool, (width, height): (u32, u32)) -> Self {
        let mut cx = snapshot::undrawn_app();
        let opts = LaunchOptions {
            dui_home: home.path().join("nothing"),
            viewport_width: width,
            viewport_height: height,
            ..LaunchOptions::default()
        };
        let (handle, view) = snapshot::open_offscreen(&mut cx, opts).expect("window");
        let runs = vec![run(&home, model)];
        let mut desk = Self {
            cx,
            handle,
            view,
            _home: home,
        };
        desk.change(|view| {
            view.workspace.runs = runs;
            view.view_mode = ViewMode::Detail;
            view.full_1x_detail = full;
            view.fit_map();
        });
        desk
    }

    fn change<R>(&mut self, change: impl FnOnce(&mut DuiDesktopView) -> R) -> R {
        let view = self.view.clone();
        let done = self.cx.update(|app| {
            view.update(app, |view, cx| {
                cx.notify();
                change(view)
            })
        });
        self.frame();
        done
    }

    fn frame(&mut self) {
        self.cx.run_until_parked();
        snapshot::settle(&mut self.cx, self.handle, &self.view).expect("cards");
        snapshot::render_frame(&mut self.cx, self.handle).expect("frame");
    }

    fn press(&mut self, keys: &str) -> (usize, (usize, usize)) {
        for key in keys.split(' ') {
            self.cx
                .update_window(self.handle, |_, window, cx| window.press(key, cx))
                .expect("window");
            self.frame();
        }
        self.at()
    }

    /// The selected screen, and the steps back and forward.
    fn at(&mut self) -> (usize, (usize, usize)) {
        self.change(|view| (view.selected_screen, view.travel.steps()))
    }

    fn send(&mut self, event: PlatformInput) {
        self.cx
            .update_window(self.handle, |_, window, cx| {
                window.dispatch_event(event, cx);
            })
            .expect("window");
        self.frame();
    }

    /// Clicks the middle of the chosen link.
    fn click(&mut self, modifiers: Modifiers) -> (usize, (usize, usize)) {
        let sides = self.change(|view| view.link_sides()).expect("a link");
        self.click_at(sides, modifiers)
    }

    fn click_at(
        &mut self,
        [left, top, right, bottom]: [f32; 4],
        modifiers: Modifiers,
    ) -> (usize, (usize, usize)) {
        let position = point(px((left + right) / 2.0), px((top + bottom) / 2.0));
        let button = MouseButton::Left;
        self.send(PlatformInput::MouseMove(MouseMoveEvent {
            position,
            ..Default::default()
        }));
        self.send(PlatformInput::MouseDown(MouseDownEvent {
            button,
            position,
            modifiers,
            click_count: 1,
            ..Default::default()
        }));
        self.send(PlatformInput::MouseUp(MouseUpEvent {
            button,
            position,
            modifiers,
            click_count: 1,
        }));
        self.at()
    }

    /// Where each element with an ID like this is.
    fn places(&mut self, id: &str) -> Vec<[f32; 4]> {
        self.cx
            .update_window(self.handle, |_, window, cx| {
                window.render_frame(cx);
                let found = window.elements().into_iter().filter(|element| {
                    let last = element.path().last().map(ToString::to_string);
                    last.is_some_and(|last| last.starts_with(id))
                });
                let sides = |b: gpui_kit::Bounds<gpui_kit::Pixels>| {
                    [b.left(), b.top(), b.right(), b.bottom()].map(f32::from)
                };
                found.map(|element| sides(element.bounds())).collect()
            })
            .expect("window")
    }

    fn label(&mut self) -> String {
        self.change(|view| {
            let link = view.shown_link().expect("a link");
            view.destination_label(&link)
        })
    }
}

#[test]
fn the_keyboard_follows_links_and_comes_back() {
    for full in [false, true] {
        let mut desk = Desk::open(full);
        desk.press("l");
        assert_eq!(desk.label(), "/orders · Discovered");
        let camera = desk.change(|view| (view.pan_x, view.pan_y, view.zoom));
        assert_eq!(desk.press("enter"), (1, (1, 0)));
        assert_eq!(desk.press("l enter"), (2, (2, 0)));
        assert_eq!(desk.press("backspace backspace"), (0, (0, 2)));
        assert_eq!(desk.label(), "/orders · Discovered");
        let back = desk.change(|view| (view.pan_x, view.pan_y, view.zoom));
        assert_eq!(back, camera);
        assert_eq!(desk.change(|view| view.full_1x_detail), full);
        assert_eq!(desk.press("shift-backspace"), (1, (1, 1)));
        assert_eq!(desk.press("shift-l enter"), (0, (2, 0)));
    }
}

#[test]
fn a_click_on_a_link_goes_and_one_that_inspects_does_not() {
    let alt = Modifiers {
        alt: true,
        ..Default::default()
    };
    for full in [false, true] {
        let mut desk = Desk::open(full);
        desk.press("l");
        assert_eq!(desk.click(alt), (0, (0, 0)), "1:1 {full}");
        desk.change(|view| view.travel.switch_click());
        assert_eq!(desk.click(Modifiers::default()), (0, (0, 0)));
        desk.change(|view| view.travel.switch_click());
        assert_eq!(desk.click(Modifiers::default()), (1, (1, 0)), "1:1 {full}");
        assert_eq!(desk.press("backspace"), (0, (0, 1)));
        for label in [
            "External, not opened · https://example.com/",
            "Unresolved, no screen · /orders/7",
            "Stays on this screen",
        ] {
            desk.press("l");
            assert_eq!(desk.label(), label);
            assert_eq!(desk.press("enter"), (0, (0, 1)));
        }
    }
}

/// The first link of the page is in front of a later box, and the picture is marked as one of a
/// missing page at a made-up address.
#[test]
fn a_marked_card_gives_a_click_to_the_box_in_front() {
    let mut model: Value = serde_json::from_str(&app()).expect("a model");
    model["mockValues"] = json!([{"expression": "execution.url", "value": "/mock",
        "provenance": "mock: dui made up the value in /mock"}]);
    // In the form that `dui` writes it.
    let note = Diagnostic {
        code: "page-not-found".to_owned(),
        message: "The server answered with status 404.".to_owned(),
        location: None,
    };
    model["diagnostics"] = serde_json::to_value([note]).expect("a note");
    let rows = &mut model["components"][0]["root"]["children"];
    let height = rows[0]["style"][0].clone();
    let with = |property: &str, value: Value| {
        let mut style = height.clone();
        style["property"] = property.into();
        style["value"] = value;
        style
    };
    let mut cover = rows[0].clone();
    cover["id"] = "cover".into();
    cover["tag"] = "div".into();
    cover["props"] = json!({});
    let relative = with("position", json!({"kind": "keyword", "value": "relative"}));
    let up = json!({"kind": "length", "value": -60, "unit": "px"});
    let front = with("zIndex", json!({"kind": "number", "value": 40}));
    let link = rows[0]["style"].as_array_mut().expect("styles");
    link.extend([relative.clone(), front]);
    let covering = cover["style"].as_array_mut().expect("styles");
    covering.extend([relative, with("marginTop", up)]);
    rows.as_array_mut().expect("rows").insert(1, cover);
    for full in [false, true] {
        let mut desk = Desk::of(&model.to_string(), full, (1440, 920));
        let said = desk.cx.update_window(desk.handle, |_, window, _| {
            let all = texts(window).into_iter();
            all.map(|text| text.text().to_string()).collect::<Vec<_>>()
        });
        let said = said.expect("window");
        let dir = desk._home.path().join("run");
        let refused = read_screen(&load_run_model(Some(&dir)), "route:/", "/").err();
        let refused = refused.map(|reason| reason.to_string());
        let badge = "Mock data · Not found";
        assert!(
            said.iter().any(|one| one.starts_with(badge)),
            "{refused:?} {said:?}"
        );
        desk.press("l");
        assert_eq!(desk.label(), "/orders · Discovered");
        assert_eq!(desk.click(Modifiers::default()), (1, (1, 0)), "1:1 {full}");
    }
}

#[test]
fn a_link_to_a_screen_out_of_view_moves_the_map_there_and_back() {
    let mut desk = Desk::open(false);
    desk.change(DuiDesktopView::zoom_one_to_one);
    desk.press("l");
    let before = desk.change(|view| (view.pan_x, view.pan_y));
    desk.press("enter");
    let (after, sides) = desk.change(|view| ((view.pan_x, view.pan_y), view.card_sides(1)));
    assert_ne!(after, before);
    let [left, top, ..] = sides.expect("the card");
    assert!((0.0..1440.0).contains(&left) && (0.0..920.0).contains(&top));
    desk.press("backspace");
    assert_eq!(desk.change(|view| (view.pan_x, view.pan_y)), before);
}

#[test]
fn a_text_field_keeps_the_keys_for_links() {
    let mut desk = Desk::open(false);
    desk.press("l");
    let input = desk.change(|view| view.comment_input.clone());
    desk.cx
        .update_window(desk.handle, |_, window, cx| {
            input.update(cx, |input, cx| input.focus(window, cx));
        })
        .expect("window");
    desk.frame();
    assert_eq!(desk.press("shift-l enter backspace"), (0, (0, 0)));
    assert_eq!(desk.label(), "/orders · Discovered");
}

#[test]
fn the_map_still_moves_with_the_wheel_over_the_selected_screen() {
    let mut desk = Desk::open(false);
    desk.press("l");
    let [left, top, ..] = desk.change(|view| view.link_sides()).expect("a link");
    let before = desk.change(|view| view.pan_x);
    desk.send(PlatformInput::Scroll(ScrollEvent {
        position: point(px(left + 1.0), px(top + 1.0)),
        delta: gpui_kit::ScrollDelta::Pixels(point(px(30.0), px(0.0))),
        ..Default::default()
    }));
    assert_eq!(desk.change(|view| view.pan_x), before + 30.0);
}

#[test]
fn the_bar_with_the_destination_fits_beside_the_panels() {
    for full in [false, true] {
        let mut desk = Desk::open(full);
        desk.press("l enter l enter backspace l");
        let [left, _, right, _] = desk.places(BAR)[0];
        assert!(left > 52.0 && right < 1440.0 - 332.0, "{left} {right}");
    }
}

#[test]
fn a_narrow_window_shows_the_move_and_the_way_back() {
    let mut desk = Desk::sized(false, (390, 844));
    assert_eq!(desk.places("desktop-inspector").len(), 1);
    // The first line of the panel leads to the orders.
    let line = desk.places("insp-link-")[0];
    desk.click_at(line, Modifiers::default());
    assert_eq!(desk.at(), (1, (1, 0)));
    assert!(desk.places("desktop-inspector").is_empty());
    let [bar, back] = [BAR, "link-back"].map(|id| desk.places(id)[0]);
    assert!(
        bar[0] >= 52.0 && bar[2] <= 390.0 && bar[3] <= 844.0,
        "{bar:?}"
    );
    let zoom = desk.places("zoom-1x")[0];
    assert!(zoom[3] <= bar[1], "{zoom:?} {bar:?}");
    let card = desk.change(|view| view.card_sides(1)).expect("the card");
    assert!(card[0] >= 52.0 && card[2] <= 390.0, "{card:?}");
    assert!(card[2] - card[0] >= 120.0, "{card:?}");

    desk.click_at(back, Modifiers::default());
    assert_eq!(desk.at(), (0, (0, 1)));
    assert!(desk.places("desktop-inspector").is_empty());
    // A link on the uncovered card can be followed, and one that is inspected opens the panel.
    assert_eq!(desk.click(Modifiers::default()), (1, (1, 0)));
    assert_eq!(desk.press("backspace"), (0, (0, 1)));
    desk.click(Modifiers::alt());
    assert_eq!(desk.at(), (0, (0, 1)));
    assert_eq!(desk.places("desktop-inspector").len(), 1);
}

#[test]
fn a_tap_beside_the_links_of_a_narrow_window_opens_the_panel() {
    let mut desk = Desk::sized(false, (390, 844));
    let line = desk.places("insp-link-")[0];
    desk.click_at(line, Modifiers::default());
    let back = desk.places("link-back")[0];
    desk.click_at(back, Modifiers::default());
    assert!(desk.places("desktop-inspector").is_empty());
    // A touch screen has no Alt key.
    let card = desk.change(|view| view.card_sides(0)).expect("the card");
    let bottom = card[3].min(desk.places(BAR)[0][1]);
    desk.click_at(
        [card[0], bottom - 20.0, card[2], bottom],
        Modifiers::default(),
    );
    assert_eq!(desk.at(), (0, (0, 1)));
    assert!(desk.change(|view| view.chosen_link().is_none()));
    assert_eq!(desk.places("desktop-inspector").len(), 1);
}

/// The example with a tall part between the first link of its first page and the others.
fn tall_app() -> String {
    let mut model: Value = serde_json::from_str(&app()).expect("a model");
    let root = &mut model["components"][0]["root"];
    let location = root["location"].clone();
    let tall = json!({"kind": "element", "id": "tall", "tag": "div", "location": location,
        "children": [], "style": [{"property": "height",
            "value": {"kind": "length", "value": 700, "unit": "px"},
            "from": {"syntax": "stylesheet", "text": "css", "location": location}}]});
    let children = root["children"].as_array_mut().expect("children");
    children.insert(1, tall);
    model.to_string()
}

/// The run of the example, as a server that is followed names it.
fn followed() -> Live {
    Live::new(ProjectEntry {
        key: "run".into(),
        name: "app".into(),
        branch: None,
        version: Some("run".into()),
        archive: "expanded-model.json".into(),
        source_inputs: None,
        diff: None,
        comments: None,
        writable_comments: false,
        follows_server: true,
        cannot_follow: None,
        built_execution: false,
        glyph_fonts: false,
    })
}

/// What `dui expand` writes for a replay names no other screen than its own. The map has them.
#[test]
fn a_picture_of_one_screen_leads_to_the_screens_of_the_map() {
    let to = json!({"kind": "screen", "screen": "route:/settings"});
    let mut desk = Desk::open(false);
    let home = tempfile::tempdir().expect("folder");
    fs::write(home.path().join("expanded-model.json"), replayed(&to)).expect("model");
    let picture = LivePicture {
        screen: "route:/".into(),
        number: 1,
        picture: Ok(load_run_model(Some(home.path()))),
        times: json!({}),
    };
    let view = desk.view.clone();
    desk.cx
        .update_window(desk.handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.live = Some(followed());
                view.draw_live(picture, || 0.0, window, cx);
            });
        })
        .expect("window");
    desk.press("l l l");
    assert_eq!(desk.label(), "/settings · Observed");
    assert_eq!(desk.press("enter"), (2, (1, 0)));
    assert_eq!(desk.press("backspace"), (0, (0, 1)));
}

#[test]
fn a_notice_on_the_card_leaves_the_chosen_link_in_sight() {
    let mut desk = Desk::of(&tall_app(), false, (1440, 920));
    let news = LiveNews {
        screen: "route:/".into(),
        condition: LiveCondition::Computing,
        awaited: false,
        place: None,
    };
    let view = desk.view.clone();
    desk.cx.update(|app| {
        view.update(app, |view, cx| {
            view.live = Some(followed());
            view.hear_live(vec![news], cx);
        });
    });
    desk.frame();
    for low in [false, true] {
        desk.press("l");
        assert_eq!(desk.change(|view| view.link_is_low()), low);
        let link = desk.change(|view| view.link_sides()).expect("a link");
        let notice = desk.places("live-notice")[0];
        let card = desk.change(|view| view.card_sides(0)).expect("the card");
        let middle = (card[1] + card[3]) / 2.0;
        let (above, below) = if low { (notice, link) } else { (link, notice) };
        assert!(
            above[3] <= middle && middle <= below[1],
            "{above:?} {below:?} {card:?}"
        );
    }
}

#[test]
fn a_notice_stands_below_a_page_whose_only_content_is_at_its_top() {
    // The window, and the width of the page in it.
    for (size, width) in [((1440, 920), 1440), ((390, 844), 390)] {
        for lines in [1, 9] {
            let mut desk = Desk::sized(false, size);
            let reason: Vec<String> = (1..=lines).map(|line| format!("reason {line}")).collect();
            let news = LiveNews {
                screen: "route:/".into(),
                condition: LiveCondition::Failed(reason.join("\n")),
                awaited: false,
                place: None,
            };
            desk.change(|view| {
                view.selected_width = width;
                // In detail, a notice stands at the bottom without this rule.
                view.view_mode = ViewMode::Overview;
            });
            desk.change(|view| {
                view.auto_fit = false;
                (view.zoom, view.pan_x, view.pan_y) = (view.zoom.max(0.4), 60.0, 60.0);
            });
            let view = desk.view.clone();
            desk.cx.update(|app| {
                view.update(app, |view, cx| {
                    view.live = Some(followed());
                    view.hear_live(vec![news], cx);
                });
            });
            desk.frame();
            let notice = desk.places("live-notice")[0];
            let card = desk.change(|view| view.card_sides(0)).expect("the card");
            let below = card[3] - notice[3];
            assert!((0.0..60.0).contains(&below), "{notice:?} {card:?}");
            assert!(notice[1] > card[1] + 60.0, "{notice:?} {card:?}");
        }
    }
}

#[test]
fn the_panel_lists_each_link_that_the_bar_counts() {
    let mut desk = Desk::open(false);
    let count = desk.change(|view| view.links_on_page().len());
    assert_eq!(count, 4);
    assert_eq!(desk.places("insp-link-").len(), count);
    // No element of the page has the link that only the run knows.
    assert_eq!(desk.places("insp-edge-").len(), 1);
    desk.press("l enter");
    // The run's link to the settings is on this page.
    assert_eq!(desk.places("insp-link-").len(), 2);
    assert!(desk.places("insp-edge-").is_empty());
}

#[test]
fn a_step_that_left_the_screen_is_followed_as_an_observed_link() {
    let screen = json!({"kind": "screen", "screen": "route:/settings"});
    let mut desk = Desk::of(&departed(&screen), false, (1440, 920));
    desk.press("l l l");
    assert_eq!(desk.label(), "/settings · Observed");
    assert_eq!(desk.press("enter"), (2, (1, 0)));
}

#[test]
fn a_saved_run_shows_where_a_replay_left_a_screen() {
    // The runs of these tests have their first screen at `/`.
    let model = SAVED.replace("/demo", "/");
    let desk = |inputs: Option<Value>| {
        let home = tempfile::tempdir().expect("example folder");
        if let Some(inputs) = inputs {
            let dir = home.path().join("run");
            fs::create_dir_all(&dir).expect("run folder");
            fs::write(dir.join("source-inputs.json"), inputs.to_string()).expect("inputs");
        }
        let mut desk = Desk::saved(home, &model, false, (1440, 920));
        let links = desk.change(|view| {
            let links = view.links_on_page().to_vec();
            let links = links.iter().filter_map(|id| view.leads_to(id));
            let labels = links.map(|link| view.destination_label(&link));
            labels.collect::<Vec<_>>()
        });
        let said = desk
            .cx
            .update_window(desk.handle, |_, window, _| {
                let all = texts(window).into_iter();
                all.map(|text| text.text().to_string()).collect::<Vec<_>>()
            })
            .expect("window");
        let observed = links.iter().filter(|one| *one == "/orders · Observed");
        let line = "/orders · Observed · replay ran in state: default";
        assert!(said.iter().any(|one| one == line), "{said:?}");
        observed.count()
    };
    assert_eq!(desk(None), 1);
    // The state was renamed after the run, so the picture is of no state that a replay left.
    let renamed = json!({"defaultState": "visitor", "states": {"visitor": {"slots": {}}}});
    assert_eq!(desk(Some(renamed)), 0);
}

#[test]
fn a_redirect_names_the_route_and_opens_the_target() {
    for size in [(1440, 920), (390, 844)] {
        let mut desk = Desk::of(&super::viewer_links_tests::redirected(), false, size);
        desk.press("l");
        assert_eq!(
            desk.change(|view| view.chosen_link().and_then(|link| link.address_note()))
                .as_deref(),
            Some("Redirect: /old → /orders")
        );
        assert_eq!(desk.press("enter"), (1, (1, 0)));
    }
}

#[test]
fn stepping_skips_links_before_the_page_but_reaches_links_below_the_fold() {
    for size in [(1440, 920), (390, 844)] {
        let mut desk = Desk::of(&super::viewer_links_tests::outside_links(), false, size);
        for (keys, expected) in [
            ("l", "a-home:2"),
            ("l", "a-home:3"),
            ("l", "a-home:2"),
            ("shift-l", "a-home:3"),
        ] {
            desk.press(keys);
            assert_eq!(
                desk.change(|view| view.chosen_link().map(|link| link.element))
                    .as_deref(),
                Some(expected)
            );
        }
    }
}
