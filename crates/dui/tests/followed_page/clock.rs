//! Pages that show the time.

use super::developer_server::{Card, PATIENCE, Server, Viewer, is_current, next};
use std::{
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};

#[path = "../../src/browserless_expand/prepare/limits.rs"]
mod limits;

/// How long the page is left alone. No timer of dui that opens pages again is that short.
const REST: Duration = Duration::from_secs(20);

/// The server writes the time into its page, and the client writes it again, as React does. A
/// client that comes to another text says so and draws nothing.
#[test]
fn a_client_writes_the_time_that_its_server_wrote() {
    let page = "<!doctype html><html><head><title>Notes</title></head>
<body><main>{{date}}</main><script type=\"module\" src=\"/main.js\"></script></body></html>";
    let script = "const main = document.querySelector('main');
const now = new Date().toUTCString();
if (main.textContent !== now) throw new Error(`Hydration failed: ${main.textContent}, ${now}`);
main.textContent = `drawn at ${now}`;
new EventSource('/events');";
    let server = Server::default();
    let date = |date: &str| *server.date.lock().expect("date") = Some(date.to_owned());
    server.give("/", Some(page.to_owned()));
    server.give("/main.js", Some(script.to_owned()));
    date("Thu, 31 Dec 2026 04:05:06 GMT");
    let files = [("index.html", page), ("main.js", script), ("main.ts", "")];
    let viewer = Viewer::over(&server, &files);
    let first = viewer.until("the first picture", is_current);
    let picture = viewer.picture(&first);
    assert!(
        picture.contains("drawn at Thu, 31 Dec 2026 04:05:06 GMT"),
        "{picture}"
    );
}

/// Each document has a word of its request, as those of `next dev` have.
const REQUEST: &str = "<!doctype html><html><head><title>Notes</title></head>
<body data-request=\"{{number}}\"><main><p>{{date}}</p><button id=\"show\">Show</button></main>
<script type=\"module\" src=\"/main.js\"></script></body></html>";

fn requested(server: &Server, page: &str, script: &str, steps: &str) -> Viewer {
    server.give("/", Some(page.to_owned()));
    server.give("/main.js", Some(script.to_owned()));
    let profile = format!(
        r#"{{"sourceInputs":{{"defaultState":"default","states":{{"default":{{"execution":{{{steps}}}}}}}}}}}"#
    );
    let files = [
        ("index.html", page),
        ("main.js", script),
        ("main.ts", ""),
        ("dui.json", &profile),
    ];
    Viewer::over(server, &files)
}

/// Asks for the card again and again, as a window does. Nothing is opened for one that does not.
fn look_on(viewer: &Viewer) {
    let started = Instant::now();
    while started.elapsed() < REST {
        viewer.card();
        thread::sleep(Duration::from_millis(200));
    }
}

/// The cards until nobody asked for the document for three seconds.
fn until_rest(server: &Server, viewer: &Viewer) -> Vec<Card> {
    let (mut cards, mut asked, mut since) = (vec![viewer.card()], 0, Instant::now());
    let started = Instant::now();
    while since.elapsed() < Duration::from_secs(3) {
        assert!(started.elapsed() < PATIENCE, "no rest: {cards:?}");
        thread::sleep(Duration::from_millis(10));
        let card = viewer.card();
        if cards.last() != Some(&card) {
            cards.push(card);
        }
        if server.questions("/") != asked {
            (asked, since) = (server.questions("/"), Instant::now());
        }
    }
    cards
}

