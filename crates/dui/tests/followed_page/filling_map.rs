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
    check_the_first_pictures(slow_server(), false);
}

#[test]
fn a_comparison_can_finish_during_each_first_application_request() {
    let server = slow_server();
    let paths = OTHERS.map(slow);
    for path in &paths {
        server.release(path);
    }
    server.hold_first_workers(&paths);
    check_the_first_pictures(server, false);
}

#[test]
fn each_first_load_has_a_real_source_save_and_an_independent_comparison() {
    let server = slow_server();
    let paths = OTHERS.map(slow);
    for path in &paths {
        server.release(path);
    }
    server.hold_first_workers(&paths);
    check_the_first_pictures(server, true);
}

#[test]
fn a_real_source_save_during_each_first_load_keeps_the_original_server() {
    check_the_first_pictures(slow_server(), true);
}

fn check_the_first_pictures(server: Server, on_disk: bool) {
    let viewer = open_with(&server, MAIN);
    let mut shown = viewer.until("the shown screen opens", is_current);
    server.wait_for_the_open_page();

    let source = "src/pages.tsx";
    let original = viewer.file(source);
    let home = "export function Home() { return <main>notes</main>; }";
    assert!(original.contains(home));
    let loads = |path: &&str| server.worker_requests(&slow(path));
    let mut waiting = OTHERS.to_vec();
    let mut save = 0;
    while !waiting.is_empty() {
        wait_until("another screen loads", || {
            waiting.iter().any(|path| loads(path) > 0)
        });
        let at = waiting.iter().position(|path| loads(path) > 0);
        let path = waiting.remove(at.expect("one that loads"));
        let name = format!("route:{path}");
        assert_eq!(loads(&path), 1, "already restarted {path}");

        // The shown page takes a save in, and all screens are compared with the new answers.
        save += 1;
        let text = format!("export const save = {save};");
        let asked = server.questions(OWN);
        let checks = server.comparisons(OWN);
        if on_disk {
            let replacement = format!(
                "export function Home() {{ return <main>{save} notes at home</main>; }}\n// edit {save}"
            );
            viewer.save_file(source, &original.replacen(home, &replacement, 1));
        }
        server.give(OWN, Some(text));
        server.update(
            &format!("{OWN}?t={save}"),
            &part(&format!("{save} notes at home")),
        );
        shown = next(&viewer, "the save shows", &shown);
        if on_disk {
            assert!(
                viewer
                    .picture(&shown)
                    .contains(&format!("{save} notes at home"))
            );
            assert!(server.worker_requests(&format!("{OWN}?t={save}")) > 0);
        }
        // Each look at all screens asks twice for a file that changed.
        wait_until("the screens are looked at", || {
            server.questions(OWN) >= asked + 2
                && (!on_disk || server.comparisons(OWN) >= checks + 2)
        });
        assert_eq!(loads(&path), 1, "restarted before release {path}");
        server.release(&slow(path));
        let card = viewer.until_all("its first picture", |card| {
            is_current(card) || card.picture.is_none()
        });
        assert_eq!(card.len(), 1 + OTHERS.len());
        wait_until("it has its first picture", || {
            let card = &viewer.cards()[&name];
            assert_eq!(loads(&path), 1, "restarted {path}: {card:?}");
            card.picture.is_some()
        });
        assert_eq!(loads(&path), 1, "a save ended the first load of {path}");
    }
    viewer.until_all("the map is full", is_current);
    for path in OTHERS {
        assert_eq!(loads(&path), 1, "late restart of {path}");
    }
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

/// Both workers have already read different versions of the same script.
#[test]
fn returning_home_during_a_retry_keeps_the_latest_picture() {
    for (first, drawn) in [("/old.js", false), ("/new.js", false), ("/new.js", true)] {
        retry_across_selection(first, drawn);
    }
}

fn retry_across_selection(first: &str, drawn: bool) {
    let server = Server::default();
    let target = "route:/a";
    let script = "/choice.js";
    let main = "new EventSource('/events').onmessage = ({ data }) => import(data);
        await import(location.pathname === '/a' ? '/choice.js' : '/part.js');";
    server.give(PART, Some(part("home notes")));
    server.give(script, Some("throw new Error('broken choice');".into()));
    let viewer = open_with(&server, main);
    viewer.until("home opens", is_current);
    wait_until("the first load fails", || {
        viewer.cards()[target].condition == "failed"
    });
    assert!(viewer.cards()[target].picture.is_none());
    server.wait_for_the_open_page();

    let version = |path: &str, text: &str| format!("await import('{path}');\n{}", part(text));
    server.give("/old.js", Some(String::new()));
    server.give("/new.js", Some(String::new()));
    server.hold(&["/old.js", "/new.js"]);
    server.give(script, Some(version("/old.js", "old notes")));
    server.update("/repair.js", &part("repaired home"));
    wait_until("the retry has the old script", || {
        server.worker_requests("/old.js") > 0
    });
    server.give(script, Some(version("/new.js", "new notes")));
    viewer.select(target);
    assert_eq!(viewer.live()["shown"], target);
    wait_until("the selection has the new script", || {
        server.worker_requests("/new.js") > 0
    });

    let release = |path: &str| {
        server.set_gate(Some(path));
        server.release(path);
        wait_until("the worker reaches the gate", || server.has_one_waiting());
        server.let_one_through();
        server.set_gate(None);
    };
    let fresh = |card: &super::developer_server::Card| {
        is_current(card) && viewer.picture(card).contains("new notes")
    };
    let accepted = drawn.then(|| {
        release(first);
        viewer.until("the selected picture is published", fresh)
    });
    viewer.select("route:/");
    assert_eq!(viewer.live()["shown"], "route:/");
    if !drawn {
        release(first);
    }
    release(if first == "/old.js" {
        "/new.js"
    } else {
        "/old.js"
    });
    server.wait_for_the_open_page();
    wait_until("the repaired picture survives the return", || {
        let card = &viewer.cards()[target];
        if let Some(before) = &accepted {
            assert_eq!(card.picture, before.picture);
        }
        fresh(card)
    });
    assert_eq!(viewer.live()["shown"], "route:/");
}
