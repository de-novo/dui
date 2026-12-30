//! A page that is open and cannot stay open is opened once more, and then only after a change.

use super::{
    developer_server::{Card, EACH_LOAD, PATIENCE, Server, Viewer, is_current},
    routes::wait_until,
};
use std::{
    thread,
    time::{Duration, Instant},
};

/// As soon as it listens, this asks for more layouts than one message may have, so the element that
/// it adds has no size. The page that it opened with is another picture.
const SCRIPT: &str = "const main = document.querySelector('main');
const box = document.createElement('div');
box.textContent = 'Bare VERSION';
main.append(box);
new EventSource('/events').onmessage = ({ data }) => {
  if (data !== 'measure') return import(data);
  if (innerWidth === 390) return;
  box.textContent = 'Drawn VERSION';
  for (let width = 101; width <= 160; width += 1) {
    box.style.width = `${width}px`;
    box.getBoundingClientRect();
  }
  const late = document.createElement('div');
  late.style.cssText = 'width:90px;height:30px';
  main.append(late);
  late.textContent = `Late ${late.getBoundingClientRect().width}`;
};";
/// Longer than any clock waited that asked the server for another version of a page.
const A_WHILE: Duration = Duration::from_secs(12);
/// An id that each answer has another one of, as a developer's server writes it.
const WITH_ID: &str = EACH_LOAD;
/// How wide the window is in which the page stays open.
const PHONE: u32 = 390;

fn script(version: &str) -> String {
    SCRIPT.replace("VERSION", version)
}

fn page(id: &str, words: &str) -> String {
    format!(
        "<!doctype html><html><head><title>Ends</title></head><body>\
         <script>self.request = '{id}';</script><h1>{words}</h1><main></main>\
         <script type=\"module\" src=\"/main.js\"></script></body></html>"
    )
}

type Open = fn(&Server, &[(&str, &str)]) -> Viewer;

fn opened(id: &str, open: Open) -> (Server, Viewer) {
    let server = Server::default();
    let page = page(id, "Notes");
    server.give("/", Some(page.clone()));
    server.give("/main.js", Some(script("one")));
    let viewer = open(
        &server,
        &[("index.html", page.as_str()), ("main.js", SCRIPT)],
    );
    viewer.until("the page opens", is_current);
    server.wait_for_the_open_page();
    (server, viewer)
}