/// Each answer of this server is two seconds later than the one before it, and the page runs
/// again for the size that it asks for.
#[test]
fn each_document_runs_with_its_own_time() {
    let server = Server::default();
    server.ticks.store(true, Ordering::SeqCst);
    server.give("/failed.js", Some("export {};".to_owned()));
    let script = "const note = document.querySelector('p');
const now = new Date().toUTCString();
if (note.textContent !== now) import('/failed.js');
note.textContent = `drawn at ${now}, ${document.querySelector('button').offsetWidth > 0}`;
new EventSource('/events');";
    let viewer = requested(&server, REQUEST, script, "");
    let card = viewer.until("the first picture", is_current);
    let picture = viewer.picture(&card);
    assert!(picture.contains("drawn at Thu, 31 Dec 2026"), "{picture}");
    until_rest(&server, &viewer);
    assert!(server.questions("/") > 2, "too few documents");
    assert_eq!(server.questions("/failed.js"), 0);
}

/// The server's time goes on by three minutes, and then it says a word that changes nothing.
#[test]
fn a_clicked_page_takes_the_later_time_of_its_server_once() {
    let server = Server::default();
    let date = |date: &str| *server.date.lock().expect("date") = Some(date.to_owned());
    date("Thu, 31 Dec 2026 04:05:06 GMT");
    let script = "const [note, button] = document.querySelector('main').children;
const now = new Date().toUTCString();
const same = note.textContent === now;
button.onclick = () => { note.textContent = same ? `drawn at ${now}` : 'another time'; };
new EventSource('/events');";
    let click = r#""replay":{"id":"show","steps":[{"kind":"click","targetId":"show"}]}"#;
    let viewer = requested(&server, REQUEST, script, click);
    let opening = until_rest(&server, &viewer);
    let before = opening.last().expect("a card").clone();
    assert!(is_current(&before), "{opening:?}");
    assert!(
        viewer
            .picture(&before)
            .contains("drawn at Thu, 31 Dec 2026 04:05:06 GMT")
    );
    date("Thu, 31 Dec 2026 04:08:06 GMT");
    server.tell("a word");
    let after = next(&viewer, "the later time", &before);
    let picture = viewer.picture(&after);
    assert!(
        picture.contains("drawn at Thu, 31 Dec 2026 04:08:06 GMT"),
        "{picture}"
    );
    let cards = until_rest(&server, &viewer);
    let last = cards.last().expect("a card");
    assert!(is_current(last), "{cards:?}");
    assert!(viewer.picture(last).contains("04:08:06"));
}

/// Only the client draws the time here.
const OF_THE_CLIENT: &str = "<!doctype html><html><head><title>Notes</title></head>
<body data-request=\"{{number}}\"><main><p></p></main>
<script type=\"module\" src=\"/main.js\"></script></body></html>";

#[test]
fn a_word_that_changes_nothing_leaves_the_time_of_the_client() {
    let server = Server::default();
    let date = |date: &str| *server.date.lock().expect("date") = Some(date.to_owned());
    date("Thu, 31 Dec 2026 04:05:06 GMT");
    let script = "document.querySelector('p').textContent = new Date().toUTCString();
new EventSource('/events');";
    let viewer = requested(&server, OF_THE_CLIENT, script, "");
    let opening = until_rest(&server, &viewer);
    let before = opening.last().expect("a card");
    assert!(is_current(before), "{opening:?}");
    date("Thu, 31 Dec 2026 04:08:06 GMT");
    server.tell("a word");
    thread::sleep(Duration::from_secs(1));
    let cards = until_rest(&server, &viewer);
    assert_eq!(cards, std::slice::from_ref(before));
    assert!(viewer.picture(before).contains("04:05:06"));
}

/// The first picture, the page that is to stay open, and the one try after it.
const OPENINGS: usize = 3;
/// The rounds begin again without the answers that were kept of an earlier run, when those lead
/// nowhere.
const PASSES: usize = 2;
/// Each opening has a run for each round of each pass, and the one of the page that stays open.
const MOST: usize = OPENINGS * (PASSES * limits::MAX_ROUNDS as usize + 1);

