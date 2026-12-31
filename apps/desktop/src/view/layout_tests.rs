//! What every view must keep in a wide and in a phone window: controls and text inside their
//! panel, no two cards or buttons on each other, and an ID of its own for every label.
use super::{CanvasDiffVisualMode, DuiDesktopView};
use crate::{
    i18n::UiLang,
    options::{LaunchOptions, ViewMode},
    snapshot,
    store::{CellItem, CommentItem, EdgeItem, RunItem, ScreenItem},
};
use gpui_kit::{
    AnyWindowHandle, Bounds, ElementId, Entity, HeadlessAppContext, Pixels, Role, Window,
    base::test_support::texts,
    test::{ElementSnapshot, TestQueryExt, TestWindowExt},
};
use serde_json::json;
use std::{fs, path::Path};
use tempfile::TempDir;

const DESKTOP: (u32, u32) = (1440, 920);
const PHONE: (u32, u32) = (390, 844);
/// The sizes every view is checked at, those between the two included.
const SIZES: [(u32, u32); 5] = [DESKTOP, (1100, 760), (900, 700), (720, 900), PHONE];
const LANGUAGES: [UiLang; 3] = [UiLang::En, UiLang::Ko, UiLang::ZhCn];
/// Panels whose content scrolls up and down, so only its sides are bounded.
const SCROLLING: [&str; 5] = [
    "desktop-inspector",
    "map-options-dialog",
    "work-picker-dialog",
    "work-picker-scroll",
    "desktop-diff-scroll",
];
const PATHS: [&str; 9] = [
    "/",
    "/collection.html",
    "/collection.html#overlay:driver-handoff",
    "/drivers.html",
    "/history.html",
    "/reports/monthly/deliveries-by-region-and-driver.html",
    "/routes.html",
    "/samples.html",
    "/settings.html",
];

struct Stage {
    cx: HeadlessAppContext,
    handle: AnyWindowHandle,
    view: Entity<DuiDesktopView>,
    size: (u32, u32),
    _home: TempDir,
}

fn cell(home: &Path, path: &str, width: u32, blob: &str) -> CellItem {
    let verified = path != "/drivers.html";
    CellItem {
        id: format!("{path}-{width}-{blob}"),
        state_id: "start".into(),
        width_px: width,
        locale: None,
        status_kind: if verified { "verified" } else { "unverified" }.into(),
        reason: (!verified).then(|| "http-error".into()),
        screen_evidence: Some(json!({
            "screenStatus": "unverified",
            "observedPath": path,
            "routeMatches": true,
            "documentStatus": 200,
            "selectorSource": "project",
            "selector": "main[data-ready]",
            "selectorMatched": true,
            "selectorVisible": true,
            "canonicalPath": path,
            "canonicalMatches": true,
            "settled": false,
            "heading": "Pickup board",
        })),
        observed_path: Some("/elsewhere.html".into()),
        http_errors: vec!["HTTP 404 /favicon.ico".into(), "HTTP 500 /api".into()],
        blob_id: Some(blob.into()),
        blob_path: Some(home.join(format!("{blob}.png"))),
        image_width: Some(width),
        image_height: Some(800),
    }
}

