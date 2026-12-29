//! What the sources say of the screens while the pictures of the server follow a save.

use super::{
    developer_server::{Server, Viewer, is_current},
    routes::{PAGE, open, part, wait_until},
};
use std::{
    thread,
    time::{Duration, Instant},
};

const PART: &str = "/part.js";
const ROUTES: &str = "src/main.tsx";
const PAGES: &str = "src/pages.tsx";

fn drawn(server: &Server) -> Viewer {
    server.give(PART, Some(part("notes")));
    let viewer = open(server);
    viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();
    viewer
}

fn place(viewer: &Viewer) -> String {
    viewer.place("route:/a")
}

#[test]
fn a_new_route_is_in_the_sources_within_ten_seconds_while_saves_never_stop() {
    let server = Server::default();
    server.give("/new", Some(PAGE.to_owned()));
    let viewer = drawn(&server);
    assert!(!viewer.sources().contains("route:/new"));
    let routes = viewer.file(ROUTES);
    let element = "{ path: \"/a\", element: <A /> },";
    let route = "{ path: \"/new\", element: <A /> },";
    assert!(routes.contains(element));
    viewer.save_file(
        ROUTES,
        &routes.replace(element, &format!("{element}{route}")),
    );
    let saved = Instant::now();
    let mut number = 0;
    loop {
        let cards = viewer.cards();
        if let Some(new) = cards.get("route:/new")
            && new.picture.is_some()
            && viewer.sources().contains("route:/new")
            && viewer.picture(new).contains("notes")
        {
            break;
        }
        assert!(
            saved.elapsed() < Duration::from_secs(10),
            "{number} saves, card {:?}, source known {}, page requests {}",
            cards.get("route:/new"),
            viewer.sources().contains("route:/new"),
            server.worker_requests("/new"),
        );
        number += 1;
        viewer.save_file("src/other.ts", &format!("export const other = {number};"));
        server.update(PART, &part(&format!("{number} notes")));
        thread::sleep(Duration::from_millis(300));
    }
    assert!(number > 0);
    assert!(saved.elapsed() < Duration::from_secs(10), "{number} saves");
    server.update(PART, &part("final notes"));
    wait_until("the new route shows the last save after the burst", || {
        viewer
            .cards()
            .get("route:/new")
            .is_some_and(|card| is_current(card) && viewer.picture(card).contains("final notes"))
    });
}

#[test]
fn a_screen_has_no_line_while_its_file_is_newer_than_what_is_known_of_it() {
    let server = Server::default();
    let viewer = drawn(&server);
    let before = viewer.cards().remove("route:/a").expect("the screen");
    let file = format!("{PAGES}:");
    assert_eq!(place(&viewer), format!("{file}2:8"));
    // The server has nothing to say about it.
    viewer.save_file(PAGES, &format!("\n\n{}", viewer.file(PAGES)));
    wait_until("the save is seen", || place(&viewer) == PAGES);
    wait_until("the save is analysed", || {
        place(&viewer) == format!("{file}4:8")
    });
    let after = viewer.cards().remove("route:/a").expect("the screen");
    assert_eq!(after.picture, before.picture, "it is the same picture");
}
