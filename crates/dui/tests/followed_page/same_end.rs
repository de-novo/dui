//! A page that is open and cannot stay open is opened once more, and then only after a change.

use super::{
    developer_server::{Card, PATIENCE, Server, Viewer, is_current},
    routes::wait_until,
};
use std::{
    sync::atomic::{AtomicBool, Ordering},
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
/// How long dui asks for a page that the server does not have, and a little more.
const A_MINUTE: Duration = Duration::from_secs(63);
/// An id that each answer has another one of, as a developer's server writes it.
const WITH_ID: &str = "{{number}}";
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
    server.give("/", Some(page(id, "Notes")));
    opened_on(server, id, open)
}

/// The server has no page for the address and sends one in its place.
fn opened_in_place_of_a_missing_page() -> (Server, Viewer) {
    let server = Server::default();
    server.give_missing_page(&page("the same", "Nothing here"));
    opened_on(server, "the same", Viewer::over)
}

fn opened_on(server: Server, id: &str, open: Open) -> (Server, Viewer) {
    let page = page(id, "Notes");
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
    card.condition == "failed"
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

/// The page stopped, and another window has it open and hears the server. Nothing asks the server any
/// more, not for what that window heard before either.
fn stopped_beside_a_window() -> (Server, Viewer) {
    // dui looks at all screens up to five seconds after a word that it knows.
    let (server, viewer) = opened(WITH_ID, Viewer::over);
    stop_beside_a_window(&server, &viewer, Duration::from_secs(8));
    (server, viewer)
}

/// Returns when nobody asked the server anything for `rest`.
fn stop_beside_a_window(server: &Server, viewer: &Viewer, rest: Duration) {
    let phone = viewer.beside();
    wait_until("the page opens in the other window", || {
        phone.cards_at(PHONE).values().all(is_current)
    });
    server.wait_for_the_open_page();
    end_the_page(server, viewer);
    stop_the_page(server, viewer);
    let asked = || server.asked.lock().expect("asked").clone();
    let started = Instant::now();
    let mut before = asked();
    let mut since = Instant::now();
    while since.elapsed() < rest {
        let is_patient = started.elapsed() < A_MINUTE + PATIENCE;
        assert!(is_patient, "dui asks all the time");
        thread::sleep(Duration::from_millis(100));
        // Windows that are open go on asking. dui closes the page of one that is silent for long.
        phone.cards_at(PHONE);
        viewer.cards();
        if asked() != before {
            (before, since) = (asked(), Instant::now());
        }
    }
    assert!(is_stopped(&viewer.card()), "{:?}", viewer.card());
}

/// Says one new word, once, as a server does.
fn say_a_new_word(server: &Server) {
    server.give("/word.js", Some("document.title = 'New';".to_owned()));
    if let Ok(path) = std::env::var("XDIAG") {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time");
        let test = thread::current()
            .name()
            .unwrap_or_default()
            .replace("::", "-");
        std::fs::write(
            format!("{path}.{test}"),
            format!("{} the word\n", now.as_millis()),
        )
        .expect("times");
    }
    server.tell("/word.js");
}

#[test]
fn a_word_outside_the_questions_of_dui_opens_it_again() {
    let (server, viewer) = stopped_beside_a_window();
    let pages = server.worker_requests("/");
    say_a_new_word(&server);
    viewer.until("the word opens it again", is_current);
    assert!(server.worker_requests("/") > pages);
}

/// Says the word while dui waits for its last answer, and has the one about the script already.
/// `change` comes before the word.
fn say_it_during_the_questions(server: &Server, change: impl FnOnce()) {
    let scripts = server.questions("/main.js");
    let documents = server.questions("/");
    server.hold(&["/"]);
    // The window knows this word, so that dui looks for a change behind it.
    server.tell("measure");
    wait_until("dui asks", || {
        server.questions("/main.js") > scripts && server.questions("/") > documents
    });
    // The answer about the script is on its way since then.
    thread::sleep(Duration::from_millis(500));
    change();
    say_a_new_word(server);
    wait_until("the window hears it", || server.questions("/word.js") > 0);
    server.release("/");
}

#[test]
fn a_word_during_the_questions_of_dui_with_a_change_behind_it_opens_it_again() {
    let (server, viewer) = stopped_beside_a_window();
    say_it_during_the_questions(&server, || server.give("/main.js", Some(script("two"))));
    let card = viewer.until("the look after the word finds the change", is_current);
    assert!(viewer.picture(&card).contains("Bare two"));
}

#[test]
fn a_word_during_the_questions_of_dui_without_a_change_leaves_it_stopped() {
    let (server, viewer) = stopped_beside_a_window();
    let scripts = server.questions("/main.js");
    say_it_during_the_questions(&server, || ());
    wait_until("dui looks again after the word", || {
        server.questions("/main.js") > scripts + 1
    });
    thread::sleep(A_WHILE);
    assert!(is_stopped(&viewer.card()), "{:?}", viewer.card());
}

/// Each question for the script makes this server say something new to the open pages, so dui's own
/// looks make it speak.
#[test]
fn a_change_behind_words_for_each_question_of_dui_opens_it_again() {
    let (server, viewer) = stopped_beside_a_window();
    let is_over = AtomicBool::new(false);
    thread::scope(|scope| {
        scope.spawn(|| {
            let mut answered = server.questions("/main.js");
            while !is_over.load(Ordering::SeqCst) {
                let asked = server.questions("/main.js");
                if asked > answered {
                    answered = asked;
                    server.tell(&format!("/none.js?{asked}"));
                }
                thread::sleep(Duration::from_millis(10));
            }
        });
        // The window knows this word, so that dui looks for a change behind it.
        server.tell("measure");
        thread::sleep(A_WHILE);
        let card = viewer.card();
        server.give("/main.js", Some(script("two")));
        let wanted = |card: &Card| is_current(card) && viewer.picture(card).contains("Bare two");
        let started = Instant::now();
        while !wanted(&viewer.card()) && started.elapsed() < PATIENCE {
            thread::sleep(Duration::from_millis(50));
        }
        is_over.store(true, Ordering::SeqCst);
        assert!(is_stopped(&card), "nothing changed: {card:?}");
    });
    let card = viewer.until("the change opens it again", is_current);
    assert!(viewer.picture(&card).contains("Bare two"));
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

#[test]
fn a_missing_page_that_stopped_is_asked_for_a_minute_and_opened_after_a_save() {
    let (server, viewer) = opened_in_place_of_a_missing_page();
    end_the_page(&server, &viewer);
    let card = stop_the_page(&server, &viewer);
    assert!(card.reason.contains("cannot be kept open"), "{card:?}");
    let [questions, pages] = [server.questions("/"), server.worker_requests("/")];
    thread::sleep(A_MINUTE);
    // Each pause is a quarter of the time so far, and at least a second: after 1, 2, 3, 4, 5.3 and
    // 7.1 seconds and so on until 53.3. A busy machine asks less often.
    let asked = server.questions("/") - questions;
    assert!((5..=13).contains(&asked), "{asked} questions");
    let asked = server.asked.lock().expect("asked").clone();
    // Longer than any pause between two of these questions.
    thread::sleep(Duration::from_secs(20));
    assert_eq!(*server.asked.lock().expect("asked"), asked);
    assert_eq!(server.worker_requests("/"), pages, "no page was opened");
    assert_eq!(viewer.card(), card);

    server.give("/main.js", Some(script("two")));
    viewer.save_file("main.js", &script("two"));
    let card = viewer.until("the save opens it again", is_current);
    assert!(viewer.picture(&card).contains("Bare two"));
}

#[test]
fn a_word_opens_a_missing_page_again_that_stopped_and_rests() {
    let (server, viewer) = opened_in_place_of_a_missing_page();
    stop_beside_a_window(&server, &viewer, Duration::from_secs(20));
    let pages = server.worker_requests("/");
    say_a_new_word(&server);
    viewer.until("the word opens it again", is_current);
    assert!(server.worker_requests("/") > pages);
}

#[test]
fn a_missing_page_that_stopped_opens_when_the_server_has_it() {
    let (server, viewer) = opened_in_place_of_a_missing_page();
    end_the_page(&server, &viewer);
    stop_the_page(&server, &viewer);
    // The server says nothing of it.
    server.give("/", Some(page("the same", "The real page")));
    let card = viewer.until("the real page", is_current);
    assert!(viewer.picture(&card).contains("The real page"));
}
