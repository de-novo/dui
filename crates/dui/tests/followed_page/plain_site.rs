//! The cards of a site of plain HTML files, which a server gives as they are.

use super::{
    developer_server::{Card, PATIENCE, Server, Viewer, is_current, next},
    routes::wait_until,
};
use std::{
    thread,
    time::{Duration, Instant},
};

const SCRIPT: &str = "const note = document.createElement('p');
note.textContent = `note of ${document.title}`;
document.querySelector('main')?.append(note);";
const NEXT: &str = "document.querySelector('main')?.append('a later note');";

/// A page with its own text beside the place that the script fills.
fn page(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html><head><title>{title}</title></head><body>
<nav><a href=\"/about.html\">About</a><a href=\"/deep/\">Deep</a>
<a href=\"/classic.html\">Classic</a><a href=\"/words.html\">Words</a></nav>{body}</body></html>"
    )
}

#[test]
fn every_page_of_a_plain_site_is_followed() {
    let module = "<main></main><script type=\"module\" src=\"/main.js\"></script>";
    let classic = "<main></main><script src=\"/main.js\"></script>";
    let pages = [
        ("index.html", "/", page("Home", module)),
        ("about.html", "/about.html", page("About us", module)),
        ("deep/index.html", "/deep/", page("Deep down", module)),
        ("classic.html", "/classic.html", page("Classic", classic)),
        (
            "words.html",
            "/words.html",
            page("Words", "<p>words only</p>"),
        ),
    ];
    let server = Server::default();
    server.give("/main.js", Some(SCRIPT.to_owned()));
    let mut files = vec![("main.js", SCRIPT)];
    for (file, address, text) in &pages {
        server.give(address, Some(text.clone()));
        files.push((file, text));
    }
    let viewer = Viewer::over(&server, &files);
    let cards = viewer.until_all("all pages show", |card| card.condition != "loading");
    assert_eq!(cards.len(), pages.len(), "{cards:?}");
    for (_, address, text) in &pages {
        let card = &cards[&format!("route:{address}")];
        assert!(is_current(card), "{address}: {card:?}");
        let title = text.split(['<', '>']).nth(8).expect("title");
        let shown = if *address == "/words.html" {
            "words only".to_owned()
        } else {
            format!("note of {title}")
        };
        assert!(viewer.picture(card).contains(&shown), "{address}: {shown}");
    }

    // One save of the script that they share.
    server.give("/main.js", Some(NEXT.to_owned()));
    let cards = viewer.until_all("all pages show the save", |card| {
        is_current(card) && {
            let picture = viewer.picture(card);
            picture.contains("a later note") || picture.contains("words only")
        }
    });
    assert_eq!(cards.len(), pages.len());
}

#[test]
fn a_page_that_the_server_does_not_have_is_drawn_until_it_has_it() {
    let missing = "<!doctype html><html><head><title>Gone</title></head><body>\
        <p>nothing here</p><script type=\"module\" src=\"/main.js\"></script></body></html>";
    let there = missing.replace("nothing here", "the real page");
    // The first page hears of saves and stays open. The second one ends by itself.
    let listens = "new EventSource('/events').onmessage = () => location.reload();";
    for script in [listens, "document.title = 'Notes';"] {
        let server = Server::default();
        server.give_missing_page(missing);
        server.give("/main.js", Some(script.into()));
        let viewer = Viewer::over(&server, &[("index.html", &there), ("main.js", script)]);
        let first = viewer.until("the page in its place", is_current);
        let shown = viewer.picture(&first);
        assert!(shown.contains("nothing here"), "{shown}");
        assert!(shown.contains("page-not-found"), "{shown}");
        if script == listens {
            server.wait_for_the_open_page();
        }
        // The server says nothing of it.
        server.give("/", Some(there.clone()));
        let second = next(&viewer, "the real page", &first);
        let shown = viewer.picture(&second);
        assert!(shown.contains("the real page"), "{shown}");
        assert!(!shown.contains("page-not-found"), "{shown}");
    }
}

#[test]
fn a_save_changes_the_page_that_the_server_sends_in_place_of_a_missing_one() {
    let page = "<!doctype html><html><head><title>Gone</title></head><body><main></main>\
        <script type=\"module\" src=\"/main.js\"></script></body></html>";
    let script = "new EventSource('/events').onmessage = () => location.reload();
document.querySelector('main').textContent = 'nothing here';";
    let server = Server::default();
    server.give_missing_page(page);
    server.give("/main.js", Some(script.into()));
    let viewer = Viewer::over(&server, &[("index.html", page), ("main.js", script)]);
    let first = viewer.until("the page in its place", is_current);
    assert!(viewer.picture(&first).contains("nothing here"));
    server.wait_for_the_open_page();
    // More saves than pages that may end before they are open.
    for words in ["still nothing", "nothing yet", "nothing at all", "no page"] {
        server.save(Some(script.replace("nothing here", words)));
        let card = viewer.until(words, |card| {
            assert_ne!(card.condition, "failed", "{card:?}");
            is_current(card) && viewer.picture(card).contains(words)
        });
        assert!(viewer.picture(&card).contains("page-not-found"));
        server.wait_for_the_open_page();
    }
    server.give(
        "/",
        Some(page.replace("<main></main>", "<main></main><p>the real page</p>")),
    );
    server.save(Some(script.to_owned()));
    let third = viewer.until("the real page", |card| {
        is_current(card) && viewer.picture(card).contains("the real page")
    });
    assert!(!viewer.picture(&third).contains("page-not-found"));
}