fn run(home: &Path, id: &str, blob: &str, paths: &[&str]) -> RunItem {
    let screens = paths.iter().map(|path| ScreenItem {
        id: (*path).into(),
        path: (*path).into(),
        native_source: None,
        // Only the first two screens differ between the runs.
        cells: [375, 768, 1280]
            .map(|width| {
                let same = PATHS[2..].contains(path);
                cell(home, path, width, if same { "same" } else { blob })
            })
            .into(),
        outgoing: (*path == "/")
            .then(|| {
                PATHS[1..6].iter().map(|to| EdgeItem {
                    from_path: "/".into(),
                    to_path: (*to).into(),
                    source: "verified".into(),
                })
            })
            .into_iter()
            .flatten()
            .collect(),
    });
    let run_dir = home.join(id);
    fs::create_dir_all(&run_dir).expect("run folder");
    let element = |idx: i32, text: &str| {
        json!({
            "id": format!("section-with-a-long-name-of-its-own#{idx}"),
            "tag": "p",
            "text": text,
            "rect": {"x": 16, "y": 40 * idx, "width": 440, "height": 32},
            "style": {"color": "red", "display": "block", "fontSize": "24px"},
            "attributes": {"role": "note", "title": "Pickup"},
            "boxModel": {
                "margin": {"top": 8, "right": 0, "bottom": 12, "left": 0},
                "padding": {"top": 4, "right": 8, "bottom": 4, "left": 8},
                "gap": "8px",
                "borderRadius": "4px",
            },
        })
    };
    let tree: Vec<_> = (0..14).map(|idx| element(idx, blob)).collect();
    let cells = [375, 768, 1280]
        .map(|width| json!({"path": "/", "width": width, "observation": {"renderTree": tree}}));
    let report = json!({"path": "/", "cells": cells}).to_string();
    fs::write(run_dir.join("report.json"), report).expect("report");
    RunItem {
        id: format!("run-{id}"),
        project_id: "dispatch".into(),
        project_name: "dispatch-operations".into(),
        branch: Some("feature/pickup-board".into()),
        project_path: None,
        run_dir: Some(run_dir),
        created_at_ms: 1,
        screens: screens.collect(),
    }
}

fn comment(idx: usize) -> CommentItem {
    CommentItem {
        id: format!("c{idx}"),
        project_id: "dispatch".into(),
        run_id: "run-new111".into(),
        author: "reviewer".into(),
        body: "This link could sit in the ticket.".into(),
        status: "open".into(),
        screen_path: Some("/".into()),
        screen_id: None,
        target_label: "/ -> /reports/monthly/deliveries-by-region-and-driver.html".into(),
        created_at_ms: 1,
        updated_at_ms: 1,
    }
}

impl Stage {
    fn open(size: (u32, u32)) -> Self {
        let home = tempfile::tempdir().expect("example folder");
        for (blob, shade) in [("same", 200), ("before", 90), ("after", 160)] {
            let picture = image::GrayImage::from_pixel(60, 40, image::Luma([shade]));
            let picture = image::DynamicImage::from(picture);
            let file = home.path().join(format!("{blob}.png"));
            picture.save(file).expect("example picture");
        }
        let mut cx = snapshot::undrawn_app();
        let opts = LaunchOptions {
            dui_home: home.path().join("nothing"),
            viewport_width: size.0,
            viewport_height: size.1,
            ..LaunchOptions::default()
        };
        let (handle, view) = snapshot::open_offscreen(&mut cx, opts).expect("window");
        let runs = vec![
            run(home.path(), "new111", "after", &PATHS),
            run(home.path(), "old222", "before", &PATHS[..7]),
            run(home.path(), "old333", "same", &PATHS),
        ];
        let mut stage = Self {
            cx,
            handle,
            view,
            size,
            _home: home,
        };
        stage.change(|view| {
            view.workspace.runs = runs;
            view.workspace.comments = (0..3).map(comment).collect();
            view.compare_run = Some(1);
            view.selected_width = 1280;
            view.ensure_render_trees();
            view.fit_map();
        });
        stage
    }

    fn change(&mut self, change: impl FnOnce(&mut DuiDesktopView)) {
        let view = self.view.clone();
        self.cx.update(|app| {
            view.update(app, |view, cx| {
                change(view);
                cx.notify();
            });
        });
    }

    fn frame<R>(&mut self, look: impl FnOnce(&mut Window) -> R) -> R {
        let handle = self.handle;
        snapshot::settle(&mut self.cx, handle, &self.view).expect("cards");
        self.cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                look(window)
            })
            .expect("frame")
    }

    /// The names of the elements on show, the controls the tests look for among them.
    fn names(&mut self) -> Vec<String> {
        self.frame(|window| window.elements().iter().map(name).collect())
    }

    /// Draws the view and says what is wrong with it.
    fn check(&mut self, scene: &str) -> Vec<String> {
        let (width, height) = self.size;
        let mut wrong = self.frame(|window| problems(window, width as f32, height as f32));
        for problem in &mut wrong {
            *problem = format!("{scene} at {width}×{height}: {problem}");
        }
        wrong
    }
}

