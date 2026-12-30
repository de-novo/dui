//! An Angular project, whose own server compiles it. Its map comes from the routes of the router.

use super::{
    developer_server::{Server, Viewer, is_current, next},
    routes::{open_with, part, wait_until},
};
use std::{thread, time::Duration};

const PAGE: &str = r#"<!doctype html><html><head><title>Shop</title></head>
<body><app-root></app-root><script type="module" src="/main.js"></script></body></html>"#;
/// The router of Angular writes the path that it opened, and listens to fragments as well.
const MAIN: &str = r#"window.addEventListener("popstate", () => {});
window.addEventListener("hashchange", () => {});
const { pathname } = location;
history.replaceState({ navigationId: 1 }, "", pathname);
document.querySelector("app-root").innerHTML = `<h1>page of ${pathname}</h1>`;"#;
const PACKAGE: &str =
    r#"{"private":true,"type":"module","dependencies":{"@angular/router":"0.0.0"}}"#;
const CONFIG: &str = r#"import { routes } from "./app.routes";
declare function provideRouter(input: unknown): unknown;
export const appConfig = { providers: [provideRouter(routes)] };
"#;
const ROUTES_FILE: &str = "src/app/app.routes.ts";
const ROUTES: &str = r#"const home = () => import("./home.component").then((m) => m.HomeComponent);
const login = () => import("./login.component").then((m) => m.LoginComponent);
export const routes = [
  { path: "", loadComponent: home },
  { path: "login", loadComponent: login },
];
"#;

#[test]
fn the_pages_of_an_angular_server_are_drawn_and_a_new_route_joins_them() {
    let server = Server::default();
    server.give("/main.js", Some(MAIN.to_owned()));
    for path in ["/", "/login", "/register"] {
        server.give(path, Some(PAGE.to_owned()));
    }
    let viewer = Viewer::over_with_packages(
        &server,
        &[
            ("package.json", PACKAGE),
            ("src/app/app.config.ts", CONFIG),
            (ROUTES_FILE, ROUTES),
            (
                "src/app/home.component.ts",
                "export class HomeComponent {}\n",
            ),
            (
                "src/app/login.component.ts",
                "export class LoginComponent {}\n",
            ),
        ],
    );
    let cards = viewer.until_all("both pages show", is_current);
    assert_eq!(cards.len(), 2, "{cards:?}");
    for path in ["/", "/login"] {
        let picture = viewer.picture(&cards[&format!("route:{path}")]);
        assert!(picture.contains(&format!("page of {path}")), "{picture}");
    }

    let login = "  { path: \"login\", loadComponent: login },\n";
    let more = format!("{login}{}", login.replace("\"login\"", "\"register\""));
    viewer.save_file(ROUTES_FILE, &ROUTES.replace(login, &more));
    let new = || viewer.cards().remove("route:/register");
    wait_until("the new route shows", || {
        new().is_some_and(|card| is_current(&card))
    });
    let picture = viewer.picture(&new().expect("card"));
    assert!(picture.contains("page of /register"), "{picture}");
    assert_eq!(viewer.cards().len(), 3);
}

/// The server of Angular keeps the new template of a component and tells the open pages its name and
/// the time. It drops all templates as soon as anybody asks for a document.
#[test]
fn a_saved_template_shows_although_a_question_for_a_document_drops_it() {
    let server = Server::default();
    server.give("/part.js", Some(part("three notes")));
    let viewer = open_with(
        &server,
        r#"new EventSource("/events").onmessage = ({ data }) => {
  const { id, timestamp } = JSON.parse(data);
  import(`/@ng/component?c=${id}&t=${timestamp}`);
};
import("/part.js");"#,
    );
    let mut card = viewer.until_all("the map fills", is_current)["route:/"].clone();
    server.wait_for_the_open_page();
    for save in 1..=3 {
        let update = format!("/@ng/component?c=Notes&t={save}");
        let text = format!("template {save}");
        server.give("/part.js", Some(part(&text)));
        server.keep_update(&update, part(&text));
        // The page asks for it and gets the answer late, as from a busy server.
        server.hold(&[&update]);
        let documents = server.questions("/");
        server.tell(&format!(r#"{{"id":"Notes","timestamp":{save}}}"#));
        wait_until("the page asks for the template", || {
            server.worker_requests(&update) > 0
        });
        thread::sleep(Duration::from_secs(1));
        assert_eq!(server.questions("/"), documents, "save {save}");
        server.release(&update);
        card = next(&viewer, "the template shows", &card);
        assert!(viewer.picture(&card).contains(&text), "save {save}");
        viewer.until_all("the other pages have it", |other| {
            is_current(other) && viewer.picture(other).contains(&text)
        });
    }
}
