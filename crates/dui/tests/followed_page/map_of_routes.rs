//! What becomes of the map when the routes of the app change while the server runs.

use super::{
    developer_server::{Server, Viewer, is_current},
    routes::{open, part, wait_until},
};
use std::{
    collections::BTreeMap,
    thread,
    time::{Duration, Instant},
};

const ROUTES: &str = "src/main.tsx";
const PAGES: &str = "src/pages.tsx";
const A: &str = "{ path: \"/a\", element: <A /> },";
/// How long a save takes at most until its screens show.
const LIMIT: Duration = Duration::from_secs(10);

fn drawn(server: &Server) -> Viewer {
    server.give("/part.js", Some(part("notes")));
    let page = r#"<!doctype html><html><body><div id="root"></div><script type="module" src="/src/main.tsx"></script></body></html>"#;
    for path in ["/new", "/z"] {
        server.give(path, Some(page.to_owned()));
    }
    let viewer = open(server);
    viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();
    viewer
}

/// Saves the routes with `new` in the place of `old`.
fn reroute(viewer: &Viewer, old: &str, new: &str) -> Instant {
    let routes = viewer.file(ROUTES);
    assert!(routes.contains(old));
    viewer.save_file(ROUTES, &routes.replace(old, new));
    Instant::now()
}

fn has(viewer: &Viewer, screen: &str) -> bool {
    viewer.map().0.contains(screen)
}

#[test]
fn a_new_screen_has_its_links_and_its_picture_within_ten_seconds() {
    let server = Server::default();
    let viewer = drawn(&server);
    let pictures = || -> BTreeMap<String, Option<u64>> {
        let cards = viewer.cards().into_iter();
        cards.map(|(name, card)| (name, card.picture)).collect()
    };
    let before = pictures();
    // Its page leads to another one.
    let pages = viewer.file(PAGES);
    let page = "export function New() { return <main><Link to=\"/b\">b</Link></main>; }";
    let import = "import { Link } from \"react-router\";";
    viewer.save_file(PAGES, &format!("{import}\n{pages}\n{page}"));
    reroute(&viewer, "import { Home,", "import { New, Home,");
    let added = format!("{A} {{ path: \"/new\", element: <New /> }},");
    let saved = reroute(&viewer, A, &added);

    let current = || {
        let cards = viewer.cards();
        cards.get("route:/new").is_some_and(is_current)
    };
    while !current() {
        assert!(saved.elapsed() < LIMIT, "{:?}", viewer.cards());
        thread::sleep(Duration::from_millis(50));
    }
    let (screens, gone, links) = viewer.map();
    assert!(screens.contains("route:/new") && gone.is_empty());
    assert!(links.contains("route:/new -> route:/b"), "{links:?}");
    let mut after = pictures();
    after.remove("route:/new");
    assert_eq!(after, before, "nothing happens to the others");
}

#[test]
fn a_removed_screen_goes_and_a_renamed_one_gives_its_place_to_the_new_one() {
    let server = Server::default();
    let viewer = drawn(&server);
    let saved = reroute(&viewer, A, "{ path: \"/z\", element: <A /> },");
    wait_until("the screen has its new name", || has(&viewer, "route:/z"));
    assert!(saved.elapsed() < LIMIT, "{:?}", saved.elapsed());
    let (_, gone, _) = viewer.map();
    assert!(gone.contains("route:/a"), "{gone:?}");
    assert!(!viewer.cards().contains_key("route:/a"));

    let saved = reroute(&viewer, "{ path: \"/z\", element: <A /> },", "");
    wait_until("the screen is gone", || !has(&viewer, "route:/z"));
    assert!(saved.elapsed() < LIMIT, "{:?}", saved.elapsed());
    assert!(viewer.map().1.contains("route:/z"));
    // It comes back as if it had not been away.
    reroute(&viewer, "{ path: \"/b\"", &format!("{A} {{ path: \"/b\""));
    wait_until("the screen is back", || has(&viewer, "route:/a"));
    assert!(!viewer.map().1.contains("route:/a"));
}

#[test]
fn a_mistake_takes_no_screen_away() {
    let server = Server::default();
    let viewer = drawn(&server);
    let before = viewer.map();
    let routes = viewer.file(ROUTES);
    // Half of the routes are written again.
    viewer.save_file(ROUTES, &routes.replace(A, "{ path: \"/a\", elem"));
    let sources = || viewer.sources();
    wait_until("the mistake is read", || sources().contains("parse-error"));
    assert_eq!(viewer.map(), before);
    viewer.save_file(ROUTES, "import { nothing } from \"./not-there\";");
    wait_until("the lost file is missed", || {
        sources().contains("unresolved-import")
    });
    assert_eq!(viewer.map(), before);

    viewer.save_file(ROUTES, &routes.replace(A, ""));
    wait_until("the repair takes one away", || !has(&viewer, "route:/a"));
}