fn name(element: &ElementSnapshot) -> String {
    element.path().last().map_or_else(String::new, id_name)
}

fn id_name(id: &ElementId) -> String {
    match id {
        ElementId::Name(name) => name.to_string(),
        other => format!("{other:?}"),
    }
}

fn say(element: &ElementSnapshot) -> String {
    let text = element.value().or(element.label()).unwrap_or_default();
    format!("{} {text:?} {:?}", name(element), element.bounds())
}

fn sides(bounds: Bounds<Pixels>) -> [f32; 4] {
    let end = bounds.bottom_right();
    [bounds.origin.x, bounds.origin.y, end.x, end.y].map(f32::from)
}

/// How far `inner` stands out of `outer` to the sides, and up or down.
fn overhang(inner: [f32; 4], outer: [f32; 4]) -> (f32, f32) {
    let over = |axis: usize| (outer[axis] - inner[axis]).max(inner[axis + 2] - outer[axis + 2]);
    (over(0), over(1))
}

fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] - 0.5 && b[0] < a[2] - 0.5 && a[1] < b[3] - 0.5 && b[1] < a[3] - 0.5
}

fn problems(window: &Window, width: f32, height: f32) -> Vec<String> {
    let elements = window.elements();
    let mut wrong = Vec::new();
    // The nearest known element around another one.
    let holder = |inner: &ElementSnapshot| {
        elements
            .iter()
            .filter(|outer| {
                outer.path().len() < inner.path().len() && inner.path().starts_with(outer.path())
            })
            .max_by_key(|outer| outer.path().len())
    };
    for element in &elements {
        let place = sides(element.bounds());
        let around = holder(element);
        let bounds = around.map_or([0.0, 0.0, width, height], |outer| sides(outer.bounds()));
        let scrolls = element
            .path()
            .iter()
            .any(|id| SCROLLING.contains(&id_name(id).as_str()));
        // A sign alone on its button stands in the middle.
        let in_a_square = bounds[2] - bounds[0] < 32.0
            && element.role().is_none()
            && name(element) != "card-picture";
        let aside = (place[0] - bounds[0]) - (bounds[2] - place[2]);
        if in_a_square && aside.abs() > 1.5 {
            wrong.push(format!("{} is off the middle", say(element)));
        }
        // A dialog leaves the window's edge free.
        let dialog = name(element).ends_with("-dialog");
        if dialog && overhang(place, [8.0, 8.0, width - 8.0, height - 8.0]).0 > 0.0 {
            wrong.push(format!("{} touches the window's edge", say(element)));
        }
        let (sideways, down) = overhang(place, bounds);
        if sideways > 0.5 || (down > 0.5 && !scrolls) {
            let around = around.map_or_else(|| "the window".to_owned(), say);
            wrong.push(format!("{} stands out of {around}", say(element)));
        }
    }
    let is_card = |e: &&ElementSnapshot| name(e).starts_with("map-card-");
    let is_button = |e: &&ElementSnapshot| e.role() == Some(Role::Button);
    let cards: Vec<_> = elements.iter().filter(is_card).collect();
    let buttons: Vec<_> = elements.iter().filter(is_button).collect();
    for group in [cards, buttons] {
        for (idx, a) in group.iter().enumerate() {
            for b in &group[idx + 1..] {
                let together = holder(a).map(|h| h.path()) == holder(b).map(|h| h.path());
                if together && overlap(sides(a.bounds()), sides(b.bounds())) {
                    wrong.push(format!("{} lies on {}", say(a), say(b)));
                }
            }
        }
    }
    // Of labels with one ID only the last is known, so the others are texts without a label.
    let labels: Vec<_> = elements
        .iter()
        .filter(|e| e.role() == Some(Role::Label))
        .map(|e| (e.value().unwrap_or_default().to_owned(), e.bounds()))
        .collect();
    for text in texts(window) {
        let known = labels
            .iter()
            .any(|(value, bounds)| value == text.text() && *bounds == text.bounds());
        if !known {
            wrong.push(format!(
                "{:?} shares its ID with another label",
                text.text()
            ));
        }
    }
    wrong
}

