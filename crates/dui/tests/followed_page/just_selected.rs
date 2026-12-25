//! What a save does that comes right after a screen was selected, while its page is being opened.

use super::{
    developer_server::{Card, Server, Viewer, is_current, next},
    routes::{open, part, wait_until},
};
use std::{
    thread,
    time::{Duration, Instant},
};

/// The part of the page that has all its text from the server.
const PART: &str = "/part.js";
const EVENTS: &str = "/events";

/// A script that draws `text` and beside it how wide it is, which dui's layout answers.
fn measured(text: &str) -> String {
    let draw = part(&format!("<b>{text}</b><i></i>"));
    format!(
        "{draw}
document.querySelector('i').textContent =
  ' of ' + document.querySelector('b').getBoundingClientRect().width;"
    )
}

/// The viewer as soon as every screen has its picture, with `/a` selected by `select` and the
/// card that it had before.
fn after_the_map(server: &Server, script: &str, select: impl FnOnce(&Viewer)) -> (Viewer, Card) {
    server.give(PART, Some(script.to_owned()));
    let viewer = open(server);
    viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();
    let card = viewer.cards().remove("route:/a").expect("the other screen");
    select(&viewer);
    (viewer, card)
}

/// Waits until nobody asks for `path` any more.
fn wait_until_nobody_asks_for(server: &Server, path: &str, before: usize) {
    wait_until("the selected page loads", || {
        server.questions(path) > before
    });
    let mut known = 0;
    while known != server.questions(path) {
        known = server.questions(path);
        thread::sleep(Duration::from_secs(2));
    }
}

#[test]
fn a_screen_that_has_its_picture_needs_one_page_to_follow_the_server() {
    let server = Server::default();
    let mut before = 0;
    let (viewer, pictured) = after_the_map(&server, &measured("three notes"), |viewer| {
        before = server.openings();
        viewer.select("route:/a");
    });
    wait_until("the selected page listens", || server.openings() > before);
    server.wait_for_the_open_page();
    assert_eq!(server.openings(), before + 1);
    assert_eq!(viewer.card(), pictured, "it shows the same");

    server.update("/part.js?t=1", &measured("four notes"));
    let saved = next(&viewer, "the save shows", &pictured);
    assert!(viewer.picture(&saved).contains("four notes"));
}

/// Saves after the page that stays open loaded the old file and before it listens. The server
/// tells nobody: no page was there to hear it.
fn save_before_the_page_listens(script: impl Fn(&str) -> String) {
    let server = Server::default();
    let mut before = 0;
    let (viewer, pictured) = after_the_map(&server, &script("three notes"), |viewer| {
        server.hold(&[EVENTS]);
        before = server.questions(PART);
        viewer.select("route:/a");
    });
    wait_until_nobody_asks_for(&server, PART, before);
    server.give(PART, Some(script("fourteen notes")));
    server.release(EVENTS);
    let saved = next(&viewer, "the save shows", &pictured);
    assert!(viewer.picture(&saved).contains("fourteen notes"));
    server.wait_for_the_open_page();
    let last = viewer.until("the page stays", is_current);
    assert!(viewer.picture(&last).contains("fourteen notes"));
}

#[test]
fn a_save_before_the_selected_page_listens_is_in_the_picture() {
    save_before_the_page_listens(part);
}

#[test]
fn a_save_before_the_page_listens_is_in_the_picture_when_it_refutes_the_kept_answers() {
    save_before_the_page_listens(measured);
}

#[test]
fn the_card_says_that_the_screen_is_opening_and_blames_the_server_only_afterwards() {
    let server = Server::default();
    let (viewer, pictured) = after_the_map(&server, &part("three notes"), |viewer| {
        server.hold(&["/a"]);
        viewer.select("route:/a");
    });
    viewer.save_file("src/notes.css", "p { color: red }");
    let opening = viewer.until("the save is seen", |card| !is_current(card));
    assert_eq!(opening.condition, "opening");
    assert!(opening.reason.contains("src/notes.css"), "{opening:?}");
    assert_eq!(opening.picture, pictured.picture);
    let seen = Instant::now();
    while seen.elapsed() < Duration::from_secs(5) {
        assert_eq!(viewer.card(), opening);
        thread::sleep(Duration::from_millis(100));
    }

    server.release("/a");
    viewer.until("the page is open", is_current);
    let open = Instant::now();
    while open.elapsed() < Duration::from_secs(5) {
        assert_eq!(viewer.card(), pictured, "the page has read what was saved");
        thread::sleep(Duration::from_millis(100));
    }

    viewer.save_file("src/notes.css", "p { color: green }");
    let silent = viewer.until("the open page hears nothing", |card| !is_current(card));
    assert_eq!(silent.condition, "silent");
    assert!(silent.reason.contains("src/notes.css"), "{silent:?}");
}
