//! Saves that come while the page is still opening, which takes longer than the next save does.

use super::{
    developer_server::{Card, Server, Viewer, is_current},
    routes::wait_until,
};
use std::cell::Cell;

const PAGE: &str = "/main.js";
const PART: &str = "/part.js";
const OTHER: &str = "/other.js";
/// The page asks for it at the place where the test wants it to wait.
const GATE: &str = "/gate.js";
/// Computes for longer than an opening may before dui looks for a newer save (2 s of processor time),
/// and for less than a page may at all (10 s), also on a slow machine. The clock of a page stands
/// still while it computes, so the loop counts rounds.
const COMPUTE: &str = "(() => {
  let spent = 0;
  for (let round = 0; round < 2; round++) for (let i = 0; i < 1e9; i++) spent ^= i;
  return spent;
})();";

/// A page that shows both parts and goes through `steps`.
fn page(steps: &[&str]) -> Option<String> {
    let steps = steps.join("\n");
    Some(format!(
        "new EventSource('/events').onmessage = () => location.reload();
globalThis.shown = {{}};
globalThis.show = (name, text) => {{
  shown[name] = text;
  document.querySelector('main').textContent = shown.other + ' and ' + shown.part;
}};
{steps}"
    ))
}

fn load(file: &str) -> String {
    format!("await import('{file}');")
}

fn part(save: u32) -> Option<String> {
    Some(format!("show('part', 'part {save}');"))
}

fn other(save: u32) -> Option<String> {
    Some(format!("show('other', 'other {save}');"))
}

fn shows(viewer: &Viewer, card: &Card, text: &str) -> bool {
    card.picture.is_some() && viewer.picture(card).contains(text)
}

/// Opens a good page. The next one computes without an end, until `next` is saved and ends it. The
/// page of `next` waits for the gate when this gives the viewer.
fn after_an_opening_that_ended(server: &Server, next: Option<String>) -> Viewer {
    server.give(OTHER, other(1));
    server.give(PART, part(1));
    server.give(GATE, Some(String::new()));
    let viewer = Viewer::open(
        server,
        "document.querySelector('main').textContent = 'at first';
new EventSource('/events').onmessage = ({ data }) =>
  data === 'saved' ? location.reload() : import(data);",
    );
    viewer.until_it_listens(
        server,
        [
            "document.querySelector('main').textContent = 'listens';",
            "document.querySelector('main').textContent = 'listens still';",
        ],
    );
    server.save(page(&[&load(OTHER), &load(PART), "for (;;);"]));
    wait_until("the page loaded both parts", || {
        server.worker_requests(PART) == 1
    });
    server.hold(&[GATE]);
    server.give(PAGE, next);
    wait_until("the next page waits", || server.worker_requests(GATE) == 1);
    viewer
}

#[test]
fn the_page_after_one_that_ended_for_a_newer_save_is_shown_as_an_old_one() {
    let server = Server::default();
    let next = page(&[&load(OTHER), &load(PART), &load(GATE), COMPUTE]);
    let viewer = after_an_opening_that_ended(&server, next);
    server.give(PART, part(2));
    server.release(GATE);
    let was_shown = Cell::new(false);
    viewer.until("the last save shows", |card| {
        if shows(&viewer, card, "other 1 and part 1") {
            assert!(!is_current(card), "there is a newer save: {card:?}");
            was_shown.set(true);
        }
        shows(&viewer, card, "other 1 and part 2") && is_current(card)
    });
    assert!(was_shown.get(), "nothing was shown before the last save");
}

#[test]
fn a_page_with_files_of_two_saves_is_never_shown() {
    let server = Server::default();
    let next = page(&[&load(OTHER), &load(GATE), &load(PART)]);
    let viewer = after_an_opening_that_ended(&server, next);
    // One save changes both. The page has the old version of the first one already.
    server.give(OTHER, other(2));
    server.give(PART, part(2));
    server.release(GATE);
    viewer.until("the save shows", |card| {
        assert!(!shows(&viewer, card, "other 1 and part 2"), "{card:?}");
        shows(&viewer, card, "other 2 and part 2") && is_current(card)
    });
}