type Scene = (&'static str, fn(&mut DuiDesktopView));

const SCENES: [Scene; 12] = [
    ("overview", |_| {}),
    ("overview of captures", |v| v.show_capture_evidence = true),
    ("comparison", |v| v.toggle_canvas_diff(1)),
    ("comparison of pixels", |v| {
        v.toggle_canvas_diff(1);
        v.show_diff_as(CanvasDiffVisualMode::Overlay);
    }),
    ("open rail", |v| v.rail_collapsed = false),
    ("map options", |v| v.options_open = true),
    ("map options in a comparison", |v| {
        v.toggle_canvas_diff(1);
        v.options_open = true;
    }),
    ("run picker", |v| v.picker_open = true),
    ("inspector", |v| v.view_mode = ViewMode::Detail),
    ("inspector in a comparison", |v| {
        v.view_mode = ViewMode::Detail;
        v.toggle_canvas_diff(1);
    }),
    ("1:1 preview", |v| {
        v.view_mode = ViewMode::Detail;
        v.full_1x_detail = true;
    }),
    ("run comparison", |v| v.open_diff()),
];

/// Every view at one size, in every language.
fn check_views(size: (u32, u32)) {
    let mut wrong = Vec::new();
    for lang in LANGUAGES {
        for (name, scene) in SCENES {
            let mut stage = Stage::open(size);
            stage.frame(|_| ());
            stage.change(|view| {
                view.lang = lang;
                scene(view);
                view.fit_map();
            });
            wrong.extend(stage.check(&format!("{name} ({lang:?})")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn views_keep_everything_in_place_on_a_desktop() {
    check_views(DESKTOP);
}

#[test]
fn views_keep_everything_in_place_on_a_phone() {
    check_views(PHONE);
}

#[test]
fn views_keep_everything_in_place_in_a_smaller_desktop_window() {
    check_views(SIZES[1]);
}

#[test]
fn views_keep_everything_in_place_on_a_tablet() {
    check_views(SIZES[2]);
}

#[test]
fn views_keep_everything_in_place_at_the_least_width_that_is_not_a_phone() {
    check_views(SIZES[3]);
}

#[test]
fn what_the_title_bar_leaves_out_is_in_the_map_options() {
    const CONTROLS: [&str; 7] = [
        "canvas-diff-toggle-btn",
        "canvas-diff-cycle-run",
        "canvas-diff-changed-only-btn",
        "canvas-diff-mode-render",
        "canvas-diff-mode-before",
        "canvas-diff-mode-overlay",
        "capture-evidence-toggle",
    ];
    for size in SIZES {
        let mut stage = Stage::open(size);
        stage.change(|view| view.toggle_canvas_diff(1));
        let bar = stage.names();
        for control in ["titlebar-options-btn", "titlebar-workspace-btn"] {
            assert!(
                bar.iter().any(|name| name == control),
                "{control} at {size:?}"
            );
        }
        stage.change(DuiDesktopView::toggle_options);
        let with_options = stage.names();
        for control in CONTROLS {
            let count = with_options.iter().filter(|name| *name == control).count();
            assert_eq!(count, 1, "{control} at {size:?}");
        }
        assert!(with_options.iter().any(|name| name == "opt-width-375"));
    }
}

#[test]
fn cards_stay_apart_while_the_map_zooms() {
    for size in [DESKTOP, PHONE] {
        let mut stage = Stage::open(size);
        for factor in [0.5, 0.5, 4.0, 1.5, 1.5, 1.5] {
            stage.change(|view| view.adjust_zoom(factor));
            let wrong = stage.check("zoomed map");
            let on_each_other: Vec<_> = wrong.iter().filter(|w| w.contains("lies on")).collect();
            assert!(on_each_other.is_empty(), "{on_each_other:?}");
        }
    }
}
