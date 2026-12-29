//! Following the links of a screen in the desktop window, with the events that a person makes.
use super::{DuiDesktopView, link_bar::BAR, viewer_links_tests::app};
use crate::{
    options::{LaunchOptions, ViewMode},
    snapshot,
    store::{EdgeItem, RunItem, ScreenItem},
};
use gpui_kit::{
    AnyWindowHandle, Entity, HeadlessAppContext, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PlatformInput, ScrollEvent, point, px,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use std::fs;
use tempfile::TempDir;

struct Desk {
    cx: HeadlessAppContext,
    handle: AnyWindowHandle,
    view: Entity<DuiDesktopView>,
    _home: TempDir,
}

fn run(home: &TempDir) -> RunItem {
    let dir = home.path().join("run");
    fs::create_dir_all(&dir).expect("run folder");
    fs::write(dir.join("expanded-model.json"), app()).expect("model");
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
        let home = tempfile::tempdir().expect("example folder");
        let mut cx = snapshot::undrawn_app();
        let opts = LaunchOptions {
            dui_home: home.path().join("nothing"),
            viewport_width: 1440,
            viewport_height: 920,
            ..LaunchOptions::default()
        };
        let (handle, view) = snapshot::open_offscreen(&mut cx, opts).expect("window");
        let runs = vec![run(&home)];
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
        self.cx
            .update_window(self.handle, |_, window, cx| {
                window.render_frame(cx);
                window.render_frame(cx);
            })
            .expect("frame");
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
        let [left, top, right, bottom] = sides;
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
        assert_eq!(desk.label(), "Discovered · /orders");
        let camera = desk.change(|view| (view.pan_x, view.pan_y, view.zoom));
        assert_eq!(desk.press("enter"), (1, (1, 0)));
        assert_eq!(desk.press("l enter"), (2, (2, 0)));
        assert_eq!(desk.press("backspace backspace"), (0, (0, 2)));
        assert_eq!(desk.label(), "Discovered · /orders");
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
    assert_eq!(desk.label(), "Discovered · /orders");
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
        let [left, right] = desk
            .cx
            .update_window(desk.handle, |_, window, cx| {
                window.render_frame(cx);
                let bar = window.elements().into_iter();
                let bar = bar.filter(|e| e.path().last() == Some(&BAR.into()));
                let bounds = bar.map(|e| e.bounds()).next().expect("the bar");
                [bounds.left(), bounds.right()].map(f32::from)
            })
            .expect("window");
        assert!(left > 52.0 && right < 1440.0 - 332.0, "{left} {right}");
    }
}
