//! What a card shows while the scripts of its page still wait for a size, and what takes its place.

use super::developer_server::{Card, PATIENCE, Server, Viewer, is_current};
use serde_json::json;
use std::{
    thread,
    time::{Duration, Instant},
};

const PART: &str = "/part.js";
const PAGE: &str = "<!doctype html><html><head><title>Size</title></head><body><main></main>\
                    <script type=\"module\" src=\"/main.js\"></script></body></html>";
/// Draws its box only when it knows how wide it is, as a chart does.
const SCRIPT: &str = "new EventSource('/events').onmessage = () => location.reload();
const { notes } = await import('/part.js');
const main = document.querySelector('main');
main.innerHTML = '<p>' + notes + '</p><div style=\"width:240px;height:24px\"></div>';
const box = main.querySelector('div');
const { width } = box.getBoundingClientRect();
if (width > 0) box.textContent = 'Drawn at ' + width;";
/// The same page without a question for a size.
const PLAIN: &str = "const { notes } = await import('/part.js');
document.querySelector('main').innerHTML = '<p>' + notes + '</p>';";

fn notes(text: &str) -> String {
    format!("export const notes = '{text}';")
}

/// A viewer over a page that ran once, and whose next run waits.
fn waiting(script: &str) -> (Server, Viewer) {
    waiting_with(script, &[])
}

/// The same with `more` files of the project.
fn waiting_with(script: &str, more: &[(&str, &str)]) -> (Server, Viewer) {
    let server = Server::default();
    server.give("/", Some(PAGE.to_owned()));
    server.give("/main.js", Some(script.to_owned()));
    server.give(PART, Some(notes("three notes")));
    server.set_gate(Some(PART));
    let mut files = vec![("index.html", PAGE), ("main.js", script)];
    files.extend_from_slice(more);
    let viewer = Viewer::over(&server, &files);
    // The page opens as soon as somebody looks at it.
    viewer.card();
    server.let_one_through();
    (server, viewer)
}

/// The first picture, or which load the gate holds instead.
fn first_picture(server: &Server, viewer: &Viewer) -> Card {
    let started = Instant::now();
    loop {
        let card = viewer.card();
        if card.picture.is_some() {
            return card;
        }
        let waits = started.elapsed() < PATIENCE;
        assert!(
            waits,
            "no first picture: {card:?}; {}",
            server.gate_report()
        );
        thread::sleep(Duration::from_millis(50));
    }
}

/// What the viewer hears of the picture, which decides the words over the card.
fn is_partial(viewer: &Viewer) -> bool {
    viewer.live()["screens"][0]["picture"]["times"]["partial"] == true
}

#[test]
fn the_page_shows_before_its_sizes_are_known_and_the_final_one_takes_its_place() {
    let (server, viewer) = waiting(SCRIPT);
    let early = first_picture(&server, &viewer);
    let shown = viewer.picture(&early);
    assert!(shown.contains("three notes"), "{shown}");
    assert!(!shown.contains("Drawn at"), "{shown}");
    // It is not final for as long as the next run takes.
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(1) {
        assert_eq!(viewer.card(), early);
        assert_eq!(early.condition, "loading");
        assert!(is_partial(&viewer));
        thread::sleep(Duration::from_millis(50));
    }

    server.set_gate(None);
    let last = viewer.until("the final page shows", is_current);
    assert_ne!(last.picture, early.picture);
    assert!(viewer.picture(&last).contains("Drawn at 240"));
    assert!(!is_partial(&viewer));

    // After a save the complete picture stays until the next complete one.
    server.wait_for_the_open_page();
    server.give(PART, Some(notes("four notes")));
    server.tell("saved");
    let next = viewer.until("the save shows", |card| {
        assert!(!is_partial(&viewer), "{card:?}");
        is_current(card) && card.picture != last.picture
    });
    let shown = viewer.picture(&next);
    assert!(shown.contains("four notes"), "{shown}");
    assert!(shown.contains("Drawn at 240"), "{shown}");
}

