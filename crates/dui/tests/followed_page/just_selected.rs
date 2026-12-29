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
    measured_at_depth(text, 0)
}

fn measured_at_depth(text: &str, depth: usize) -> String {
    let before = "<div>".repeat(depth);
    let after = "</div>".repeat(depth);
    let draw = part(&format!("{before}<b>{text}</b><i></i>{after}"));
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
    // An opening that takes more than two seconds of computing time says so over the same picture.
    let open = viewer.until("the selected page is open", |card| {
        assert_eq!(card.picture, pictured.picture, "it shows the same");
        assert!(
            is_current(card) || card.condition == "computing",
            "{card:?}"
        );
        is_current(card)
    });
    assert_eq!(open, pictured);
    assert_eq!(server.openings(), before + 1);

    server.update("/part.js?t=1", &measured("four notes"));
    let saved = next(&viewer, "the save shows", &pictured);
    assert!(viewer.picture(&saved).contains("four notes"));
}

/// How wide the page says that its text is.
fn width(picture: &str) -> Option<f64> {
    let number = picture.split(" of ").nth(1)?.split('"').next()?;
    number.parse().ok()
}

#[test]
fn nested_forms_open_on_every_route_and_the_selected_page_remeasures_a_save() {
    let server = Server::default();
    let settings = |label: &str| measured_at_depth(label, 24);
    server.give(PART, Some(settings("Profile")));
    let viewer = open(&server);
    let forms = viewer.until_all("the settings screens open", is_current);
    let first = viewer.card();
    let base = width(&viewer.picture(&first)).expect("measured heading");
    assert!(base.is_finite() && base > 0.);
    assert!(forms.len() > 1);
    for card in forms.values() {
        let picture = viewer.picture(card);
        assert!(picture.contains("Profile"));
        assert!(width(&picture).is_some_and(|w| w.is_finite() && w > 0.));
    }

    server.wait_for_the_open_page();
    let changed = settings("Your account information");
    server.give(PART, Some(changed.clone()));
    server.update("/part.js?t=1", &changed);
    viewer.until("the wider heading has a new measurement", |card| {
        if !is_current(card) || card.picture == first.picture {
            return false;
        }
        let picture = viewer.picture(card);
        picture.contains("Your account information")
            && width(&picture).is_some_and(|w| w.is_finite() && w > base)
    });
}

/// Saves after the page that stays open loaded the old file and before it listens. The server
/// tells nobody: no page was there to hear it. The picture at the end is what `is_right` says of
/// the one before and that one.
fn save_before_the_page_listens(
    script: impl Fn(&str) -> String,
    is_right: impl Fn(&str, &str) -> bool,
) {
    let server = Server::default();
    let mut before = 0;
    let (viewer, pictured) = after_the_map(&server, &script("three notes"), |viewer| {
        server.hold(&[EVENTS]);
        before = server.questions(PART);
        viewer.select("route:/a");
    });
    let old = viewer.picture(&pictured);
    wait_until_nobody_asks_for(&server, PART, before);
    server.give(PART, Some(script("fourteen notes")));
    server.release(EVENTS);
    let shows = |card: &Card| {
        let now = viewer.picture(card);
        is_current(card) && now.contains("fourteen notes") && is_right(&old, &now)
    };
    viewer.until("the save shows", shows);
    server.wait_for_the_open_page();
    assert!(shows(&viewer.card()), "it stays");
}

#[test]
fn a_save_before_the_selected_page_listens_is_in_the_picture() {
    save_before_the_page_listens(part, |_, _| true);
}

#[test]
fn a_save_before_the_page_listens_is_in_the_picture_when_it_refutes_the_kept_answers() {
    // The page is told the width of the old text first, and opens once more for the new one.
    save_before_the_page_listens(measured, |old, now| {
        let widths = [old, now].map(|picture| width(picture).expect("a width"));
        widths[1] > widths[0]
    });
}

/// A server tells of a save by another address of the file, which the files that import it name
/// from then on. The page read the save itself, and an importer before it was written anew.
#[test]
fn a_save_that_the_opening_page_has_read_needs_no_other_page() {
    const LEAF: &str = "/leaf.js";
    let server = Server::default();
    let mut before = 0;
    server.give(LEAF, Some(part("three notes")));
    let (viewer, _) = after_the_map(&server, "import '/leaf.js';", |viewer| {
        server.hold(&[EVENTS, LEAF]);
        before = server.questions(LEAF);
        viewer.select("route:/a");
    });
    // Once to know whether it changed, and once by the page.
    wait_until("the page asks", || server.questions(LEAF) > before + 1);
    for (path, text) in [
        (LEAF, part("fourteen notes")),
        ("/leaf.js?t=1", part("fourteen notes")),
        (PART, "import '/leaf.js?t=1';".to_owned()),
    ] {
        server.give(path, Some(text));
    }
    server.release(LEAF);
    let saved = viewer.until("the save shows", |card| {
        is_current(card) && viewer.picture(card).contains("fourteen notes")
    });
    // The answer for another screen takes long, and the shown one does not wait for it.
    server.hold(&["/b"]);
    server.release(EVENTS);
    let listens = Instant::now();
    while listens.elapsed() < Duration::from_secs(5) {
        assert_eq!(viewer.card(), saved, "nothing is missing in it");
        thread::sleep(Duration::from_millis(20));
    }
    server.update("/leaf.js?t=2", &part("fifteen notes"));
    let saved = next(&viewer, "the next save shows", &saved);
    assert!(viewer.picture(&saved).contains("fifteen notes"));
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