/// Tells the open page a word that it cannot stay open after, until it is `done`. On a busy machine
/// nobody sees from outside when a page listens, and before that it hears nothing.
fn measure_until(server: &Server, done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < PATIENCE, "the page does not end");
        server.tell("measure");
        let told = Instant::now();
        while !done() && told.elapsed() < Duration::from_secs(3) {
            thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Ends the open page once, so that another one opens.
fn end_the_page(server: &Server, viewer: &Viewer) {
    let pages = server.worker_requests("/");
    measure_until(server, || server.worker_requests("/") > pages);
    viewer.until("another page opens", is_current);
}

/// Ends the second page as well.
fn stop_the_page(server: &Server, viewer: &Viewer) -> Card {
    measure_until(server, || is_stopped(&viewer.card()));
    viewer.card()
}

fn is_stopped(card: &Card) -> bool {
    card.condition == "failed" && card.reason.contains("cannot be kept open")
}

fn stopped(id: &str, open: Open) -> (Server, Viewer, Card) {
    let (server, viewer) = opened(id, open);
    end_the_page(&server, &viewer);
    let card = stop_the_page(&server, &viewer);
    (server, viewer, card)
}

/// Nothing is asked for while the card is stopped, however long. A save opens the page again.
fn rests_until_a_save(id: &str) {
    let (server, viewer, card) = stopped(id, Viewer::over);
    assert!(card.reason.contains("cannot be kept open"), "{card:?}");
    assert!(card.reason.contains("getBoundingClientRect"), "{card:?}");
    assert!(card.picture.is_some(), "{card:?}");
    let asked = server.asked.lock().expect("asked").clone();
    thread::sleep(A_WHILE);
    assert_eq!(*server.asked.lock().expect("asked"), asked);
    assert_eq!(viewer.card(), card);

    server.give("/main.js", Some(script("two")));
    viewer.save_file("main.js", &script("two"));
    let card = viewer.until("the save opens it again", is_current);
    assert!(viewer.picture(&card).contains("Bare two"));
}

#[test]
fn the_same_end_twice_is_not_tried_a_third_time() {
    rests_until_a_save("the same");
}

#[test]
fn a_new_id_in_each_document_is_no_change() {
    rests_until_a_save(WITH_ID);
}

#[test]
fn outside_a_repository_only_scripts_are_asked_for() {
    let (server, viewer, card) = stopped("the same", Viewer::outside_a_repository);
    let [documents, scripts] = ["/", "/main.js"].map(|path| server.questions(path));
    thread::sleep(A_WHILE);
    assert_eq!(server.questions("/"), documents);
    assert!(server.questions("/main.js") > scripts);
    assert_eq!(viewer.card(), card);
    server.give("/main.js", Some(script("two")));
    let card = viewer.until("the new script opens it again", is_current);
    assert!(viewer.picture(&card).contains("Bare two"));
}

#[test]
fn a_word_that_the_page_in_another_window_hears_opens_it_again() {
    let (server, viewer) = opened(WITH_ID, Viewer::over);
    let phone = viewer.beside();
    wait_until("the page opens in the other window", || {
        phone.cards_at(PHONE).values().all(is_current)
    });
    server.wait_for_the_open_page();
    end_the_page(&server, &viewer);
    stop_the_page(&server, &viewer);
    // An answer to the last question of dui is no news.
    thread::sleep(Duration::from_secs(2));
    let pages = server.worker_requests("/");
    server.update("/word.js", "document.title = 'New';");
    viewer.until("the word opens it again", is_current);
    assert!(server.worker_requests("/") > pages);
}

/// The next page is no reason to go back to less than was shown already.
#[test]
fn the_picture_of_the_page_that_came_further_stays() {
    let (server, viewer) = opened(WITH_ID, Viewer::over);
    server.update(
        "/further.js",
        "document.querySelector('main').append('Further');",
    );
    viewer.until("the page draws more", |card| {
        is_current(card) && viewer.picture(card).contains("Further")
    });
    end_the_page(&server, &viewer);
    viewer.until("the next page shows less", |card| {
        is_current(card) && !viewer.picture(card).contains("Further")
    });
    let card = stop_the_page(&server, &viewer);
    assert!(viewer.picture(&card).contains("Further"));
}

#[test]
fn a_saved_source_opens_it_again_when_only_the_document_with_the_new_id_tells() {
    let (server, viewer, _) = stopped(WITH_ID, Viewer::over);
    server.give("/", Some(page(WITH_ID, "More notes")));
    viewer.save_file("index.html", &page(WITH_ID, "More notes"));
    let card = viewer.until("the save opens it again", is_current);
    assert!(viewer.picture(&card).contains("More notes"));
}

#[test]
fn a_save_between_the_second_end_and_the_stop_opens_it_again() {
    let (server, viewer) = opened(WITH_ID, Viewer::over);
    end_the_page(&server, &viewer);
    // After its end, dui asks whether the files are still the same. The save comes before the
    // answer.
    server.hold(&["/main.js"]);
    let asked = server.questions("/main.js");
    measure_until(&server, || server.questions("/main.js") > asked);
    server.give("/main.js", Some(script("two")));
    server.release("/main.js");
    let card = viewer.until("the save shows", |card| {
        assert!(!is_stopped(card), "{card:?}");
        is_current(card) && viewer.picture(card).contains("Bare two")
    });
    assert!(card.picture.is_some());
}
