use super::{DuiDesktopView, preparing};
use crate::{
    model_card::{self, BegunCard, CardModel},
    options::LaunchOptions,
    snapshot,
    store::{RunItem, ScreenItem},
};
use gpui_kit::{
    AnyWindowHandle, Entity, HeadlessAppContext, base::test_support::texts,
    test::TestWindowExt as _,
};
use serde_json::{Value, json};
use std::{cell::Cell, fs, path::Path, time::Duration};

const NAMES: [&str; 3] = ["Cart", "Home", "Orders"];

fn model(words: &str) -> Value {
    let at = json!({"file": "src/App.tsx", "line": 1, "column": 1, "start": 0, "end": 1});
    let screen = |name: &&str| {
        json!({
            "id": format!("screen-{name}"), "name": name, "route": format!("/{name}"),
            "component": name, "origin": "syntax", "location": at,
        })
    };
    let component = |name: &&str| {
        json!({"id": name, "name": name, "location": at, "root": {
            "kind": "element", "id": format!("{name}-root"), "tag": "p", "style": [],
            "location": at, "children": [{
                "kind": "text", "id": format!("{name}-words"), "location": at,
                "parts": [{"kind": "literal", "value": format!("{name} {words}")}],
            }],
        }})
    };
    json!({
        "schemaVersion": 1,
        "extractor": {"name": "test", "version": "0"},
        "files": [{"path": "src/App.tsx", "language": "typescript", "sha256": "0".repeat(64)}],
        "screens": NAMES.iter().map(screen).collect::<Vec<_>>(),
        "components": NAMES.iter().map(component).collect::<Vec<_>>(),
    })
}

fn run(dir: &Path) -> RunItem {
    let screen = |name: &&str| ScreenItem {
        id: format!("screen-{name}"),
        path: format!("/{name}"),
        native_source: None,
        cells: Vec::new(),
        outgoing: Vec::new(),
    };
    RunItem {
        id: "run-1".into(),
        project_id: "shop".into(),
        project_name: "shop".into(),
        branch: None,
        project_path: None,
        run_dir: Some(dir.to_owned()),
        created_at_ms: 1,
        screens: NAMES.iter().map(screen).collect(),
    }
}

/// A window whose run was not read yet.
struct Desk {
    cx: HeadlessAppContext,
    handle: AnyWindowHandle,
    view: Entity<DuiDesktopView>,
    home: tempfile::TempDir,
}

impl Desk {
    fn open() -> Self {
        Self::open_with(|_| {})
    }

    /// `prepare` runs before the window knows of any run.
    fn open_with(prepare: impl FnOnce(&mut DuiDesktopView)) -> Self {
        let home = tempfile::tempdir().expect("home");
        let mut cx = snapshot::undrawn_app();
        let opts = LaunchOptions {
            dui_home: home.path().join("nothing"),
            viewport_width: 1440,
            viewport_height: 920,
            ..LaunchOptions::default()
        };
        let (handle, view) = snapshot::open_unsettled(&mut cx, opts).expect("window");
        let mut desk = Self {
            cx,
            handle,
            view,
            home,
        };
        desk.save("first");
        let run = run(desk.home.path());
        desk.change(|view| {
            prepare(view);
            view.workspace.runs = vec![run];
            view.selected_screen = 1;
            view.fit_map();
        });
        desk
    }

    fn save(&self, words: &str) {
        let file = self.home.path().join("expanded-model.json");
        fs::write(file, model(words).to_string()).expect("model");
    }

    fn change<R>(&mut self, change: impl FnOnce(&mut DuiDesktopView) -> R) -> R {
        let view = self.view.clone();
        self.cx.update(|app| {
            view.update(app, |view, cx| {
                cx.notify();
                change(view)
            })
        })
    }

    /// The words of one frame, without a turn for any other work.
    fn frame(&mut self) -> Vec<String> {
        self.cx
            .update_window(self.handle, |_, window, cx| {
                window.render_frame(cx);
                let shown = texts(window).into_iter();
                shown.map(|text| text.text().to_string()).collect()
            })
            .expect("frame")
    }

    fn settle(&mut self) {
        snapshot::settle(&mut self.cx, self.handle, &self.view).expect("cards");
    }
}

/// What a person can see and read of a card.
fn facts(card: &CardModel) -> (String, Vec<String>, String, Value) {
    let CardModel::Painted(card) = card else {
        panic!("no picture");
    };
    let report = card.card.known_report().expect("report");
    (
        format!("{:?}", card.card.layout.tree.root),
        card.unverified.clone(),
        card.state.clone(),
        serde_json::to_value(&*report).expect("report"),
    )
}

fn count(words: &[String], wanted: &str) -> usize {
    words.iter().filter(|word| *word == wanted).count()
}

#[test]
fn the_first_frame_shows_the_map_before_anything_is_read() {
    let mut desk = Desk::open();
    let words = desk.frame();
    assert!(count(&words, "Reading the saved map") >= 3, "{words:?}");
    desk.change(|view| assert!(view.run_models.is_empty() && view.model_cards.is_empty()));

    desk.settle();
    let words = desk.frame();
    assert_eq!(count(&words, "Reading the saved map"), 0);
    assert_eq!(count(&words, "Waiting to be drawn"), 0);
    desk.change(|view| assert_eq!(view.model_cards.len(), 3));
}

