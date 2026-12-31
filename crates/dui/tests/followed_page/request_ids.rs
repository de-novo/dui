//! Screens whose document the server writes anew for each request, with a number of the request in
//! it: which save makes the picture of one old that is not open.

use super::{
    developer_server::{Card, Server, Viewer, is_current},
    routes::{OTHERS, PACKAGE, part, wait_until},
};

const HOME: &str = "<!doctype html><html><head><title>Notes</title></head>
<body><div id=\"root\"></div><script type=\"module\" src=\"/main.js\"></script></body></html>";
const LISTENS: &str = "new EventSource('/events').onmessage = ({ data }) => import(data);
import('/part.js');";
const ROUTES: &str = r#"import { createBrowserRouter, RouterProvider } from "react-router";
import { createRoot } from "react-dom/client";
import { Home, A } from "./pages";
const router = createBrowserRouter([
  { path: "/", element: <Home /> },
  { path: "/a", element: <A /> },
]);
createRoot(document.getElementById("root")!).render(<RouterProvider router={router} />);"#;
const PAGES: &str = "export function Home() { return <main>notes</main>; }
export function A() { return <main>notes</main>; }";
/// The screen that is not open, its document, and the script that only its page loads.
const OTHER: &str = "route:/a";
const DOCUMENT: &str = OTHERS[0];
const SCRIPT: &str = "/a.js";

/// The document of the other screen with this `title`, and what the server adds to each answer.
fn document(title: &str, of_the_request: &str) -> Option<String> {
    Some(format!(
        "<!doctype html><html><head><title>Notes</title></head><body data-request=\"{of_the_request}\">\
         <h1>{title}</h1><script type=\"module\" src=\"{SCRIPT}\"></script></body></html>"
    ))
}

/// The viewer with all pictures, and the first screen open.
fn open(server: &Server, of_the_request: &str) -> Viewer {
    server.give("/", Some(HOME.to_owned()));
    server.give("/main.js", Some(LISTENS.to_owned()));
    server.give("/part.js", Some(part("notes")));
    server.give(DOCUMENT, document("old title", of_the_request));
    server.give(SCRIPT, Some("export {};".to_owned()));
    let viewer = Viewer::over(
        server,
        &[
            ("package.json", PACKAGE),
            ("index.html", HOME),
            ("src/main.tsx", ROUTES),
            ("src/pages.tsx", PAGES),
        ],
    );
    viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();
    viewer
}

/// The open page hears something, and dui looks at all screens for it.
fn look(server: &Server, viewer: &Viewer, number: usize) {
    let before = server.questions(DOCUMENT);
    server.update(
        &format!("/news{number}.js"),
        &part(&format!("news {number}")),
    );
    wait_until("dui looks at all screens", || {
        server.questions(DOCUMENT) >= before + 2
    });
    viewer.until_all("all screens have had their turn", is_current);
}

fn other(viewer: &Viewer) -> Card {
    viewer.cards()[OTHER].clone()
}

fn shows(viewer: &Viewer, title: &str) -> bool {
    let card = other(viewer);
    is_current(&card) && viewer.picture(&card).contains(title)
}

fn save(viewer: &Viewer, number: usize) {
    viewer.save_file("src/pages.tsx", &format!("{PAGES}\n// {number}"));
}

#[test]
fn a_save_shows_on_a_screen_that_is_not_open() {
    let server = Server::default();
    let viewer = open(&server, "{{number}}");
    for number in 1..=2 {
        let title = format!("title {number} of the save");
        server.give(DOCUMENT, document(&title, "{{number}}"));
        save(&viewer, number);
        server.update(&format!("/news{number}.js"), &part("news"));
        wait_until("the other screen shows the save", || shows(&viewer, &title));
    }
}

#[test]
fn without_a_save_no_look_draws_a_screen_again() {
    for of_the_request in ["{{number}}", "{{number}} {{words}}"] {
        let server = Server::default();
        let viewer = open(&server, of_the_request);
        let (loads, card) = (server.worker_requests(SCRIPT), other(&viewer));
        // The time of day in a page changes by itself as well.
        server.give(DOCUMENT, document("later title", of_the_request));
        for number in 1..=4 {
            look(&server, &viewer, number);
        }
        assert_eq!(server.worker_requests(SCRIPT), loads, "{of_the_request}");
        assert_eq!(other(&viewer).picture, card.picture, "{of_the_request}");
    }
}

