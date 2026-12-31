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
const PATIENCE: Duration = Duration::from_secs(60);

fn view(text: &str) -> String {
    format!("export const text = '{text}';")
}

/// A page at rest that shows `One`, and a viewer that loads it afresh soon after a save.
fn opened() -> (Server, Viewer) {
    opened_with(SCRIPT)
}

fn opened_with(script: &str) -> (Server, Viewer) {
    let server = Server::default();
    server.load_afresh_after(Duration::from_secs(1));
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(script.to_owned()));
    server.give("/view.js", Some(view("One")));
    let viewer = Viewer::over(&server, &[("index.html", PAGE), ("main.js", script)]);
    let card = until(&viewer, "current");
    let shown = viewer.picture(&card);
    assert!(shown.contains("One") && shown.contains(FRAME), "{shown}");
    listen(&server, &viewer);
    (server, viewer)
}

/// Goes on when the page that stays open takes updates in. Nobody sees from outside when that
/// begins, so it is told again until the card shows that it did. Each time it is another file: a
/// page loads one only once, also when it was told of it too early.
fn listen(server: &Server, viewer: &Viewer) {
    let started = Instant::now();
    let mut told = 0;
    while viewer.card().condition != "checking" {
        assert!(started.elapsed() < PATIENCE, "told {told} times");
        if started.elapsed() >= Duration::from_secs(told) {
            server.update_once(&format!("/listens.js?{told}"), &view("One"));
            told += 1;
        }
        thread::sleep(Duration::from_millis(20));
    }
    until(viewer, "current");
    hears(server);
}

/// Goes on when the page of a fresh load is the only one and connected. A save before that reaches
/// nobody, and dui would open one more page for it.
fn hears(server: &Server) {
    let started = Instant::now();
    while server.pages().last().map(|page| page + 1) != Some(server.openings())
        || server.pages().len() != 1
    {
        assert!(started.elapsed() < PATIENCE, "{:?}", server.pages());
        thread::sleep(Duration::from_millis(20));
    }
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

/// The card when the fresh load has decided, and its page is the one that is open.
fn decided(server: &Server, viewer: &Viewer, text: &str) -> String {
    let card = viewer.until(text, |card| {
        card.condition == "current" && viewer.picture(card).contains(text)
    });
    hears(server);
    viewer.picture(&card)
}

#[test]
fn a_frame_that_a_save_removes_from_the_open_page_is_back_after_a_fresh_load() {
    let (server, viewer) = opened();
    for (count, text) in [(1, "Two"), (2, "Three")] {
        server.set_gate(Some("/"));
        save(&server, text, count);
        let shown = in_place(&viewer, text);
        assert!(!shown.contains(FRAME), "{shown}");
        server.set_gate(None);
        let shown = decided(&server, &viewer, text);
        assert!(shown.contains(FRAME), "{shown}");
        assert!(!shown.contains("Taken in"), "{shown}");
    }
}

#[test]
fn a_save_during_the_fresh_load_shows_at_once_and_is_loaded_afresh_itself() {
    let (server, viewer) = opened();
    let before = server.arrived();
    server.set_gate(Some("/"));
    save(&server, "Two", 1);
    in_place(&viewer, "Two");
    let started = Instant::now();
    while server.arrived() == before {
        assert!(started.elapsed() < PATIENCE, "no fresh load");
        thread::sleep(Duration::from_millis(20));
    }
    // The fresh page has no answer yet, and the open page still takes this in.
    save(&server, "Three", 2);
    let shown = in_place(&viewer, "Three");
    assert!(shown.contains("Taken in 2 times"), "{shown}");
    server.set_gate(None);
    let shown = decided(&server, &viewer, "Three");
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
        decided(&server, &viewer, text);
        loads.push(server.worker_requests("/") - before);
    }
    // Each opening asks twice: for the picture, and for the page that stays open. A second load for
    // the first save would be among those of the second one.
    assert_eq!(loads, [2, 2]);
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
    let shown = decided(&server, &viewer, "Three");
    assert!(shown.contains(FRAME), "{shown}");
}

/// The open page keeps a value from its start, and what it takes in changes nothing to see.
#[test]
fn a_save_that_the_open_page_does_not_show_is_found_by_the_fresh_load() {
    let script = "import { text } from '/view.js';
document.querySelector('main').textContent = `Frame of the app ${text}`;
new EventSource('/events').onmessage = ({ data }) => import(data);";
    let (server, viewer) = opened_with(script);
    save(&server, "Two", 1);
    let shown = decided(&server, &viewer, "Two");
    assert!(shown.contains(FRAME), "{shown}");
}

/// The fresh page has read the saved file already when it is saved once more, and the server then
/// says something new or only what it said before. The open page shows neither, and dui asks the
/// server at that time, so the word could pass for an answer.
#[test]
fn a_save_after_the_fresh_load_read_the_file_is_in_the_next_current_picture() {
    let script = "import { text } from '/view.js';
await import('/last.js');
document.querySelector('main').textContent = `Frame of the app ${text}`;
new EventSource('/events').onmessage = ({ data }) => import(data);";
    for word in ["/view.js?2", "/view.js?1"] {
        let server = Server::default();
        server.load_afresh_after(Duration::from_secs(1));
        server.give("/", Some(PAGE.to_owned()));
        server.give("/main.js", Some(script.to_owned()));
        server.give("/last.js", Some(String::new()));
        server.give("/view.js", Some(view("One")));
        let viewer = Viewer::over(&server, &[("index.html", PAGE), ("view.js", &view("One"))]);
        until(&viewer, "current");
        listen(&server, &viewer);
        let before = server.arrived();
        server.set_gate(Some("/last.js"));
        viewer.save_file("view.js", &view("Two"));
        save(&server, "Two", 1);
        let started = Instant::now();
        while server.arrived() == before {
            assert!(started.elapsed() < PATIENCE, "no fresh load");
            thread::sleep(Duration::from_millis(20));
        }
        assert_ne!(viewer.card().condition, "current");
        server.give("/view.js", Some(view("Three")));
        server.give(word, Some(view("Three")));
        viewer.save_file("view.js", &view("Three"));
        server.tell(word);
        server.set_gate(None);
        let card = until(&viewer, "current");
        let shown = viewer.picture(&card);
        assert!(shown.contains("Three"), "{word}: {shown}");
    }
}
