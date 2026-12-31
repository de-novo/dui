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
/// A file of the project that git ignores.
const GENERATED: &str = "generated/title.txt";

/// The document of the other screen with this `title`, and what the server adds to each answer.
fn document(title: &str, of_the_request: &str) -> Option<String> {
    Some(format!(
        "<!doctype html><html><head><title>Notes</title></head><body data-request=\"{of_the_request}\">\
         <h1>{title}</h1><script type=\"module\" src=\"{SCRIPT}\"></script></body></html>"
    ))
}

/// The viewer with all pictures, and the first screen open.
fn open(server: &Server, of_the_request: &str) -> Viewer {
    open_with(server, "old title", of_the_request)
}

fn open_with(server: &Server, title: &str, of_the_request: &str) -> Viewer {
    server.give("/", Some(HOME.to_owned()));
    server.give("/main.js", Some(LISTENS.to_owned()));
    server.give("/part.js", Some(part("notes")));
    server.give(DOCUMENT, document(title, of_the_request));
    server.give(SCRIPT, Some("export {};".to_owned()));
    let viewer = Viewer::over(
        server,
        &[
            ("package.json", PACKAGE),
            ("index.html", HOME),
            ("src/main.tsx", ROUTES),
            ("src/pages.tsx", PAGES),
            (".gitignore", "generated/\n"),
            (GENERATED, "old title"),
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
    for (title, later, of_the_request) in [
        ("visit {{number}}", "visit {{number}}", "{{number}}"),
        // Two answers in a row have the same time, most of the time.
        ("at {{second}}", "at {{second}}", "{{number}}"),
        ("old title", "later title", "{{number}} {{words}}"),
    ] {
        let server = Server::default();
        let viewer = open_with(&server, title, of_the_request);
        let (loads, card) = (server.worker_requests(SCRIPT), other(&viewer));
        server.give(DOCUMENT, document(later, of_the_request));
        for number in 1..=5 {
            look(&server, &viewer, number);
        }
        assert_eq!(server.worker_requests(SCRIPT), loads, "{later}");
        assert_eq!(other(&viewer).picture, card.picture, "{later}");
    }
}

/// The server sends another text, and the open page hears something else.
fn change_unsaved(server: &Server, title: &str, number: usize) {
    server.give(DOCUMENT, document(title, "{{number}}"));
    server.update(
        &format!("/news{number}.js"),
        &part(&format!("news {number}")),
    );
}

#[test]
fn a_text_that_changes_by_itself_draws_a_screen_once_until_the_next_save() {
    let server = Server::default();
    let viewer = open_with(&server, "it is 12:01", "{{number}}");
    look(&server, &viewer, 1);
    let loads = server.worker_requests(SCRIPT);
    change_unsaved(&server, "it is 12:02", 2);
    wait_until("the screen is drawn again", || {
        shows(&viewer, "it is 12:02")
    });
    assert_eq!(server.worker_requests(SCRIPT), loads + 1);
    let picture = other(&viewer).picture;
    for (number, time) in [(3, "it is 12:03"), (4, "it is 12:04")] {
        let before = server.questions(DOCUMENT);
        change_unsaved(&server, time, number);
        wait_until("dui looks at all screens", || {
            server.questions(DOCUMENT) >= before + 2
        });
        wait_until("the card says that it can be old", || {
            other(&viewer).condition == "unbuilt"
        });
        let card = other(&viewer);
        assert!(card.reason.contains("whether a file changed"));
        assert_eq!(card.picture, picture);
    }
    assert_eq!(server.worker_requests(SCRIPT), loads + 1);
    save(&viewer, 1);
    server.update("/news5.js", &part("news 5"));
    wait_until("the save draws it again", || shows(&viewer, "it is 12:04"));
}

/// The open page takes in what announces the change and shows nothing new. dui then looks at all
/// screens again before the other one has its turn.
#[test]
fn a_look_before_the_turn_of_a_changed_screen_does_not_take_it_away() {
    let server = Server::default();
    let viewer = open_with(&server, "128 orders", "{{number}}");
    look(&server, &viewer, 1);
    let loads = server.worker_requests(SCRIPT);
    server.give(DOCUMENT, document("131 orders", "{{number}}"));
    server.update("/quiet.js", "export default 1;");
    wait_until("the screen is drawn again or has the notice", || {
        shows(&viewer, "131 orders") || other(&viewer).condition == "unbuilt"
    });
    assert!(shows(&viewer, "131 orders"), "{:?}", other(&viewer));
    assert_eq!(server.worker_requests(SCRIPT), loads + 1);
}

/// The file changes once more while its first change is being drawn.
#[test]
fn a_second_change_while_the_first_one_is_drawn_leaves_no_old_text_without_a_word() {
    let server = Server::default();
    let viewer = open_with(&server, "128 orders", "{{number}}");
    look(&server, &viewer, 1);
    // Only pages wait there, and not what dui asks for itself.
    server.set_gate(Some(SCRIPT));
    change_unsaved(&server, "131 orders", 2);
    wait_until("the screen is being drawn", || server.arrived() > 0);
    let before = server.questions(DOCUMENT);
    change_unsaved(&server, "140 orders", 3);
    wait_until("dui looks at all screens", || {
        server.questions(DOCUMENT) >= before + 2
    });
    server.set_gate(None);
    wait_until(
        "the last text shows, or the card says that it is old",
        || shows(&viewer, "140 orders") || other(&viewer).condition == "unbuilt",
    );
    assert!(!viewer.picture(&other(&viewer)).contains("128 orders"));
}

/// Nobody sees a save of such a file, and no other file that the page loaded tells of it: its text is
/// in the document alone, as that of a server component is.
#[test]
fn a_document_with_the_text_of_an_ignored_file_is_not_called_current_when_it_is_old() {
    let server = Server::default();
    let viewer = open(&server, "{{number}}");
    look(&server, &viewer, 1);
    assert!(shows(&viewer, "old title"));
    let before = server.questions(DOCUMENT);
    viewer.save_file(GENERATED, "new title");
    server.give(DOCUMENT, document("new title", "{{number}}"));
    server.update("/news2.js", &part("news 2"));
    wait_until("dui gets the new text", || {
        server.questions(DOCUMENT) >= before + 2
    });
    wait_until("the screen shows the new text", || {
        shows(&viewer, "new title")
    });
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

/// A page whose stylesheet all pages share, as the build of an application writes it.
fn styled(title: &str, class: &str) -> Option<String> {
    Some(format!(
        "<!doctype html><html><head><title>Notes</title><link rel=\"stylesheet\" href=\"/app.css\">\
         </head><body data-request=\"{{{{number}}}}\"><h1 class=\"{class}\">{title}</h1>\
         <script type=\"module\" src=\"{SCRIPT}\"></script></body></html>"
    ))
}

fn sheet(class: &str, size: u8) -> String {
    format!(".{class} {{ margin-top: {size}px }}")
}

/// The viewer over two such pages at rest.
fn open_styled(server: &Server) -> Viewer {
    let link = "<link rel=\"stylesheet\" href=\"/app.css\"></head>";
    let home = HOME.replace("</head>", link);
    server.give("/app.css", Some(sheet("mt-4", 16)));
    server.give("/", Some(home.clone()));
    server.give("/main.js", Some(LISTENS.to_owned()));
    server.give("/part.js", Some(part("notes")));
    server.give(DOCUMENT, styled("old title", "mt-4"));
    server.give(SCRIPT, Some("export {};".to_owned()));
    let viewer = Viewer::over(
        server,
        &[
            ("package.json", PACKAGE),
            ("index.html", &home),
            ("app.css", &sheet("mt-4", 16)),
            ("src/main.tsx", ROUTES),
            ("src/pages.tsx", PAGES),
        ],
    );
    viewer.until_all("the map fills", is_current);
    server.wait_for_the_open_page();
    look(server, &viewer, 1);
    viewer
}

/// The build has another stylesheet, and the open page takes it in without a reload.
fn swap_the_sheet(server: &Server, sheet: &str) {
    server.give("/app.css", Some(sheet.to_owned()));
    server.give("/app.css?t=2", Some(sheet.to_owned()));
    let swap = "document.querySelector('link').href = '/app.css?t=2';";
    server.update("/news2.js", &format!("{}\n{swap}", part("news 2")));
}

/// The other card once it is called current with another picture than `before`.
fn drawn_again(viewer: &Viewer, before: Option<u64>) -> Card {
    wait_until("the other screen is drawn again", || {
        let card = other(viewer);
        card.picture != before && is_current(&card)
    });
    other(viewer)
}

/// One save gives a server component another utility class and another text. The build no longer
/// writes the old class into the stylesheet, which reaches the page that dui keeps for the card.
#[test]
fn a_save_that_changes_a_document_and_its_stylesheet_shows_both_on_a_screen_that_is_not_open() {
    let server = Server::default();
    let viewer = open_styled(&server);
    let before = other(&viewer).picture;
    server.give(DOCUMENT, styled("new title", "mt-8"));
    save(&viewer, 1);
    swap_the_sheet(&server, &sheet("mt-8", 32));
    let card = drawn_again(&viewer, before);
    let picture = viewer.picture(&card);
    assert!(
        picture.contains("new title"),
        "the old title is called current: {card:?}"
    );
}

#[test]
fn a_save_of_a_stylesheet_alone_draws_a_screen_without_loading_its_page() {
    let server = Server::default();
    let viewer = open_styled(&server);
    let before = other(&viewer).picture;
    let loads = server.worker_requests(SCRIPT);
    viewer.save_file("app.css", &sheet("mt-4", 32));
    swap_the_sheet(&server, &sheet("mt-4", 32));
    drawn_again(&viewer, before);
    look(&server, &viewer, 3);
    assert_eq!(server.worker_requests(SCRIPT), loads);
}