/// A server whose first answer is at second `DUI_TEST_FIRST_SECOND` of a minute. How many rounds
/// it takes depends on the second.
fn ticking() -> Server {
    let server = Server::default();
    let first = std::env::var("DUI_TEST_FIRST_SECOND").map_or(0, |it| it.parse().expect("second"));
    server.first_second.store(first, Ordering::SeqCst);
    server.ticks.store(true, Ordering::SeqCst);
    server
}

/// The pictures of `cards`, in their order.
fn pictures(cards: &[Card]) -> Vec<u64> {
    let mut pictures: Vec<_> = cards.iter().filter_map(|card| card.picture).collect();
    pictures.dedup();
    pictures
}

/// Asks for its width, which is that of a `text` with the seconds.
fn measured(text: &str) -> String {
    format!(
        "const note = document.querySelector('p');
note.style.width = 'fit-content';
const show = (now) => {{ note.textContent = {text}; }};
show(new Date());
const line = document.querySelector('main').appendChild(document.createElement('hr'));
line.style.width = `${{note.offsetWidth}}px`;
setInterval(() => show(new Date()), 1000);
new EventSource('/events');"
    )
}

/// Such a text has another width in each document. The sizes never agree then, so the second try to
/// open the page has the time of the picture.
fn comes_to_an_end(text: &str) {
    let server = ticking();
    let viewer = requested(&server, OF_THE_CLIENT, &measured(text), "");
    let cards = until_rest(&server, &viewer);
    let documents = server.questions("/");
    println!("{text}: {documents} of {MOST} documents, {cards:?}");
    let last = cards.last().expect("a card");
    assert!(is_current(last), "{cards:?}");
    assert!(pictures(&cards).len() <= 4, "{cards:?}");
    assert!(documents <= MOST, "{documents} documents");
    look_on(&viewer);
    assert_eq!(server.questions("/"), documents);
    assert_eq!(viewer.card(), *last);
}

#[test]
fn a_page_that_measures_its_seconds_comes_to_an_end() {
    comes_to_an_end("now.toISOString()");
}

#[test]
fn a_page_that_measures_a_longer_text_each_second_comes_to_an_end() {
    comes_to_an_end("'.'.repeat(1 + now.getSeconds())");
}

