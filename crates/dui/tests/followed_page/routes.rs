//! A project with several screens, each of which the same script draws.

use super::developer_server::{Server, Viewer};
use std::{
    thread,
    time::{Duration, Instant},
};

pub const OTHERS: [&str; 4] = ["/a", "/b", "/c", "/d"];
pub(super) const PAGE: &str = r#"<!doctype html><html><head><title>Notes</title></head>
<body><div id="root"></div><script type="module" src="/src/main.tsx"></script></body></html>"#;
const MAIN: &str = "new EventSource('/events').onmessage = ({ data }) => import(data);
import('/part.js');";
pub(super) const PACKAGE: &str = r#"{"name":"notes","dependencies":{"react":"19.0.0","react-dom":"19.0.0","react-router":"7.0.0"}}"#;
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
pub fn part(text: &str) -> String {
    format!(
        "const name = location.pathname.slice(1).toUpperCase() || 'Home';
document.querySelector('#root').innerHTML =
  `<main data-dui-component=\"src/pages.tsx#${{name}}\">{text}</main>`;"
    )
}

/// The viewer over the project, whose screens load `/part.js` from `server`.
pub fn open(server: &Server) -> Viewer {
    open_with(server, MAIN)
}

/// The same with `main` as what the server makes of the first script.
pub fn open_with(server: &Server, main: &str) -> Viewer {
    open_beside(server, main, &[])
}

/// The same for a project with `more` files.
pub fn open_beside(server: &Server, main: &str, more: &[(&str, &str)]) -> Viewer {
    for page in ["/"].iter().chain(&OTHERS) {
        server.give(page, Some(PAGE.to_owned()));
    }
    server.give("/src/main.tsx", Some(main.to_owned()));
    let files = [
        ("package.json", PACKAGE),
        ("index.html", PAGE),
        ("src/main.tsx", ROUTES),
        ("src/pages.tsx", PAGES),
    ];
    Viewer::over(server, &[&files, more].concat())
}

pub fn wait_until(what: &str, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < Duration::from_secs(60), "{what}");
        thread::sleep(Duration::from_millis(20));
    }
}