#[test]
fn a_save_that_changes_only_what_differs_by_itself_draws_nothing() {
    let server = Server::default();
    let viewer = open(&server, "{{number}}");
    look(&server, &viewer, 1);
    let loads = server.worker_requests(SCRIPT);
    save(&viewer, 1);
    for number in 2..=5 {
        look(&server, &viewer, number);
    }
    assert_eq!(server.worker_requests(SCRIPT), loads);
    assert!(shows(&viewer, "old title"));
}

#[test]
fn a_page_that_nobody_can_compare_says_so_after_a_save_and_is_drawn_again() {
    let server = Server::default();
    let of_the_request = "{{number}} {{words}}";
    let viewer = open(&server, of_the_request);
    look(&server, &viewer, 1);
    server.hold(&[SCRIPT]);
    server.give(DOCUMENT, document("new title", of_the_request));
    save(&viewer, 1);
    server.update("/news2.js", &part("news 2"));
    wait_until("the card says that it can be old", || {
        other(&viewer).condition == "unbuilt"
    });
    assert!(other(&viewer).reason.contains("cannot tell"));
    server.release(SCRIPT);
    wait_until("the other screen shows the save", || {
        shows(&viewer, "new title")
    });
    // The first word of the server can have come after the page was read again.
    look(&server, &viewer, 3);
    look(&server, &viewer, 4);
    let loads = server.worker_requests(SCRIPT);
    for number in 5..=7 {
        look(&server, &viewer, number);
    }
    assert_eq!(
        server.worker_requests(SCRIPT),
        loads,
        "one save is one turn"
    );
}

/// One save gives a server component another utility class and another text. The build no longer
/// writes the old class into the stylesheet, which reaches the page that dui keeps for the card.
#[test]
fn a_save_that_changes_a_document_and_its_stylesheet_shows_both_on_a_screen_that_is_not_open() {
    let page = |title: &str, class: &str| {
        Some(format!(
            "<!doctype html><html><head><title>Notes</title><link rel=\"stylesheet\" href=\"/app.css\">\
             </head><body data-request=\"{{{{number}}}}\"><h1 class=\"{class}\">{title}</h1>\
             <script type=\"module\" src=\"{SCRIPT}\"></script></body></html>"
        ))
    };
    let sheet = |class: &str, size: u8| Some(format!(".{class} {{ margin-top: {size}px }}"));
    let server = Server::default();
    server.give("/app.css", sheet("mt-4", 16));
    // All pages of the application share it.
    let link = "<link rel=\"stylesheet\" href=\"/app.css\"></head>";
    let home = HOME.replace("</head>", link);
    server.give("/", Some(home.clone()));
    server.give("/main.js", Some(LISTENS.to_owned()));
    server.give("/part.js", Some(part("notes")));
    server.give(DOCUMENT, page("old title", "mt-4"));
    server.give(SCRIPT, Some("export {};".to_owned()));
    let viewer = Viewer::over(
        &server,
        &[
            ("package.json", PACKAGE),
            ("index.html", &home),
            ("app.css", ".mt-4 { margin-top: 16px }"),
            ("src/main.tsx", ROUTES),
            ("src/pages.tsx", PAGES),
        ],
    );
    viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();
    look(&server, &viewer, 1);
    let before = other(&viewer).picture;
    server.give("/app.css", sheet("mt-8", 32));
    server.give(DOCUMENT, page("new title", "mt-8"));
    save(&viewer, 1);
    // The open page takes the new stylesheet in without a reload, as with hot reload.
    server.give("/app.css?t=2", sheet("mt-8", 32));
    let swap = "document.querySelector('link').href = '/app.css?t=2';";
    server.update("/news2.js", &format!("{}\n{swap}", part("news 2")));
    wait_until("the other screen is drawn again", || {
        let card = other(&viewer);
        card.picture != before && is_current(&card)
    });
    let started = std::time::Instant::now();
    let mut old = 0;
    while started.elapsed().as_secs() < 30 && !shows(&viewer, "new title") {
        old += usize::from(shows(&viewer, "old title"));
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let took = started.elapsed();
    let ends_right = shows(&viewer, "new title");
    assert!(
        old == 0,
        "called current {old} times with the old title in {took:?}; right at the end: {ends_right}"
    );
}