#[test]
fn a_page_without_a_sheet_measures_its_inline_box_on_load_and_reload() {
    let server = Server::default();
    let script = r#"
new EventSource('/events').onmessage = () => location.reload();
const box = document.createElement('div');
document.querySelector('main').appendChild(box);
box.style.width = '160px';
box.style.height = '24px';
box.textContent = 'Measured width ' + box.getBoundingClientRect().width;
"#;
    let page = "<!doctype html><html><head><title>Size</title></head><body><main></main>\
        <script type=\"module\" src=\"/main.js\"></script></body></html>";
    server.give("/", Some(page.into()));
    server.give("/main.js", Some(script.into()));
    let viewer = Viewer::over(&server, &[("index.html", page), ("main.js", script)]);
    let first = viewer.until("initial measurement", is_current);
    let initial = viewer.picture(&first);
    assert!(initial.contains("Measured width 160"), "{initial}");
    server.wait_for_the_open_page();
    server.save(Some(script.replace("160px", "240px")));
    let edited = next(&viewer, "changed box", &first);
    let shown = viewer.picture(&edited);
    assert!(shown.contains("Measured width 240"), "{shown}");
    assert!(!shown.contains("Measured width 160"));
}

/// On a slow computer the page that stays open connects late. The server says "saved" once, to the
/// pages that listen, and this one has the old script by then.
#[test]
fn a_save_that_the_first_open_page_cannot_hear_is_drawn() {
    const EVENTS: &str = "/events";
    let script = |width: u32| {
        format!(
            r#"
new EventSource('/events').onmessage = () => location.reload();
const box = document.createElement('div');
document.querySelector('main').appendChild(box);
box.style.width = '{width}px';
box.style.height = '24px';
box.textContent = 'Measured width ' + box.getBoundingClientRect().width;
"#
        )
    };
    let page = "<!doctype html><html><head><title>Size</title></head><body><main></main>\
        <script type=\"module\" src=\"/main.js\"></script></body></html>";
    let server = Server::default();
    server.give("/", Some(page.into()));
    server.give("/main.js", Some(script(160)));
    server.set_gate(Some(EVENTS));
    let viewer = Viewer::over(&server, &[("index.html", page), ("main.js", &script(160))]);
    // The pages that measure go through. The one that comes after the first picture stays open.
    let started = Instant::now();
    let first = loop {
        assert!(started.elapsed() < PATIENCE, "{}", server.gate_report());
        thread::sleep(Duration::from_millis(5));
        // Nothing is opened until somebody looks at the card.
        let is_waiting = server.has_one_waiting();
        let card = viewer.card();
        if is_waiting {
            if is_current(&card) {
                break card;
            }
            server.let_one_through();
        }
    };
    assert!(viewer.picture(&first).contains("Measured width 160"));
    wait_until("nobody listens", || server.pages().is_empty());
    server.save(Some(script(240)));
    server.set_gate(None);
    let shown = next(&viewer, "the save that nobody heard", &first);
    assert!(viewer.picture(&shown).contains("Measured width 240"));
}

/// The card of a page of the running server with `style` and `body`.
fn card_of(style: &str, body: &str) -> Card {
    let page = format!(
        "<!doctype html><html><head><title>Notes</title><style>{style}</style></head><body>{body}\
         <script type=\"module\" src=\"/main.js\"></script></body></html>"
    );
    let server = Server::default();
    server.give("/", Some(page.clone()));
    server.give("/main.js", Some("document.title = 'Notes';".into()));
    let viewer = Viewer::over(&server, &[("index.html", &page), ("main.js", "")]);
    viewer.until("the page is done", |card| card.condition != "loading")
}

#[test]
fn a_page_whose_only_text_is_hidden_by_a_class_says_that_it_draws_nothing() {
    for hide in ["display: none", "visibility: hidden", "opacity: 0"] {
        let style = format!(".quiet {{ {hide} }}");
        let card = card_of(&style, "<main><p class=\"quiet\">three notes</p></main>");
        assert_eq!(card.condition, "failed", "{hide}: {card:?}");
        assert!(
            card.reason.starts_with("execution-mount-unproven")
                && card.reason.ends_with("it draws nothing"),
            "{hide}: {card:?}"
        );
    }
    // The reason of a page with an empty tree.
    let card = card_of("", "<main></main>");
    assert!(card.reason.ends_with("it draws nothing"), "{card:?}");
}

#[test]
fn a_page_with_something_to_see_beside_a_hidden_text_is_drawn() {
    let quiet = "<p class=\"quiet\">three notes</p>";
    let style = ".quiet { display: none } .box { width: 40px; height: 40px }";
    for (extra, shown) in [
        ("", "<p>two notes</p>"),
        (".box { background: teal }", "<div class=\"box\"></div>"),
        (
            ".box { background: linear-gradient(red, blue) }",
            "<div class=\"box\"></div>",
        ),
        (".box { border: 1px solid }", "<div class=\"box\"></div>"),
        (
            ".box { box-shadow: 0 0 4px black }",
            "<div class=\"box\"></div>",
        ),
        ("", "<canvas width=\"40\" height=\"40\"></canvas>"),
        (
            "",
            "<img width=\"40\" height=\"40\" alt=\"\" src=\"data:image/gif;base64,R0lGODlhAQABAAAAACwAAAAAAQABAAAC\">",
        ),
        (
            "body { height: 90px; background: linear-gradient(red, blue) }",
            "",
        ),
    ] {
        let card = card_of(&format!("{style} {extra}"), &format!("{quiet}{shown}"));
        assert!(is_current(&card), "{extra} {shown}: {card:?}");
    }
}
