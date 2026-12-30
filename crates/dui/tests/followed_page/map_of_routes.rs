//! What becomes of the map when the routes of the app change while the server runs.

use super::{
    developer_server::{Server, Viewer, is_current},
    routes::{OTHERS, PAGE, open, part, wait_until},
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
    for path in ["/new", "/z"] {
        server.give(path, Some(PAGE.to_owned()));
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
fn a_new_route_loads_while_both_old_documents_are_held() {
    let server = Server::default();
    server.give("/part.js", Some(part("notes")));
    server.give("/new", Some(PAGE.to_owned()));
    server.hold(&OTHERS);
    let viewer = open(&server);
    viewer.until("the selected screen opens", is_current);
    // Neither loader has received its first document. Stay at this size
    // so a new viewport cannot provide another pair of loader threads.
    wait_until("both loaders are waiting for HTML", || {
        OTHERS
            .iter()
            .filter(|path| server.questions(path) > 0)
            .count()
            >= 2
    });
    let added = format!("{A} {{ path: \"/new\", element: <A /> }},");
    let saved = reroute(&viewer, A, &added);
    let mut cards = viewer.cards();
    while saved.elapsed() < LIMIT && !cards.get("route:/new").is_some_and(is_current) {
        thread::sleep(Duration::from_millis(50));
        cards = viewer.cards();
    }
    let elapsed = saved.elapsed();
    let asked = server.questions("/new");
    for path in OTHERS {
        server.release(path);
    }
    assert!(
        asked > 0,
        "new document never requested in {elapsed:?}: {cards:?}"
    );
    assert!(
        elapsed < LIMIT
            && cards
                .get("route:/new")
                .is_some_and(|card| is_current(card) && card.picture.is_some()),
        "no current picture in {elapsed:?}: {cards:?}"
    );
    viewer.until_all("the interrupted routes load again", is_current);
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
    // A transient name disappears from the latest snapshot. Only the
    // original archive needs an explicit removal notice.
    assert_eq!(viewer.map().1, ["route:/a".to_owned()].into());
    assert!(!viewer.cards().contains_key("route:/z"));
    let fresh = viewer.live_at(610);
    let cards = fresh["screens"].as_array().expect("screens");
    assert!(cards.iter().all(|card| card["screen"] != "route:/z"));
    // It comes back as if it had not been away.
    reroute(&viewer, "{ path: \"/b\"", &format!("{A} {{ path: \"/b\""));
    wait_until("the screen is back", || has(&viewer, "route:/a"));
    assert!(!viewer.map().1.contains("route:/a"));
}

#[test]
fn a_paused_size_reopens_the_replacement_of_its_selected_route() {
    let server = Server::default();
    let viewer = drawn(&server);
    let screen = "route:/a";
    viewer.select(screen);
    let first = viewer.until("original selection", is_current);
    let routes = viewer.file(ROUTES);
    // Moving a window keeps its selected page alive at the old size, but
    // an intervening removal must end even that page.
    let other = || {
        let answer = viewer.live_at(750);
        let cards = answer["screens"].as_array().expect("screens");
        cards.iter().find(|card| card["screen"] == screen).cloned()
    };
    wait_until("the other size opens", || {
        other().is_some_and(|card| card["condition"] == "current")
    });
    viewer.save_file(ROUTES, &routes.replace(A, ""));
    wait_until("the route was removed", || other().is_none());
    server.give("/a", Some(PAGE.replace("/src/main.tsx", "/reopened.js")));
    server.give("/reopened.js", Some(part("the new route")));
    viewer.save_file(ROUTES, &routes);
    wait_until("the replacement opens in the other size", || {
        other().is_some_and(|card| card["condition"] == "current")
    });
    let opened = server.worker_requests("/reopened.js");
    let back = Instant::now();
    loop {
        let card = viewer.card();
        if is_current(&card) {
            assert_ne!(first.picture, card.picture);
            assert!(server.worker_requests("/reopened.js") > opened);
            break;
        }
        assert!(back.elapsed() < LIMIT, "replacement stayed {card:?}");
        thread::sleep(Duration::from_millis(50));
    }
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

#[test]
fn a_new_route_appears_after_the_page_source_gets_shorter() {
    let server = Server::default();
    let viewer = drawn(&server);
    let pages = viewer.file(PAGES);
    viewer.save_file(PAGES, &pages.replace("notes", "hi"));
    let added = format!("{A} {{ path: \"/new\", element: <D /> }},");
    reroute(&viewer, A, &added);
    wait_until("the new route joins the map", || has(&viewer, "route:/new"));
}
