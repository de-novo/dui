//! A page that is open and cannot stay open is opened once more, and then only after a change.

use super::{
    developer_server::{Card, EACH_LOAD, Server, Viewer, is_current},
    routes::wait_until,
};
use std::{thread, time::Duration};

/// As soon as it listens, this asks for more layouts than one message may have, so the element that
/// it adds has no size. The page that it opened with is another picture.
const SCRIPT: &str = "const main = document.querySelector('main');
const box = document.createElement('div');
box.textContent = 'Bare VERSION';
main.append(box);
new EventSource('/events').onmessage = ({ data }) => {
  if (data !== 'measure') return import(data);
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
/// Longer than a page takes to open.
const A_WHILE: Duration = Duration::from_secs(8);

fn script(version: &str) -> String {
    SCRIPT.replace("VERSION", version)
}

/// A page with an id that each answer has another one of, as a developer's server writes it.
fn page(words: &str) -> String {
    format!(
        "<!doctype html><html><head><title>Ends</title></head><body>\
         <script>self.request = '{EACH_LOAD}';</script><h1>{words}</h1><main></main>\
         <script type=\"module\" src=\"/main.js\"></script></body></html>"
    )
}

fn opened() -> (Server, Viewer) {
    let server = Server::default();
    let page = page("Notes");
    server.give("/", Some(page.clone()));
    server.give("/main.js", Some(script("one")));
    let files = [("index.html", page.as_str()), ("main.js", SCRIPT)];
    let viewer = Viewer::over(&server, &files);
    viewer.until("the page opens", is_current);
    server.wait_for_the_open_page();
    (server, viewer)
}

/// Has the open page take in a word that it cannot stay open after. The next page is open when this
/// ends, or none is.
fn end_the_page(server: &Server) {
    server.tell("measure");
    server.wait_for_the_open_page();
}

fn is_stopped(card: &Card) -> bool {
    card.condition == "failed"
}

fn stopped() -> (Server, Viewer, Card) {
    let (server, viewer) = opened();
    end_the_page(&server);
    viewer.until("another page opens", is_current);
    end_the_page(&server);
    let card = viewer.until("the second page ends", is_stopped);
    (server, viewer, card)
}

#[test]
fn the_same_end_twice_is_not_tried_a_third_time() {
    let (server, viewer, card) = stopped();
    assert!(card.reason.contains("cannot be kept open"), "{card:?}");
    assert!(card.reason.contains("getBoundingClientRect"), "{card:?}");
    assert!(card.picture.is_some(), "{card:?}");
    let openings = server.openings();
    let pages = server.worker_requests("/");
    thread::sleep(A_WHILE);
    assert_eq!(server.openings(), openings);
    assert_eq!(server.worker_requests("/"), pages);
    assert_eq!(viewer.card(), card);

    server.give("/main.js", Some(script("two")));
    let card = viewer.until("the save opens it again", is_current);
    assert!(viewer.picture(&card).contains("Bare two"));
}

/// The next page is no reason to go back to less than was shown already.
#[test]
fn the_picture_of_the_page_that_came_further_stays() {
    let (server, viewer) = opened();
    server.update(
        "/further.js",
        "document.querySelector('main').append('Further');",
    );
    viewer.until("the page draws more", |card| {
        is_current(card) && viewer.picture(card).contains("Further")
    });
    end_the_page(&server);
    viewer.until("another page opens", |card| {
        is_current(card) && !viewer.picture(card).contains("Further")
    });
    end_the_page(&server);
    let card = viewer.until("the second page ends", is_stopped);
    assert!(viewer.picture(&card).contains("Further"));
}

#[test]
fn a_saved_source_opens_it_again_when_only_the_document_with_the_new_id_tells() {
    let (server, viewer, _) = stopped();
    server.give("/", Some(page("More notes")));
    viewer.save_file("index.html", &page("More notes"));
    let card = viewer.until("the save opens it again", is_current);
    assert!(viewer.picture(&card).contains("More notes"));
}

#[test]
fn a_save_between_the_second_end_and_the_stop_opens_it_again() {
    let (server, viewer) = opened();
    end_the_page(&server);
    viewer.until("another page opens", is_current);
    // After its end, dui asks whether the files are still the same. The save comes before the
    // answer.
    server.hold(&["/main.js"]);
    let asked = server.questions("/main.js");
    server.tell("measure");
    wait_until("the files are asked for", || {
        server.questions("/main.js") > asked
    });
    server.give("/main.js", Some(script("two")));
    server.release("/main.js");
    let card = viewer.until("the save shows", |card| {
        assert!(!is_stopped(card), "{card:?}");
        is_current(card) && viewer.picture(card).contains("Bare two")
    });
    assert!(card.picture.is_some());
}