/// The words over the cards of a run whose pages are blurred, with a border around the text.
fn blurred(border: &str) -> Vec<String> {
    let mut desk = Desk::open();
    let mut page = model("secret");
    let from = json!({"location": page["components"][0]["location"], "text": "style", "syntax": "stylesheet"});
    let says =
        |property: &str, value: Value| json!({"property": property, "value": value, "from": from});
    let mut style = vec![says(
        "filter",
        json!({"kind": "filters", "operations": [
            {"kind": "blur", "radius": {"value": 7, "unit": "px"}}
        ]}),
    )];
    for side in ["Top", "Right", "Bottom", "Left"] {
        let width = json!({"kind": "length", "value": 2, "unit": "px"});
        let line = json!({"kind": "keyword", "value": border});
        style.push(says(&format!("border{side}Width"), width));
        style.push(says(&format!("border{side}Style"), line));
    }
    for component in page["components"].as_array_mut().expect("components") {
        component["root"]["style"] = json!(style);
    }
    let file = desk.home.path().join("expanded-model.json");
    fs::write(file, page.to_string()).expect("model");
    desk.settle();
    desk.frame();
    desk.change(|view| {
        for card in view.model_cards.values() {
            if let CardModel::Unrenderable(reason) = &*card {
                panic!("{reason}");
            }
        }
    });
    desk.frame()
}

#[test]
fn a_card_says_that_a_blur_over_its_text_is_not_drawn() {
    // #3310: a card never shows in silence what the page hides.
    let title = "Incomplete: not all is drawn";
    assert_eq!(count(&blurred("solid"), title), 0);
    let words = blurred("dotted");
    assert!(count(&words, title) >= 1, "{words:?}");
    let line = "A blur or mask is not drawn: covered content is readable";
    assert!(count(&words, line) >= 1, "{words:?}");
}

#[test]
fn a_card_whose_turn_has_not_come_says_that_it_waits() {
    let mut desk = Desk::open();
    desk.settle();
    desk.change(|view| view.model_cards.clear());
    let words = desk.frame();
    assert_eq!(count(&words, "3 cards wait to be drawn"), 1, "{words:?}");
    assert!(count(&words, "Waiting to be drawn") >= 3, "{words:?}");
}

#[test]
fn a_map_of_cards_too_small_for_words_says_what_they_wait_for() {
    let mut desk = Desk::open();
    desk.change(|view| {
        view.auto_fit = false;
        view.zoom = 0.02;
    });
    let words = desk.frame();
    assert_eq!(count(&words, "Reading the saved map"), 1, "{words:?}");
}

#[test]
fn the_selected_screen_comes_first_and_then_the_order_of_the_map() {
    let mut desk = Desk::open();
    desk.frame();
    let order = desk.change(|view| {
        let mut order = Vec::new();
        while let Some(key) = view.next_card() {
            order.push(key.1.clone());
            view.model_cards
                .insert(key, CardModel::Unrenderable(model_card::Unpainted::NoModel));
        }
        order
    });
    assert_eq!(order, ["screen-Home", "screen-Cart", "screen-Orders"]);
}

#[test]
fn what_was_begun_before_a_change_is_not_shown() {
    let mut desk = Desk::open();
    desk.settle();
    let old = desk.change(|view| view.run_models["run-1"].clone());
    desk.save("second, which has more words");
    desk.change(|view| {
        view.run_models.clear();
        view.model_cards.clear();
    });
    desk.frame();
    let key = desk.change(|view| view.next_card().expect("card"));
    let begun = desk.change(|view| view.preparing.generation());
    desk.change(|view| {
        view.preparing.start_anew();
        // The old model comes only now.
        view.keep_model(begun, "run-1".into(), old.clone());
        assert!(view.run_models.is_empty());
    });
    // And so does a card of it.
    let screen = model_card::read_screen(&old, &key.1, "/Home");
    let (view, card) = (desk.view.downgrade(), key.clone());
    let drawing = desk.cx.update_window(desk.handle, |_, window, cx| {
        window.spawn(cx, async move |cx| {
            preparing::draw(&view, card, screen, begun, cx).await
        })
    });
    drawing.expect("window").detach();
    desk.settle();
    let (shown, new, text) = desk.change(|view| {
        let (shown, new) = (&view.model_cards[&key], &view.run_models["run-1"]);
        (facts(shown), new.clone(), view.card_text.clone())
    });
    let at_once = |models| {
        let size = (key.2, key.3);
        facts(&model_card::card_for_screen(
            models,
            &key.1,
            "/Home",
            size,
            1.0,
            text.clone(),
        ))
    };
    assert_eq!(shown, at_once(&new));
    assert_ne!(shown, at_once(&old));
}

#[test]
fn a_card_drawn_in_steps_is_the_one_drawn_at_once() {
    let mut desk = Desk::open();
    desk.settle();
    let (models, text) = desk.change(|view| {
        let models = view.run_models["run-1"].clone();
        (models, view.card_text.clone())
    });
    let (id, path, size) = ("screen-Home", "/Home", (1280, 800));
    let whole = model_card::card_for_screen(&models, id, path, size, 1.0, text.clone());
    let read = model_card::read_screen(&models, id, path).expect("screen");
    let mut begun = BegunCard::new(read, size, 1.0, text);
    let rests = Cell::new(0);
    let stepped = loop {
        if let Some(card) = begun.go_on(|| true) {
            break card;
        }
        rests.set(rests.get() + 1);
    };
    assert!(rests.get() > 3, "{} rests", rests.get());
    assert_eq!(facts(&whole), facts(&stepped));
}

#[test]
fn a_card_that_never_comes_ends_with_its_name() {
    // Somebody is at work and never done.
    let mut desk = Desk::open_with(|view| view.preparing.occupy());
    let limit = Duration::from_millis(60);
    let end = snapshot::settle_within(&mut desk.cx, desk.handle, &desk.view, limit);
    assert_eq!(
        end,
        Err("the card of /Cart was not drawn in time".to_owned())
    );
}
