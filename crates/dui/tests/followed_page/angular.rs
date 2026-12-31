//! An Angular project, whose own server compiles it. Its map comes from the routes of the router.

use super::{
    developer_server::{Card, Server, Viewer, is_current, next},
    routes::{open_beside, part, wait_until},
};
use std::{
    thread,
    time::{Duration, Instant},
};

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
/// the time. It drops all templates as soon as anybody asks for a document. A page asks for its
/// templates once at the start, and gets nothing.
const TEMPLATES: &str = r#"const load = (time) => import(`/@ng/component?c=Notes&t=${time}`);
new EventSource("/events").onmessage = ({ data }) => load(data);
load(0);
import("/part.js");"#;

struct Notes {
    server: Server,
    viewer: Viewer,
    card: Card,
}

impl Notes {
    fn open() -> Self {
        Self::open_beside(&[])
    }

    fn open_beside(files: &[(&str, &str)]) -> Self {
        Self::open_from(Server::default(), files)
    }

    fn open_from(server: Server, files: &[(&str, &str)]) -> Self {
        server.give("/part.js", Some(part("three notes")));
        server.give(&template(0), Some(String::new()));
        let viewer = open_beside(&server, TEMPLATES, files);
        let card = viewer.until_all("the map fills", is_current)["route:/"].clone();
        server.wait_for_the_open_page();
        Self {
            server,
            viewer,
            card,
        }
    }

    /// Saves the template and lets the server build it. The page asks for it and has no answer yet.
    fn save(&self, time: usize) -> String {
        self.server.hold(&[&template(time)]);
        let text = self.save_unheard(time);
        wait_until("the page asks for the template", || {
            self.server.worker_requests(&template(time)) > 0
        });
        text
    }

    /// The same when no page may be open to hear of it.
    fn save_unheard(&self, time: usize) -> String {
        self.write(time);
        self.build(time)
    }

    fn write(&self, time: usize) {
        let text = format!("<p>template {time}</p>");
        self.viewer.save_file("src/notes.html", &text);
    }

    /// The server takes a while for what was saved, and tells the open pages.
    fn build(&self, time: usize) -> String {
        let text = format!("template {time}");
        thread::sleep(BUILD);
        wait_until("the questions before the save are over", || {
            !self.server.replying()
        });
        self.server.give("/part.js", Some(part(&text)));
        self.server
            .announce_update(&template(time), part(&text), &time.to_string());
        text
    }

    /// Lets the page have nothing for the template, as after a look of somebody at a document.
    fn lose(&self, time: usize) {
        self.server.give(&template(time), Some(String::new()));
        self.server.release(&template(time));
    }

    /// Waits until the card says that its picture is old. It keeps that picture.
    fn waits(&self) {
        let card = self.viewer.until("the card waits", |card| {
            card.condition != "current" || card.picture != self.card.picture
        });
        assert_eq!(card.condition, "loading");
        assert_eq!(card.picture, self.card.picture);
    }

    /// How often the processes of the pages asked for a document themselves.
    fn documents_of_pages(&self) -> usize {
        let screens = self.viewer.cards().into_keys();
        let asked = screens.map(|name| {
            let path = name.trim_start_matches("route:").to_owned();
            self.server.worker_requests(&path)
        });
        asked.sum()
    }
}

const BUILD: Duration = Duration::from_millis(500);

fn template(time: usize) -> String {
    format!("/@ng/component?c=Notes&t={time}")
}