/// The server writes the seconds as well. At the time of the picture the client would find another
/// text than its server wrote, and that error is no reason to take the picture away.
#[test]
fn a_page_whose_server_writes_the_seconds_too_never_shows_an_error() {
    let page = "<!doctype html><html><head><title>Notes</title></head>
<body data-request=\"{{number}}\"><main><p>{{date}}</p></main>
<script type=\"module\" src=\"/main.js\"></script></body></html>";
    let compare = "const written = document.querySelector('p');
if (written.textContent !== new Date().toUTCString()) {";
    let errors = [
        "throw new Error('Hydration failed');",
        "document.querySelector('main').append('Hydration failed'); reportError(new Error('Hydration failed'));",
        "document.querySelector('main').append('Hydration failed'); console.error(new Error('Hydration failed'));",
    ];
    for error in errors {
        let server = ticking();
        let script = measured("'.'.repeat(1 + now.getSeconds())");
        let viewer = requested(
            &server,
            page,
            &format!("{compare} {error} }}\n{script}"),
            "",
        );
        let cards = until_rest(&server, &viewer);
        let documents = server.questions("/");
        println!("{error}: {documents} documents, {cards:?}");
        assert!(pictures(&cards).len() <= 4, "{error}: {cards:?}");
        assert!(documents <= MOST, "{error}: {documents} documents");
        for card in &cards {
            assert!(!card.reason.contains("Hydration"), "{error}: {card:?}");
        }
        let last = cards.last().expect("a card");
        assert!(!viewer.picture(last).contains("Hydration"), "{error}");
        assert_eq!(last.condition, "failed", "{error}: {cards:?}");
        assert!(last.reason.contains("offsetWidth"), "{error}: {last:?}");
        look_on(&viewer);
        assert_eq!(server.questions("/"), documents, "{error}");
        assert_eq!(viewer.card(), *last, "{error}");
        // The next save has the time of its own document again.
        server.save(Some(format!(
            "{compare} {error} }}\nwritten.id = 'saved';\nnew EventSource('/events');"
        )));
        let after = next(&viewer, "the save", last);
        assert!(!viewer.picture(&after).contains("Hydration"), "{error}");
    }
}

/// The text of the server is longer in each document. No time makes these sizes agree, and
/// the window does not limit the width.
#[test]
fn a_page_with_other_words_in_each_document_is_not_opened_without_end() {
    let page = |title: &str| {
        format!(
            "<!doctype html><html><head><title>Notes</title></head>
<body><main><h1>{title}</h1><p>{{{{words}}}}</p></main>
<script type=\"module\" src=\"/main.js\"></script></body></html>"
        )
    };
    let script = "const note = document.querySelector('p');
note.style.width = 'max-content';
const line = document.querySelector('main').appendChild(document.createElement('hr'));
line.style.width = `${note.offsetWidth}px`;
new EventSource('/events');";
    let server = Server::default();
    let viewer = requested(&server, &page("Old title"), script, "");
    for title in ["Old title", "New title"] {
        if title != "Old title" {
            server.give("/", Some(page(title)));
            viewer.save_file("index.html", &page(title));
        }
        let before = server.questions("/");
        let card = viewer.until(title, |card| {
            card.condition == "failed" && viewer.picture(card).contains(title)
        });
        assert!(card.reason.contains("offsetWidth"), "{card:?}");
        let cards = until_rest(&server, &viewer);
        let documents = server.questions("/");
        println!("{title}: {} documents, {cards:?}", documents - before);
        assert!(documents - before <= MOST, "{title}: {cards:?}");
        look_on(&viewer);
        assert_eq!(server.questions("/"), documents, "{title}");
        assert_eq!(viewer.card(), *cards.last().expect("a card"), "{title}");
    }
}

/// A page with its own running clock, which loads itself again for each save.
const RUNNING: &str = "const note = document.createElement('p');
document.querySelector('main').append(note);
const started = Date.now() - 180_000;
const show = () => {
  const now = new Date();
  note.textContent = `${now.toISOString()}, ${Math.floor((now - started) / 60_000)} minutes ago`;
};
show();
setInterval(show, 1000);
new EventSource('/events').onmessage = () => location.reload();";

/// Leaves the page alone and expects no question to the server and the same picture.
fn is_left_alone(server: &Server, viewer: &Viewer, words: &str) -> Card {
    let started = Instant::now();
    let asked = || server.asked.lock().expect("asked").clone();
    // The page that stays open comes after the one that made the first picture.
    let mut last = (asked(), Instant::now());
    while last.1.elapsed() < Duration::from_secs(4) {
        let now = asked();
        if now != last.0 {
            last = (now, Instant::now());
        }
        // Nothing is opened for a window that asks for no picture.
        viewer.card();
        assert!(started.elapsed() < PATIENCE, "it never comes to rest");
        thread::sleep(Duration::from_millis(50));
    }
    let card = viewer.until("the open page", is_current);
    let picture = viewer.picture(&card);
    assert!(picture.contains(words), "{picture}");
    let before = asked();
    look_on(viewer);
    assert_eq!(asked(), before, "the server is asked again");
    assert_eq!(viewer.card(), card);
    card
}

#[test]
fn a_page_with_a_running_clock_is_left_alone_at_rest() {
    let server = Server::default();
    let viewer = Viewer::open(&server, RUNNING);
    let first = is_left_alone(&server, &viewer, "3 minutes ago");
    // The fresh load after a save has another time, and that is no reason for one more.
    server.save(Some(RUNNING.replace("minutes ago", "minutes old")));
    next(&viewer, "the save", &first);
    is_left_alone(&server, &viewer, "3 minutes old");
}
