//! A map that fills while saves of the shown screen come faster than another screen loads.

use super::{
    developer_server::{Server, is_current, next},
    routes::{OTHERS, open_with, part, wait_until},
};

/// The file that the shown page loads and that each save writes again.
const OWN: &str = "/only-home.js";
/// The part of every other screen.
const PART: &str = "/part.js";
const MAIN: &str = "new EventSource('/events').onmessage = ({ data }) => import(data);
if (location.pathname === '/') { await import('/only-home.js'); await import('/part.js'); }
else { await import('/part.js'); await import(`/slow${location.pathname}.js`); }";

fn slow(path: &str) -> String {
    format!("/slow{path}.js")
}

/// A server whose other screens each wait for a file of their own.
fn slow_server() -> Server {
    let server = Server::default();
    server.give(OWN, Some(String::new()));
    server.give(PART, Some(part("three notes")));
    let files = OTHERS.map(slow);
    for file in &files {
        server.give(file, Some(String::new()));
    }
    server.hold(&files.each_ref().map(String::as_str));
    server
}

#[test]
fn every_screen_gets_its_first_picture_when_a_save_comes_during_each_load() {
    let server = slow_server();
    let viewer = open_with(&server, MAIN);
    let mut shown = viewer.until("the shown screen opens", is_current);
    server.wait_for_the_open_page();

    let loads = |path: &&str| server.worker_requests(&slow(path));
    let mut waiting = OTHERS.to_vec();
    let mut save = 0;
    while !waiting.is_empty() {
        wait_until("another screen loads", || {
            waiting.iter().any(|path| loads(path) > 0)
        });
        // The shown page takes a save in, and all screens are compared with the new answers.
        save += 1;
        let text = format!("export const save = {save};");
        let asked = server.questions(OWN);
        server.give(OWN, Some(text));
        server.update(
            &format!("{OWN}?t={save}"),
            &part(&format!("{save} notes at home")),
        );
        shown = next(&viewer, "the save shows", &shown);
        // Each look at all screens asks twice for a file that changed.
        wait_until("the screens are looked at", || {
            server.questions(OWN) >= asked + 2
        });
        let at = waiting.iter().position(|path| loads(path) > 0);
        let path = waiting.remove(at.expect("one that loads"));
        server.release(&slow(path));
        let card = viewer.until_all("its first picture", |card| {
            is_current(card) || card.picture.is_none()
        });
        assert!(card.len() == 1 + OTHERS.len());
        wait_until("it has its first picture", || {
            viewer.cards()[&format!("route:{path}")].picture.is_some()
        });
        assert_eq!(loads(&path), 1, "a save ended the first load of {path}");
    }
    viewer.until_all("the map is full", is_current);
}

#[test]
fn a_first_picture_from_before_a_save_is_never_called_current() {
    let server = slow_server();
    let viewer = open_with(&server, MAIN);
    let shown = viewer.until("the shown screen opens", is_current);
    server.wait_for_the_open_page();
    let started = || {
        let mut others = OTHERS.iter();
        others.find(|path| server.worker_requests(&slow(path)) > 0)
    };
    wait_until("another screen loads", || started().is_some());
    let path = started().expect("one that loads");
    let name = format!("route:{path}");

    // It has the old part already.
    let asked = server.questions(PART);
    server.give(PART, Some(part("four notes")));
    server.update("/part.js?t=1", &part("four notes"));
    next(&viewer, "the save shows", &shown);
    wait_until("the screens are looked at", || {
        server.questions(PART) >= asked + 2
    });
    for other in OTHERS {
        server.release(&slow(other));
    }
    wait_until("it shows the save", || {
        let card = &viewer.cards()[&name];
        let is_new = card
            .picture
            .is_some_and(|_| viewer.picture(card).contains("four notes"));
        assert!(!is_current(card) || is_new, "old, and called {card:?}");
        is_current(card)
    });
    viewer.until_all("the map is full", is_current);
}

/// The part with `text`, for which every other screen waits for one more file.
fn waiting_part(text: &str) -> String {
    let wait = "if (location.pathname !== '/') await import(`/later${location.pathname}.js`);";
    format!("{wait}\n{}", part(text))
}

#[test]
fn a_save_ends_the_load_that_it_makes_stale_of_a_screen_with_a_picture() {
    let server = slow_server();
    for path in OTHERS {
        server.release(&slow(path));
    }
    let viewer = open_with(&server, MAIN);
    let before = viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();

    // Nobody knows these files yet, so that only the loads after the save wait for them. A file
    // that is known would hold the look at all screens as well.
    let files = OTHERS.map(|path| format!("/later{path}.js"));
    for file in &files {
        server.give(file, Some(String::new()));
    }
    server.hold(&files.each_ref().map(String::as_str));
    let save = |text: &str, number: usize| {
        server.give(PART, Some(waiting_part(text)));
        server.update(&format!("/part.js?t={number}"), &waiting_part(text));
    };
    let loads = |file: &String| server.worker_requests(file);
    save("four notes", 1);
    wait_until("a changed screen loads", || {
        files.iter().any(|file| loads(file) == 1)
    });
    save("five notes", 2);
    wait_until("its stale load ends and another one begins", || {
        files.iter().any(|file| loads(file) == 2)
    });
    for (name, card) in viewer.cards() {
        if name != "route:/" {
            assert_eq!(card.picture, before[&name].picture, "{name}");
            assert!(!is_current(&card), "{name}");
        }
    }
    for file in &files {
        server.release(file);
    }
    viewer.until_all("all have the last save", |card| {
        is_current(card) && viewer.picture(card).contains("five notes")
    });
}
