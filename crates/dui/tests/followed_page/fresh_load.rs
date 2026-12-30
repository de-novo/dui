//! What a card says between a save that the open page took in and the fresh load that follows it.
//! As with a router that puts its routes back without their layout, the page loses its frame when it
//! takes a save in, and only a fresh load has it.

use super::developer_server::{Card, Server, Viewer};
use std::{
    thread,
    time::{Duration, Instant},
};

const PAGE: &str = "<!doctype html><html><head><title>Frame</title></head><body><main></main>\
                    <script type=\"module\" src=\"/main.js\"></script></body></html>";
const SCRIPT: &str = "import { text } from '/view.js';
const [frame, view, count] = ['nav', 'p', 'i'].map((name) =>
  document.querySelector('main').appendChild(document.createElement(name)));
frame.textContent = 'Frame of the app';
view.textContent = text;
let updates = 0;
new EventSource('/events').onmessage = async ({ data }) => {
  const { text } = await import(data);
  frame.remove();
  view.textContent = text;
  updates += 1;
  count.textContent = `Taken in ${updates} times`;
};";
const FRAME: &str = "Frame of the app";

fn view(text: &str) -> String {
    format!("export const text = '{text}';")
}

/// A page at rest that shows `One`, and a viewer that loads it afresh soon after a save.
fn opened() -> (Server, Viewer) {
    let server = Server::default();
    server.load_afresh_after(Duration::from_millis(200));
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(SCRIPT.to_owned()));
    server.give("/view.js", Some(view("One")));
    let viewer = Viewer::over(&server, &[("index.html", PAGE), ("main.js", SCRIPT)]);
    let card = until(&viewer, "current");
    let shown = viewer.picture(&card);
    assert!(shown.contains("One") && shown.contains(FRAME), "{shown}");
    (server, viewer)
}

fn until(viewer: &Viewer, condition: &str) -> Card {
    viewer.until(condition, |card| card.condition == condition)
}

/// Saves the view, and has the open page take it in as save number `count`.
fn save(server: &Server, text: &str, count: u32) {
    server.give("/view.js", Some(view(text)));
    server.update(&format!("/view.js?{count}"), &view(text));
}

/// The card as soon as the open page shows `text`. A fresh load is still to come.
fn in_place(viewer: &Viewer, text: &str) -> String {
    let card = viewer.until(text, |card| {
        card.condition == "checking" && viewer.picture(card).contains(text)
    });
    assert_eq!(card.reason, "Updated in place; checking with a fresh load.");
    viewer.picture(&card)
}

/// The card when the fresh load has decided.
fn decided(viewer: &Viewer, text: &str) -> String {
    let card = viewer.until(text, |card| {
        card.condition == "current" && viewer.picture(card).contains(text)
    });
    viewer.picture(&card)
}

#[test]
fn a_frame_that_a_save_removes_from_the_open_page_is_back_after_a_fresh_load() {
    let (server, viewer) = opened();
    for (count, text) in [(1, "Two"), (2, "Three")] {
        server.hold(&["/"]);
        save(&server, text, count);
        let shown = in_place(&viewer, text);
        assert!(!shown.contains(FRAME), "{shown}");
        server.release("/");
        let shown = decided(&viewer, text);
        assert!(shown.contains(FRAME), "{shown}");
        assert!(!shown.contains("Taken in"), "{shown}");
    }
}

#[test]
fn a_save_during_the_fresh_load_shows_at_once_and_is_loaded_afresh_itself() {
    let (server, viewer) = opened();
    let before = server.questions("/");
    server.hold(&["/"]);
    save(&server, "Two", 1);
    in_place(&viewer, "Two");
    let started = Instant::now();
    while server.questions("/") == before {
        assert!(started.elapsed() < Duration::from_secs(60), "no fresh load");
        thread::sleep(Duration::from_millis(20));
    }
    // The fresh load has no answer yet, and the open page still takes this in.
    save(&server, "Three", 2);
    let shown = in_place(&viewer, "Three");
    assert!(shown.contains("Taken in 2 times"), "{shown}");
    server.release("/");
    let shown = decided(&viewer, "Three");
    assert!(shown.contains(FRAME), "{shown}");
}

/// The open page counts its updates and a fresh one begins at none, so they never agree.
#[test]
fn a_page_that_a_load_changes_each_time_is_loaded_once_for_a_save() {
    let (server, viewer) = opened();
    let mut loads = Vec::new();
    for (count, text) in [(1, "Two"), (2, "Three")] {
        let before = server.worker_requests("/");
        save(&server, text, count);
        decided(&viewer, text);
        let card = viewer.card();
        server.wait_for_the_open_page();
        let started = Instant::now();
        let loaded = server.worker_requests("/");
        while started.elapsed() < Duration::from_secs(1) {
            assert_eq!(viewer.card(), card);
            assert_eq!(server.worker_requests("/"), loaded);
            thread::sleep(Duration::from_millis(50));
        }
        loads.push(loaded - before);
    }
    assert_eq!(loads[0], loads[1]);
    assert!(loads[0] <= 2, "one load, and the page that stays open");
}

#[test]
fn a_fresh_load_that_fails_keeps_the_picture_of_the_open_page_and_says_why() {
    let (server, viewer) = opened();
    let broken = format!("throw new Error('no session');\n{}", view("Two"));
    server.give("/view.js", Some(broken));
    server.update("/view.js?1", &view("Two"));
    let card = until(&viewer, "unchecked");
    let begins = "Updated in place. A fresh load failed: ";
    assert!(card.reason.starts_with(begins), "{card:?}");
    assert!(card.reason.contains("no session"), "{card:?}");
    let shown = viewer.picture(&card);
    assert!(shown.contains("Two") && !shown.contains(FRAME), "{shown}");
    // The open page is still there for the repair.
    save(&server, "Three", 2);
    let shown = decided(&viewer, "Three");
    assert!(shown.contains(FRAME), "{shown}");
}

/// A value that the open page keeps from its start does not show there.
#[test]
fn a_save_that_the_open_page_does_not_show_is_found_by_the_fresh_load() {
    let (server, viewer) = opened();
    server.give("/main.js", Some(SCRIPT.replace(FRAME, "Another frame")));
    server.update("/view.js?1", &view("One"));
    let shown = decided(&viewer, "Another frame");
    assert!(shown.contains("One"), "{shown}");
}
