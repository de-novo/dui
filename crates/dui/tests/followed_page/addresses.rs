//! Screens whose address has a parameter.

use super::{
    developer_server::{Server, Viewer, is_current},
    routes::{PACKAGE, PAGE, wait_until},
};

/// The router gives `/` and `/tag/:tag` the same component.
const ROUTES: &str = r#"import { createBrowserRouter, RouterProvider } from "react-router";
import { createRoot } from "react-dom/client";
import { Home, Note } from "./pages";
const router = createBrowserRouter([
  { path: "/", element: <Home /> },
  { path: "/tag/:tag", element: <Home /> },
  { path: "/note/:id", element: <Note /> },
]);
createRoot(document.getElementById("root")!).render(<RouterProvider router={router} />);"#;
const PAGES: &str = r#"export function Home() { return <main>home</main>; }
export function Note() { return <main>note</main>; }"#;
const MAIN: &str = r##"const name = location.pathname.startsWith("/note/") ? "Note" : "Home";
document.querySelector("#root").innerHTML =
  `<main data-dui-component="src/pages.tsx#${name}">page of ${location.pathname}</main>`;"##;

#[test]
fn a_screen_with_a_parameter_opens_its_own_address_and_says_that_the_value_is_made_up() {
    let server = Server::default();
    server.give("/src/main.tsx", Some(MAIN.to_owned()));
    for path in ["/", "/tag/mock", "/note/mock"] {
        server.give(path, Some(PAGE.to_owned()));
    }
    let viewer = Viewer::over(
        &server,
        &[
            ("package.json", PACKAGE),
            ("index.html", PAGE),
            ("src/main.tsx", ROUTES),
            ("src/pages.tsx", PAGES),
        ],
    );
    let card = |screen: &str| viewer.cards().remove(screen);
    for (screen, address) in [
        ("route:/", "/"),
        ("route-template:/tag/:tag", "/tag/mock"),
        ("route-template:/note/:id", "/note/mock"),
    ] {
        wait_until(screen, || {
            card(screen).is_some_and(|card| is_current(&card))
        });
        let picture = viewer.picture(&card(screen).expect("card"));
        assert!(picture.contains(&format!("page of {address}")), "{picture}");
        let is_marked = picture.contains(&format!("mock: dui made up the value in {address}"));
        assert_eq!(is_marked, address != "/", "{picture}");
    }
}

#[test]
fn a_missing_relative_entry_can_open_the_requested_screen_behind_the_hash() {
    let viewer = relative_entry(
        r##"
        addEventListener("hashchange", () => {});
        const name = location.hash === "#/note/mock" ? "Note" : "Home";
        document.querySelector("#root").innerHTML =
          `<main data-dui-component="src/pages.tsx#${name}">page of ${location.hash}</main>`;
    "##,
    );
    let card = viewer.until("the hash route", is_current);
    assert!(viewer.picture(&card).contains("page of #/note/mock"));
}

#[test]
fn a_start_page_that_ignores_the_fragment_does_not_replace_a_missing_entry() {
    let viewer = relative_entry(
        r##"
        document.querySelector("#root").innerHTML =
          '<main data-dui-component="src/pages.tsx#Note">start page</main>';
    "##,
    );
    let card = viewer.until("the entry failure", |card| {
        card.condition == "failed" || is_current(card)
    });
    assert!(card.reason.contains("/note/main.js"), "{card:?}");
}

fn relative_entry(script: &str) -> Viewer {
    let server = Server::default();
    let page = PAGE
        .replace("<head>", r#"<head><base href="./">"#)
        .replace("/src/main.tsx", "main.js");
    for path in ["/", "/note/mock", "/tag/mock"] {
        server.give(path, Some(page.clone()));
    }
    server.give("/main.js", Some(script.into()));
    let viewer = Viewer::over(
        &server,
        &[
            ("package.json", PACKAGE),
            ("index.html", PAGE),
            ("src/main.tsx", ROUTES),
            ("src/pages.tsx", PAGES),
        ],
    );
    viewer.select("route-template:/note/:id");
    viewer
}
