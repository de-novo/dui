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

#[test]
fn a_loaded_page_supplies_the_first_link_without_crawling_or_mocking() {
    let server = Server::default();
    server.give("/src/main.tsx", Some(MAIN.to_owned()));
    let home = PAGE.replace("<body>",r#"<body><a href="https://example.invalid/tag/out"></a><a href="/tag/z?q=private#more"></a><a href="/tag/a"></a><a href="/note/42"></a>"#);
    server.give("/", Some(home));
    for path in ["/tag/z", "/note/42", "/tag/mock", "/note/mock"] {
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
    let cards = viewer.until_all("linked routes", is_current);
    assert_eq!(cards.len(), 3);
    for (screen, path) in [
        ("route-template:/tag/:tag", "/tag/z"),
        ("route-template:/note/:id", "/note/42"),
    ] {
        let picture = viewer.picture(&cards[screen]);
        assert!(
            picture.contains(&format!("page of {path}")),
            "{screen} did not open at {path}"
        );
        assert!(picture.contains(&format!("{path} from a link on /")));
        assert!(!picture.contains("mock: dui made up"));
    }
    let asked = server.asked.lock().expect("requests");
    assert!(
        asked
            .keys()
            .filter(|p| p.starts_with("/tag/") || p.starts_with("/note/"))
            .all(|p| p == "/tag/z" || p == "/note/42"),
        "{asked:?}"
    );
}

#[test]
fn astro_rest_cards_use_links_from_fixed_pages_without_a_build() {
    let server = Server::default();
    let page = |body: &str| {
        Some(format!(
            "<!doctype html><html><body><main>{body}</main></body></html>"
        ))
    };
    server.give(
        "/",
        page(r#"<a href="/posts/">Posts</a><a href="/posts/one/">One</a>"#),
    );
    server.give("/posts/", page("List"));
    server.give("/posts/one/", page("Article"));
    server.give("/tags", page(r#"<a href="/tags/rust/">Rust</a>"#));
    server.give("/tags/rust/", page("Tagged"));
    let dynamic = "---\nexport function getStaticPaths() { return []; }\n---\n<main>Source</main>";
    let viewer = Viewer::over(
        &server,
        &[
            ("package.json", r#"{"dependencies":{"astro":"^7.0.0"}}"#),
            ("src/pages/index.astro", "<main>Home</main>"),
            ("src/pages/posts/[...page].astro", dynamic),
            ("src/pages/posts/[...slug]/index.astro", dynamic),
            ("src/pages/tags/index.astro", "<main>Tags</main>"),
            ("src/pages/tags/[tag]/[...page].astro", dynamic),
        ],
    );
    let cards = viewer.until_all("linked Astro routes", |c| {
        is_current(c) || c.condition == "failed"
    });
    assert_eq!(cards.len(), 5);
    for (pattern, source) in [
        ("route:/posts/*page", "/posts/ from a link on /"),
        ("route:/posts/*slug", "/posts/one/ from a link on /"),
        ("route:/tags/:tag/*page", "/tags/rust/ from a link on /tags"),
    ] {
        let card = &cards[pattern];
        assert!(is_current(card), "{pattern} {card:?}");
        assert!(viewer.picture(card).contains(source), "{source}");
    }
}
