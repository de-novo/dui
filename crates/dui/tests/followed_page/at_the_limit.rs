//! A page that uses up its computing time is not opened again before a save, although the server
//! writes something new into each document.

use super::developer_server::{Card, PATIENCE, Server, Viewer, is_current};
use std::{
    thread,
    time::{Duration, Instant},
};

const LOOP: &str = "for (;;);";
/// Each word of the server is a script that the open page runs.
const LISTENS: &str = "document.querySelector('main').textContent = 'Notes';
new EventSource('/events').onmessage = ({ data }) => import(data);";
/// Long enough for two more openings that take all of their time.
const A_WHILE: Duration = Duration::from_secs(35);

/// A document with an id that each answer has another one of, as a developer's server writes it.
fn page(inline: &str) -> String {
    format!(
        "<!doctype html><html><head><title>Long</title></head><body>\
         <script>self.request = '{{{{number}}}}';</script><main></main>\
         <script>{inline}</script><script type=\"module\" src=\"/main.js\"></script></body></html>"
    )
}

fn open(page: &str, script: &str) -> (Server, Viewer) {
    let server = Server::default();
    server.give("/", Some(page.to_owned()));
    server.give("/main.js", Some(script.to_owned()));
    let viewer = Viewer::over(&server, &[("index.html", page), ("main.js", script)]);
    (server, viewer)
}

fn is_over_the_limit(card: &Card) -> bool {
    card.condition == "failed" && card.reason.contains("cpu time")
}

/// No page opens and nobody asks for the document.
fn rests(server: &Server, viewer: &Viewer) {
    let card = viewer.card();
    let asked = server.questions("/");
    let started = Instant::now();
    while started.elapsed() < A_WHILE {
        assert_eq!(
            server.questions("/"),
            asked,
            "after {:?}",
            started.elapsed()
        );
        assert_eq!(viewer.card(), card);
        thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn a_page_over_the_limit_rests_until_a_try_or_a_repaired_script() {
    let (server, viewer) = open(&page(""), LOOP);
    viewer.until("the loop shows", is_over_the_limit);
    rests(&server, &viewer);

    let asked = server.questions("/");
    viewer.try_again();
    let started = Instant::now();
    while server.questions("/") == asked {
        assert!(started.elapsed() < PATIENCE, "the page is not opened again");
        thread::sleep(Duration::from_millis(50));
    }
    viewer.until("the loop shows again", is_over_the_limit);

    // The server has another version, and nobody saw the save.
    server.give("/main.js", Some(LISTENS.to_owned()));
    let card = viewer.until("the repair shows", is_current);
    assert!(viewer.picture(&card).contains("Notes"));
}

#[test]
fn a_save_opens_a_page_over_the_limit_again_when_only_its_document_is_another_one() {
    let (server, viewer) = open(&page(LOOP), LISTENS);
    viewer.until("the loop shows", is_over_the_limit);
    server.give("/", Some(page("")));
    viewer.save_file("index.html", &page(""));
    let card = viewer.until("the repair shows", is_current);
    assert!(viewer.picture(&card).contains("Notes"));
}

#[test]
fn a_page_that_opens_well_and_passes_the_limit_twice_is_not_opened_a_third_time() {
    let (server, viewer) = open(&page(""), LISTENS);
    server.give("/loop.js", Some(LOOP.to_owned()));
    viewer.until("the page opens", is_current);
    for _ in 0..2 {
        viewer.until("the page is there", is_current);
        server.wait_for_the_open_page();
        server.tell("/loop.js");
        viewer.until("the loop shows", is_over_the_limit);
    }
    rests(&server, &viewer);
}