#[test]
fn a_page_whose_next_run_fails_says_why_and_is_not_called_final() {
    let (server, viewer) = waiting(SCRIPT);
    let early = first_picture(&server, &viewer);
    server.give(PART, None);
    server.set_gate(None);
    let failed = viewer.until("the mistake shows", |card| card.condition != "loading");
    assert_eq!(failed.condition, "failed", "{failed:?}");
    assert!(failed.reason.contains("part.js"), "{failed:?}");
    assert_eq!(failed.picture, early.picture);
    assert!(is_partial(&viewer));

    server.give(PART, Some(notes("five notes")));
    let repaired = viewer.until("the repair shows", is_current);
    let shown = viewer.picture(&repaired);
    assert!(shown.contains("five notes"), "{shown}");
    assert!(shown.contains("Drawn at 240"), "{shown}");
    assert!(!is_partial(&viewer));
}

#[test]
fn a_page_that_asks_for_no_size_has_only_its_final_picture() {
    let (server, viewer) = waiting(PLAIN);
    let first = first_picture(&server, &viewer);
    assert!(is_current(&first), "{first:?}");
    assert!(!is_partial(&viewer));
    server.set_gate(None);
}

#[test]
fn a_page_that_waits_with_only_a_button_in_a_corner_has_no_picture_of_that() {
    let (server, viewer) = waiting(
        "new EventSource('/events').onmessage = () => location.reload();
const { notes } = await import('/part.js');
const button = document.body.appendChild(document.createElement('button'));
button.style.cssText = 'position: fixed; right: 12px; bottom: 12px; width: 40px; height: 40px';
button.title = 'Drawn at ' + button.getBoundingClientRect().width;
const main = document.querySelector('main');
fetch('/api/me').then(() => {}, () => { main.textContent = notes; });",
    );
    // The run with the size comes to the gate after the moment of an early picture.
    let started = Instant::now();
    while server.arrived() < 2 {
        let waits = started.elapsed() < PATIENCE;
        assert!(waits, "no second run: {}", server.gate_report());
        thread::sleep(Duration::from_millis(50));
    }
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(1) {
        let card = viewer.card();
        assert_eq!(card.picture, None, "{card:?}");
        thread::sleep(Duration::from_millis(50));
    }

    server.set_gate(None);
    let last = viewer.until("the screen without a server shows", is_current);
    let shown = viewer.picture(&last);
    assert!(shown.contains("three notes"), "{shown}");
    assert!(shown.contains("Drawn at 40"), "{shown}");
}

/// Draws the box only after a click.
const CLICKED: &str = "const { notes } = await import('/part.js');
const main = document.querySelector('main');
main.innerHTML = '<button id=\"more\">More</button><p>' + notes + '</p>';
document.querySelector('button').onclick = () => {
  main.innerHTML = '<p>Opened</p><div style=\"width:240px;height:24px\"></div>';
  const box = main.querySelector('div');
  const { width } = box.getBoundingClientRect();
  if (width > 0) box.textContent = 'Drawn at ' + width;
};";

#[test]
fn the_page_after_a_saved_click_shows_before_its_sizes_are_known() {
    let inputs = json!({"sourceInputs": {"defaultState": "default", "states": {"default": {"execution": {
        "replay": {"id": "open", "steps": [{"kind": "click", "targetId": "more"}]}
    }}}}});
    let (server, viewer) = waiting_with(CLICKED, &[("dui.json", &inputs.to_string())]);
    let early = first_picture(&server, &viewer);
    let shown = viewer.picture(&early);
    assert!(shown.contains("Opened"), "{shown}");
    assert!(!shown.contains("Drawn at"), "{shown}");
    assert_eq!(early.condition, "loading");
    assert!(is_partial(&viewer));

    server.set_gate(None);
    let last = viewer.until("the final page shows", is_current);
    assert!(viewer.picture(&last).contains("Drawn at 240"));
    assert!(!is_partial(&viewer));
}
