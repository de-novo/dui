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
    let begun = Instant::now();
    let mut last = String::new();
    let mut watch = |limit: Duration, done: &dyn Fn(&Card) -> bool| {
        let since = Instant::now();
        loop {
            let card = viewer.card();
            let now = format!(
                "openings {} there {:?} documents {}/{} main.js {}/{} loop.js {} card {} {:?} {}",
                server.openings(),
                server.pages(),
                server.worker_requests("/"),
                server.questions("/"),
                server.worker_requests("/main.js"),
                server.questions("/main.js"),
                server.questions("/loop.js"),
                card.condition,
                card.picture,
                card.reason.chars().take(50).collect::<String>()
            );
            if now != last {
                println!("TRACE {:.2} {now}", begun.elapsed().as_secs_f32());
                last = now;
            }
            if done(&card) || since.elapsed() >= limit {
                return done(&card);
            }
            thread::sleep(Duration::from_millis(20));
        }
    };
    for _ in 0..2 {
        watch(PATIENCE, &is_current);
        println!("TRACE {:.2} CURRENT", begun.elapsed().as_secs_f32());
        let mut before = 0;
        while before != server.openings() {
            before = server.openings();
            watch(Duration::from_secs(1), &|_| false);
        }
        println!("TRACE {:.2} TELL", begun.elapsed().as_secs_f32());
        server.tell("/loop.js");
        let shown = watch(Duration::from_secs(25), &is_over_the_limit);
        println!("TRACE {:.2} SHOWN {shown}", begun.elapsed().as_secs_f32());
    }
    rests(&server, &viewer);
}