/// The browser of the developer asks for the template at another time than the page of dui, so no
/// question for a document may come for a while after the word.
#[test]
fn no_document_is_asked_for_while_a_browser_may_still_need_the_template() {
    let mut notes = Notes::open();
    let by_pages = notes.documents_of_pages();
    for time in 1..=3 {
        let text = notes.save(time);
        notes.server.release(&template(time));
        let (server, viewer) = (&notes.server, &notes.viewer);
        notes.card = next(viewer, "the template shows", &notes.card);
        assert!(viewer.picture(&notes.card).contains(&text), "save {time}");
        viewer.until_all("the other pages have it", |other| {
            is_current(other) && viewer.picture(other).contains(&text)
        });
        let soonest = server.soonest_document().expect("the others loaded again");
        assert!(soonest >= Duration::from_secs(1), "{soonest:?}");
        // Their processes start long after dui looked for saves, so they do not ask themselves.
        assert_eq!(notes.documents_of_pages(), by_pages, "save {time}");
    }
}

#[test]
fn a_page_that_got_nothing_for_an_announced_template_is_not_called_current() {
    let notes = Notes::open();
    let text = notes.save(1);
    notes.lose(1);
    notes.waits();
    let card = next(&notes.viewer, "the template shows", &notes.card);
    assert!(notes.viewer.picture(&card).contains(&text));
}

/// The page that finds out what the server has is a question for a document as well.
#[test]
fn another_save_while_the_page_waits_for_silence_starts_the_wait_again() {
    let notes = Notes::open();
    notes.save(1);
    notes.lose(1);
    notes.waits();
    let last = notes.save_unheard(2);
    let card = notes.viewer.until("the last template shows", is_current);
    assert!(notes.viewer.picture(&card).contains(&last));
    let soonest = notes.server.soonest_document().expect("a fresh page");
    assert!(soonest >= Duration::from_secs(1), "{soonest:?}");
}

/// The word of the server comes through the page that waits for it to be over.
#[test]
fn a_page_that_opens_beside_a_save_hears_the_word_while_it_waits() {
    const EVENTS: &str = "/events";
    let notes = Notes::open();
    let (server, viewer) = (&notes.server, &notes.viewer);
    let before = ["/part.js", EVENTS].map(|path| server.worker_requests(path));
    server.hold(&[EVENTS]);
    viewer.select("route:/a");
    wait_until("the page opens", || {
        let now = ["/part.js", EVENTS].map(|path| server.worker_requests(path));
        now[0] > before[0] && now[1] > before[1]
    });
    notes.write(1);
    let saved = Instant::now();
    server.release(EVENTS);
    let text = notes.build(1);
    viewer.until("the template shows", |card| {
        is_current(card) && viewer.picture(card).contains(&text)
    });
    // Without the word it would wait for ten seconds before it even asks.
    let took = saved.elapsed();
    assert!(took < Duration::from_secs(8), "{took:?}");
    let soonest = server.soonest_document().expect("a question");
    assert!(soonest >= Duration::from_secs(1), "{soonest:?}");
}

/// A save can come during the first questions, before any page tells what kind of server it is.
#[test]
fn the_files_of_the_project_tell_of_such_a_server_before_the_first_page() {
    let notes = Notes::open_beside(&[("angular.json", "{}")]);
    assert_eq!(notes.documents_of_pages(), 0);
}

/// The load that checks what the open page took in is a question for a document as well. It would
/// come a moment after the word of the update.
#[test]
fn a_fresh_load_after_a_save_leaves_the_template_to_the_browser() {
    let server = Server::default();
    server.load_afresh_after(Duration::from_millis(1));
    let notes = Notes::open_from(server, &[]);
    for time in 1..=2 {
        let text = notes.save(time);
        notes.server.release(&template(time));
        let shows = |card: &Card| notes.viewer.picture(card).contains(&text);
        notes
            .viewer
            .until("the open page has the template", |card| {
                card.condition == "checking" && shows(card)
            });
        if time == 1 {
            // The next save comes while that load waits, and it waits for this one as well.
            continue;
        }
        notes.viewer.until("the fresh load decides", |card| {
            card.condition == "current" && shows(card)
        });
        let soonest = notes.server.soonest_document().expect("a fresh load");
        assert!(soonest >= Duration::from_secs(1), "{soonest:?}");
    }
}
