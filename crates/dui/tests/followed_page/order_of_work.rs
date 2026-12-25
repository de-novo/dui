//! Which screens a save lets wait while the map fills.

use super::developer_server::{Server, Viewer, is_current, next};
use std::{
    thread,
    time::{Duration, Instant},
};

const OTHERS: [&str; 4] = ["/a", "/b", "/c", "/d"];
const PAGE: &str = r#"<!doctype html><html><head><title>Notes</title></head>
<body><div id="root"></div><script type="module" src="/src/main.tsx"></script></body></html>"#;
const MAIN: &str = "new EventSource('/events').onmessage = ({ data }) => import(data);
import('/part.js');";
const PACKAGE: &str = r#"{"name":"notes","dependencies":{"react":"19.0.0","react-dom":"19.0.0","react-router":"7.0.0"}}"#;
const ROUTES: &str = r#"import { createBrowserRouter, RouterProvider } from "react-router";
import { createRoot } from "react-dom/client";
import { Home, A, B, C, D } from "./pages";
const router = createBrowserRouter([
  { path: "/", element: <Home /> },
  { path: "/a", element: <A /> },
  { path: "/b", element: <B /> },
  { path: "/c", element: <C /> },
  { path: "/d", element: <D /> },
]);
createRoot(document.getElementById("root")!).render(<RouterProvider router={router} />);"#;
const PAGES: &str = r#"export function Home() { return <main>notes</main>; }
export function A() { return <main>notes</main>; }
export function B() { return <main>notes</main>; }
export function C() { return <main>notes</main>; }
export function D() { return <main>notes</main>; }"#;

/// A script that draws the page of its address with `text`.
fn part(text: &str) -> String {
    format!(
        "const name = location.pathname.slice(1).toUpperCase() || 'Home';
document.querySelector('#root').innerHTML =
  `<main data-dui-component=\"src/pages.tsx#${{name}}\">{text}</main>`;"
    )
}

fn wait_until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(60), "{what}");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_save_on_the_shown_screen_goes_before_every_first_picture_that_has_not_started() {
    let server = Server::default();
    server.give("/part.js", Some(part("three notes")));
    // The first ones that load for the map hang until the save was seen.
    server.hold(&OTHERS);
    for page in ["/"].iter().chain(&OTHERS) {
        server.give(page, Some(PAGE.to_owned()));
    }
    server.give("/src/main.tsx", Some(MAIN.to_owned()));
    let viewer = Viewer::over(
        &server,
        &[
            ("package.json", PACKAGE),
            ("index.html", PAGE),
            ("src/main.tsx", ROUTES),
            ("src/pages.tsx", PAGES),
        ],
    );
    let first = viewer.until("the shown page opens", is_current);
    server.wait_for_the_open_page();
    let started = || OTHERS.map(|other| server.questions(other));
    wait_until("others load for the map", || {
        started().iter().sum::<usize>() >= 2
    });
    let before = started();
    assert!(before.contains(&0), "some did not start: {before:?}");

    // The shown page takes longer for the save than the ones before it need for their first
    // picture, so that there is room for others that did not start.
    server.hold(&["/part.js?t=1"]);
    server.update("/part.js?t=1", &part("four notes"));
    wait_until("the shown page takes the save in", || {
        server.questions("/part.js?t=1") > 0
    });
    for other in OTHERS {
        server.release(other);
    }
    thread::sleep(Duration::from_secs(3));
    for (other, (before, now)) in OTHERS.iter().zip(before.iter().zip(started())) {
        assert!(*before > 0 || now == 0, "{other} went before the save");
    }

    server.release("/part.js?t=1");
    let saved = next(&viewer, "the save shows", &first);
    assert!(viewer.picture(&saved).contains("four notes"));
    let all = viewer.until_all("the map fills after it", is_current);
    assert_eq!(all.len(), 1 + OTHERS.len());
}
